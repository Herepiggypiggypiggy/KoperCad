//! "Same conductor as": the project states that one supply name is a further name of another
//! (`MB1` behind the main contactor continues `MA1`). Only what is stated is read as one
//! conductor; a supply's name alone says nothing, so without it two names meeting are a short
//! circuit.
//!
//! A statement is about two conductors the person looked at, so it records, besides the other
//! potential's id, what gave each of the two names when it was made: feed symbols, source pins,
//! supply terminals and wires. It holds only while each name is still given by one of those.
//! No edit moves a statement: after a rename, a swap, a merge or a name used again for something
//! else it no longer holds, the short shows and the Issues list says so. [`statements`] is the one
//! place that decides, for the live view, the field, the checks and copying.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, Netlist, Potential, PotentialId, PotentialKind, Project, Result, SymbolRole, Tx, Value,
};

use crate::converter_names;

/// Potential property: the id of the potential this one is a further name of.
pub const CONTINUES_KEY: &str = "continues";
/// Potential property: what gave the two names when that was stated, `own|earlier`, each a
/// comma-separated list of [`Giver`]s.
pub const CONTINUES_BY_KEY: &str = "continues_by";

/// Something on the drawing that gives a potential its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Giver {
    /// A potential feed symbol.
    Feed(u64),
    /// A pin of a source, such as a power supply's output.
    Pin(u64, u16),
    /// A supply terminal.
    Terminal(u64),
    /// A wire with the potential written on it.
    Wire(u64),
}

impl Giver {
    fn parse(text: &str) -> Option<Self> {
        let (kind, rest) = text.split_at_checked(1)?;
        Some(match kind {
            "f" => Self::Feed(rest.parse().ok()?),
            "p" => {
                let (symbol, pin) = rest.split_once(':')?;
                Self::Pin(symbol.parse().ok()?, pin.parse().ok()?)
            }
            "t" => Self::Terminal(rest.parse().ok()?),
            "w" => Self::Wire(rest.parse().ok()?),
            _ => return None,
        })
    }

    fn text(self) -> String {
        match self {
            Self::Feed(id) => format!("f{id}"),
            Self::Pin(id, pin) => format!("p{id}:{pin}"),
            Self::Terminal(id) => format!("t{id}"),
            Self::Wire(id) => format!("w{id}"),
        }
    }

    /// The object to mark in the drawing.
    #[must_use]
    pub fn object(self) -> AnyId {
        match self {
            Self::Feed(id) | Self::Pin(id, _) => AnyId::Symbol(novo_core::SymbolId(id)),
            Self::Terminal(id) => AnyId::Terminal(novo_core::TerminalId(id)),
            Self::Wire(id) => AnyId::Wire(novo_core::WireId(id)),
        }
    }
}

/// What gives every potential its name.
#[must_use]
pub fn givers(project: &Project) -> BTreeMap<PotentialId, BTreeSet<Giver>> {
    let mut all: BTreeMap<PotentialId, BTreeSet<Giver>> = BTreeMap::new();
    let mut add = |p: PotentialId, giver: Giver| {
        all.entry(p).or_default().insert(giver);
    };
    for s in project.symbols() {
        if let SymbolRole::PotentialFeed { potential } = s.role {
            add(potential, Giver::Feed(s.id.raw()));
        }
        for f in &s.feeds {
            add(f.potential, Giver::Pin(s.id.raw(), f.pin));
        }
    }
    for t in project.terminals() {
        if let Some(p) = t.feed {
            add(p, Giver::Terminal(t.id.raw()));
        }
    }
    for w in project.wires() {
        if let Some(p) = w.potential {
            add(p, Giver::Wire(w.id.raw()));
        }
    }
    // Under the rule, a drawn terminal named like a supply potential gives it too (as the
    // netlist reads it).
    if project.info().rules.potentials.from_terminal_names {
        let drawn: BTreeSet<novo_core::TerminalId> = project
            .symbols()
            .filter_map(|s| match &s.role {
                SymbolRole::Terminal { terminals } => Some(terminals),
                _ => None,
            })
            .flatten()
            .copied()
            .collect();
        for t in project.terminals().filter(|t| drawn.contains(&t.id)) {
            for p in project.potentials() {
                if p.kind.is_supply() && p.name == t.name {
                    add(p.id, Giver::Terminal(t.id.raw()));
                }
            }
        }
    }
    all
}

/// Why a statement is not followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Void {
    /// The other potential is no longer in the project.
    Gone,
    /// Nothing that gave one of the two names when it was stated still gives it.
    Moved,
    /// The two, or names already joined to them, are kinds that can't be one conductor.
    Kinds,
    /// The name is on the output of a converter or transformer.
    Converter,
    /// The names continue each other.
    Circle,
}

/// One statement in the project and whether it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub name: PotentialId,
    pub earlier: PotentialId,
    pub holds: std::result::Result<(), Void>,
    /// What gave `name` when this was stated.
    pub given_by: BTreeSet<Giver>,
}

/// The potential that `potential` states it continues, whether or not the statement holds.
#[must_use]
pub fn stated_continues(potential: &Potential) -> Option<PotentialId> {
    match potential.properties.get(CONTINUES_KEY) {
        Some(Value::Int(raw)) => u64::try_from(*raw).ok().map(PotentialId),
        _ => None,
    }
}

fn recorded(potential: &Potential) -> [BTreeSet<Giver>; 2] {
    let text = match potential.properties.get(CONTINUES_BY_KEY) {
        Some(Value::Text(text)) => text.as_str(),
        _ => "",
    };
    let (own, earlier) = text.split_once('|').unwrap_or(("", ""));
    [own, earlier].map(|list| list.split(',').filter_map(Giver::parse).collect())
}

/// Whether two names of these kinds can be one conductor. A signal name says nothing about the
/// kind; otherwise a phase is never a neutral or an earth, and plus is never minus.
#[must_use]
pub fn kinds_can_be_one(a: PotentialKind, b: PotentialKind) -> bool {
    a == b || a == PotentialKind::Signal || b == PotentialKind::Signal
}

/// Whether all the names that `links` join to `name` can be one conductor.
fn group_fits(
    project: &Project,
    links: &BTreeMap<PotentialId, PotentialId>,
    name: PotentialId,
) -> bool {
    let mut group = BTreeSet::from([name]);
    loop {
        let before = group.len();
        for (&a, &b) in links {
            if group.contains(&a) || group.contains(&b) {
                group.extend([a, b]);
            }
        }
        if group.len() == before {
            break;
        }
    }
    let kinds: Vec<PotentialKind> = group
        .iter()
        .filter_map(|&p| project.potential(p).map(|p| p.kind))
        .collect();
    kinds
        .iter()
        .all(|&a| kinds.iter().all(|&b| kinds_can_be_one(a, b)))
}

/// Whether following the statements from `name` ever meets a name a second time.
fn runs_in_a_circle(links: &BTreeMap<PotentialId, PotentialId>, name: PotentialId) -> bool {
    let mut passed = BTreeSet::from([name]);
    let mut at = name;
    while let Some(&next) = links.get(&at) {
        if !passed.insert(next) {
            return true;
        }
        at = next;
    }
    false
}

/// Every statement in the project and whether it holds.
#[must_use]
pub fn statements(project: &Project) -> Vec<Statement> {
    if project.potentials().all(|p| stated_continues(p).is_none()) {
        return Vec::new();
    }
    statements_with(project, &project.netlist())
}

pub(crate) fn statements_with(project: &Project, netlist: &Netlist) -> Vec<Statement> {
    let stating: Vec<(&Potential, PotentialId)> = project
        .potentials()
        .filter_map(|p| Some((p, stated_continues(p)?)))
        .collect();
    if stating.is_empty() {
        return Vec::new();
    }
    let now = givers(project);
    let sources = converter_names(project, netlist);
    let still = |p: PotentialId, then: &BTreeSet<Giver>| {
        now.get(&p).is_some_and(|now| !now.is_disjoint(then))
    };
    let mut all: Vec<Statement> = stating
        .iter()
        .map(|&(p, earlier)| {
            let [own, theirs] = recorded(p);
            let holds = match project.potential(earlier) {
                None => Err(Void::Gone),
                Some(_) if !still(p.id, &own) || !still(earlier, &theirs) => Err(Void::Moved),
                Some(_) if sources.contains(&p.id) => Err(Void::Converter),
                Some(q) if !kinds_can_be_one(p.kind, q.kind) => Err(Void::Kinds),
                Some(_) => Ok(()),
            };
            Statement {
                name: p.id,
                earlier,
                holds,
                given_by: own,
            }
        })
        .collect();
    let links: BTreeMap<PotentialId, PotentialId> = all
        .iter()
        .filter(|s| s.holds.is_ok())
        .map(|s| (s.name, s.earlier))
        .collect();
    for s in all.iter_mut().filter(|s| s.holds.is_ok()) {
        if runs_in_a_circle(&links, s.name) {
            s.holds = Err(Void::Circle);
        } else if !group_fits(project, &links, s.name) {
            s.holds = Err(Void::Kinds);
        }
    }
    all
}

/// Whether `said`, a statement of a name the drawing no longer gives, was about what now
/// carries `here`: the statement to answer there.
fn moved_to(
    said: &Statement,
    now: &BTreeMap<PotentialId, BTreeSet<Giver>>,
    name: PotentialId,
) -> bool {
    said.name != name
        && said.holds.is_err()
        && !now.contains_key(&said.name)
        && now
            .get(&name)
            .is_some_and(|here| !here.is_disjoint(&said.given_by))
}

/// What the field of the potential `name` shows: its own statement, or else one that stopped
/// holding because what it was about is now called `name`.
#[must_use]
pub fn shown(project: &Project, name: PotentialId) -> Option<Statement> {
    let all = statements(project);
    let now = givers(project);
    all.iter()
        .find(|s| s.name == name)
        .or_else(|| all.iter().find(|s| moved_to(s, &now, name)))
        .cloned()
}

/// The objects to mark for a statement that does not hold: what gives its name now, where the
/// field shows it, or else what it was about, as far as it is still drawn. Empty when there is
/// nothing left to answer.
#[must_use]
pub fn marks(project: &Project, said: &Statement) -> Vec<AnyId> {
    let now = givers(project);
    let left: BTreeSet<Giver> = if let Some(here) = now.get(&said.name) {
        here.clone()
    } else {
        let carrying: Vec<(&PotentialId, BTreeSet<Giver>)> = now
            .iter()
            .map(|(p, here)| (p, here & &said.given_by))
            .filter(|(_, left)| !left.is_empty())
            .collect();
        // A name it moved to that already states something that holds has answered it.
        let followed = statements(project);
        if carrying
            .iter()
            .any(|(p, _)| followed.iter().any(|s| s.name == **p && s.holds.is_ok()))
        {
            return Vec::new();
        }
        carrying.into_iter().flat_map(|(_, left)| left).collect()
    };
    let mut at: Vec<AnyId> = left.into_iter().map(Giver::object).collect();
    at.dedup();
    at
}

/// Why `potential` can't be stated to be a further name of `earlier`, in words for the user;
/// what would not be followed is refused here.
///
/// # Errors
/// The reason, when the statement would say nothing.
pub fn can_continue(
    project: &Project,
    potential: PotentialId,
    earlier: PotentialId,
) -> std::result::Result<(), String> {
    let (Some(own), Some(first)) = (project.potential(potential), project.potential(earlier))
    else {
        return Err("that potential is no longer in the project".to_owned());
    };
    let kinds = |a: &str, b: &str| {
        format!("{a} and {b} can't be one conductor: they are different kinds of potential")
    };
    if !kinds_can_be_one(own.kind, first.kind) {
        return Err(kinds(&own.name, &first.name));
    }
    if converter_names(project, &project.netlist()).contains(&potential) {
        return Err(format!(
            "{} is the output of a converter or transformer: a source of its own",
            own.name
        ));
    }
    let now = givers(project);
    for p in [own, first] {
        if !now.contains_key(&p.id) {
            return Err(format!("nothing on the drawing gives {}", p.name));
        }
    }
    let mut links: BTreeMap<PotentialId, PotentialId> = statements(project)
        .iter()
        .filter(|s| s.holds.is_ok())
        .map(|s| (s.name, s.earlier))
        .collect();
    links.insert(potential, earlier);
    if runs_in_a_circle(&links, potential) {
        return Err(format!(
            "{} already counts as {}: names can't continue each other",
            first.name, own.name
        ));
    }
    if !group_fits(project, &links, potential) {
        return Err(format!(
            "{} and {} join names of different kinds of potential",
            own.name, first.name
        ));
    }
    Ok(())
}

fn write(tx: &mut Tx<'_>, name: PotentialId, said: Option<(PotentialId, String)>) -> Result<()> {
    tx.update::<Potential>(name, |p| {
        p.properties.remove(CONTINUES_KEY);
        p.properties.remove(CONTINUES_BY_KEY);
        if let Some((earlier, by)) = said {
            let earlier = i64::try_from(earlier.raw()).unwrap_or(-1);
            p.properties
                .insert(CONTINUES_KEY.to_owned(), Value::Int(earlier));
            p.properties
                .insert(CONTINUES_BY_KEY.to_owned(), Value::Text(by));
        }
    })
}

fn list(givers: Option<&BTreeSet<Giver>>) -> String {
    givers
        .into_iter()
        .flatten()
        .map(|g| g.text())
        .collect::<Vec<_>>()
        .join(",")
}

/// States that `name` is a further name of `earlier`, recording what gives the two now; `None`
/// takes the statement away. Either way a dead statement of another potential that was about
/// what `name` now stands for is dropped: this answers it.
///
/// # Errors
/// When `name` is not a potential of the project.
pub fn state(tx: &mut Tx<'_>, name: PotentialId, earlier: Option<PotentialId>) -> Result<()> {
    let now = givers(tx.project());
    let answered: Vec<PotentialId> = statements(tx.project())
        .iter()
        .filter(|s| moved_to(s, &now, name))
        .map(|s| s.name)
        .collect();
    for id in answered {
        write(tx, id, None)?;
    }
    let said = earlier.map(|earlier| {
        let by = format!("{}|{}", list(now.get(&name)), list(now.get(&earlier)));
        (earlier, by)
    });
    write(tx, name, said)
}

/// A statement that was not taken over, so that the Issues list asks for it again.
///
/// # Errors
/// When `name` is not a potential of the project.
pub fn state_dead(tx: &mut Tx<'_>, name: PotentialId, earlier: PotentialId) -> Result<()> {
    write(tx, name, Some((earlier, "|".to_owned())))
}

/// A potential copied from another project, without its statement: the ids in it are the
/// source's and mean something else here.
#[must_use]
pub fn unstated(potential: &Potential) -> Potential {
    let mut p = potential.clone();
    p.properties.remove(CONTINUES_KEY);
    p.properties.remove(CONTINUES_BY_KEY);
    p
}

/// The statements of potentials copied from another project (append, paste, library clips),
/// called after everything is inserted. `brought` holds each source potential (stating only what
/// held in the source), the potential it became here and whether it was newly added. A statement
/// is taken over only when both of its potentials are new here; when one of them was here
/// already under that name, it is left to the person, with a line in the Issues list.
///
/// # Errors
/// When a potential in `brought` is not in the project.
pub fn bring_continues(tx: &mut Tx<'_>, brought: &[(&Potential, PotentialId, bool)]) -> Result<()> {
    let map: BTreeMap<PotentialId, (PotentialId, bool)> = brought
        .iter()
        .map(|&(p, here, added)| (p.id, (here, added)))
        .collect();
    for &(p, here, added) in brought {
        let Some(&(earlier, earlier_added)) = stated_continues(p).and_then(|e| map.get(&e)) else {
            continue;
        };
        if earlier == here || !(added || earlier_added) {
            continue;
        }
        if added && earlier_added {
            state(tx, here, Some(earlier))?;
        } else if tx
            .project()
            .potential(here)
            .and_then(stated_continues)
            .is_none()
        {
            state_dead(tx, here, earlier)?;
        }
    }
    Ok(())
}
