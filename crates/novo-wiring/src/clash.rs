//! Two different potentials on one wire: what the refusal says and the fixes
//! it offers.
//!
//! A wire that would put two *defined* potentials on one net is a short and
//! is refused. A net that only *carries* potentials through contacts and
//! breakers (a reversing starter: `L2.1` through the breaker, `HV` through
//! both contactors) is switched, not shorted, and is never refused. The
//! refusal names each potential and where it is defined, and the editor
//! offers to merge one into the other or to show where it comes from.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, NetId, Potential, PotentialId, PotentialSource, Project, Result, SymbolId,
    SymbolInstance, SymbolRole, Terminal, Tx, Value, Wire,
};

use crate::geometry::Target;

/// One of the two potentials in a clash, with where it is defined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClashSide {
    pub potential: PotentialId,
    pub name: String,
    /// What defines it, in words: `the feed on page 3`, `-T1 output`.
    pub source: String,
    /// The symbol, wire or terminal that defines it.
    pub by: Option<AnyId>,
    /// A source output (a drive, a supply or a transformer) owns its
    /// potential's name, so this side can only be merged *into*, not away.
    pub owned: bool,
}

/// Two potentials that cannot share one wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PotentialClash {
    pub a: ClashSide,
    pub b: ClashSide,
}

impl PotentialClash {
    /// The refusal text: both potentials, where each is defined, and what to do.
    pub fn message(&self) -> String {
        format!(
            "It would join {} ({}) and {} ({}), two different potentials. Merge one into the other.",
            self.a.name, self.a.source, self.b.name, self.b.source
        )
    }

    /// The sides in the order merging is offered: the side that may be
    /// renamed away (not owned by a source) first. `(from, into)`.
    pub fn merge_direction(&self) -> Option<(&ClashSide, &ClashSide)> {
        match (self.a.owned, self.b.owned) {
            (false, _) => Some((&self.a, &self.b)),
            (true, false) => Some((&self.b, &self.a)),
            (true, true) => None,
        }
    }
}

/// Where a potential definition is, in words.
pub fn source_label(project: &Project, by: AnyId) -> String {
    let page = |id| {
        project
            .page(id)
            .map_or_else(|| "a page".to_owned(), |p| format!("page {}", p.name))
    };
    match by {
        AnyId::Symbol(id) => match project.symbol(id) {
            Some(s) => match s.role {
                SymbolRole::PotentialFeed { .. } => format!("a feed on {}", page(s.page)),
                _ => match s.device().and_then(|d| project.device(d)) {
                    Some(d) => format!("{} output on {}", d.tag, page(s.page)),
                    None => format!("a source on {}", page(s.page)),
                },
            },
            None => "a source".to_owned(),
        },
        AnyId::Wire(id) => project.wire(id).map_or_else(
            || "a wire label".to_owned(),
            |w| format!("a wire label on {}", page(w.page)),
        ),
        AnyId::Terminal(id) => project.terminal(id).map_or_else(
            || "a terminal".to_owned(),
            |t| {
                let strip = project
                    .device(t.strip)
                    .map_or_else(|| "a strip".to_owned(), |d| d.tag.to_string());
                format!("terminal {strip}:{}", t.name)
            },
        ),
        _ => "a definition".to_owned(),
    }
}

fn side(project: &Project, source: &PotentialSource) -> ClashSide {
    let potential = project.potential(source.potential);
    ClashSide {
        potential: source.potential,
        name: potential.map_or_else(|| "?".to_owned(), |p| p.name.clone()),
        source: source_label(project, source.by),
        by: Some(source.by),
        owned: potential.is_some_and(|p| p.properties.contains_key(crate::sources::OWNER)),
    }
}

/// The clash in `sources` (what defines each potential on a net or on two
/// nets together): the first two different potentials, if any.
pub fn clash_in(project: &Project, sources: &[PotentialSource]) -> Option<PotentialClash> {
    let mut first: BTreeMap<PotentialId, &PotentialSource> = BTreeMap::new();
    for s in sources {
        first.entry(s.potential).or_insert(s);
    }
    let mut it = first.values();
    let (a, b) = (it.next()?, it.next()?);
    Some(PotentialClash {
        a: side(project, a),
        b: side(project, b),
    })
}

fn sources_at(project: &Project, target: Target) -> Vec<PotentialSource> {
    let netlist = project.netlist();
    let net = match target {
        Target::Endpoint(e, _) => netlist.net_of(e),
        Target::Wire(w, _) => project.wire(w).and_then(|w| netlist.net_of_wire(w)),
    };
    net.map(|n| netlist.net(n).sources.clone())
        .unwrap_or_default()
}

/// The clash a wire from `start` to `end` would make, read from the nets
/// as they are now. `None` when the ends are already one net or when at
/// most one potential would be defined on the joined net.
pub fn clash_between(project: &Project, start: Target, end: Target) -> Option<PotentialClash> {
    let netlist = project.netlist();
    let net = |t: Target| match t {
        Target::Endpoint(e, _) => netlist.net_of(e),
        Target::Wire(w, _) => project.wire(w).and_then(|w| netlist.net_of_wire(w)),
    };
    if net(start).zip(net(end)).is_some_and(|(a, b)| a == b) {
        return None;
    }
    let mut all = sources_at(project, start);
    all.extend(sources_at(project, end));
    if let Some(clash) = clash_in(project, &all) {
        return Some(clash);
    }
    // No two definitions meet, but the poles of one device may carry two
    // conductors onto the wire (L1.1 and L3.1 below one contactor): a short
    // whenever it closes, refused the same way.
    pole_clash(project, net(start)?, net(end)?)
}

/// The clash two nets would make through the poles of one device (see
/// [`crate::poles::pole_short_between`]), read from the nets as they are.
pub fn pole_clash(project: &Project, a: NetId, b: NetId) -> Option<PotentialClash> {
    let netlist = project.netlist();
    let (c1, c2) = crate::poles::pole_short_between(project, &netlist, a, b)?;
    Some(PotentialClash {
        a: carried_side(project, c1),
        b: carried_side(project, c2),
    })
}

/// A side for a conductor that reaches a net through poles: named from where
/// it is defined (the first net that defines it).
fn carried_side(project: &Project, potential: PotentialId) -> ClashSide {
    let netlist = project.netlist();
    let source = netlist
        .nets()
        .iter()
        .flat_map(|n| n.sources.iter())
        .find(|s| s.potential == potential);
    match source {
        Some(s) => side(project, s),
        None => ClashSide {
            potential,
            name: project
                .potential(potential)
                .map_or_else(|| "?".to_owned(), |p| p.name.clone()),
            source: "a definition".to_owned(),
            by: None,
            owned: false,
        },
    }
}

/// The potential property with which the simulation reads two names as one conductor
/// (`novo_sim::CONTINUES_KEY`): the id of the potential it is a further name of.
const CONTINUES_KEY: &str = "continues";

fn id_value(id: PotentialId) -> Value {
    Value::Int(i64::try_from(id.raw()).unwrap_or(-1))
}

/// The potential that `potential` states it continues.
pub fn stated(potential: &Potential) -> Option<PotentialId> {
    match potential.properties.get(CONTINUES_KEY) {
        Some(Value::Int(raw)) => u64::try_from(*raw).ok().map(PotentialId),
        _ => None,
    }
}

fn state(tx: &mut Tx<'_>, id: PotentialId, earlier: Option<PotentialId>) -> Result<()> {
    let Some(now) = tx.project().potential(id) else {
        return Ok(());
    };
    let unchanged = match earlier {
        Some(_) => stated(now) == earlier,
        None => !now.properties.contains_key(CONTINUES_KEY),
    };
    if unchanged {
        return Ok(());
    }
    tx.update::<Potential>(id, |p| match earlier {
        Some(earlier) => {
            p.properties
                .insert(CONTINUES_KEY.to_owned(), id_value(earlier));
        }
        None => {
            p.properties.remove(CONTINUES_KEY);
        }
    })
}

/// Everything that stated it is a further name of `from` states that of `into`.
fn retarget_continues(tx: &mut Tx<'_>, from: PotentialId, into: PotentialId) -> Result<()> {
    let further: Vec<_> = tx
        .project()
        .potentials()
        .filter(|p| stated(p) == Some(from))
        .map(|p| p.id)
        .collect();
    for id in further {
        state(tx, id, (id != into).then_some(into))?;
    }
    Ok(())
}

/// Which name every potential feed carried and which statements stood, taken before feeds are
/// renamed, so that [`Named::carry`] can move the statements along with the names.
pub(crate) struct Named {
    feeds: BTreeMap<SymbolId, PotentialId>,
    stated: BTreeMap<PotentialId, PotentialId>,
}

fn feed_names(project: &Project) -> BTreeMap<SymbolId, PotentialId> {
    project
        .symbols()
        .filter_map(|s| match s.role {
            SymbolRole::PotentialFeed { potential } => Some((s.id, potential)),
            _ => None,
        })
        .collect()
}

impl Named {
    pub(crate) fn of(project: &Project) -> Self {
        Self {
            feeds: feed_names(project),
            stated: project
                .potentials()
                .filter_map(|p| Some((p.id, stated(p)?)))
                .collect(),
        }
    }

    /// A name was renamed when all of its feeds now carry one other name. Then what continued
    /// it continues the new one, and the new name takes its statement: in place of its own when
    /// its own feeds left it too (a swap), otherwise only when it states nothing. A name split
    /// over several names, or renamed in part, keeps everything: nothing says which part is
    /// the same conductor, and a short that shows is better than one that doesn't.
    pub(crate) fn carry(&self, tx: &mut Tx<'_>) -> Result<()> {
        let now = feed_names(tx.project());
        let mut moved: BTreeMap<PotentialId, BTreeSet<PotentialId>> = BTreeMap::new();
        for (symbol, &old) in &self.feeds {
            if let Some(&new) = now.get(symbol) {
                moved.entry(old).or_default().insert(new);
            }
        }
        let renamed: BTreeMap<PotentialId, PotentialId> = moved
            .into_iter()
            .filter_map(|(old, new)| {
                let new = (new.len() == 1).then(|| new.first().copied()).flatten()?;
                (new != old).then_some((old, new))
            })
            .collect();
        if renamed.is_empty() {
            return Ok(());
        }
        let mut after = self.stated.clone();
        after.retain(|name, _| !renamed.contains_key(name));
        for &target in renamed.values() {
            let carried: BTreeSet<Option<PotentialId>> = renamed
                .iter()
                .filter(|&(_, &new)| new == target)
                .map(|(old, _)| self.stated.get(old).copied())
                .collect();
            let carried = (carried.len() == 1)
                .then(|| carried.first().copied().flatten())
                .flatten();
            if let Some(carried) = carried
                && !after.contains_key(&target)
            {
                after.insert(target, carried);
            }
        }
        for earlier in after.values_mut() {
            if let Some(&new) = renamed.get(earlier) {
                *earlier = new;
            }
        }
        let touched: BTreeSet<PotentialId> =
            self.stated.keys().chain(after.keys()).copied().collect();
        for id in touched {
            let earlier = after.get(&id).copied().filter(|&e| e != id);
            state(tx, id, earlier)?;
        }
        Ok(())
    }
}

/// Potentials copied from another project (append, paste, library clips): `brought` holds each
/// source potential, the potential it became here and whether it was newly added. A statement
/// holds the source's id, so it is put through the same map as the potentials. A newly added
/// potential states the mapped one, or nothing. One that was already here keeps its statement;
/// if it has none it takes the source's, unless that would make names continue each other.
pub fn bring_continues(tx: &mut Tx<'_>, brought: &[(&Potential, PotentialId, bool)]) -> Result<()> {
    let map: BTreeMap<PotentialId, PotentialId> =
        brought.iter().map(|&(p, here, _)| (p.id, here)).collect();
    let wanted = |p: &Potential, here: PotentialId| {
        stated(p)
            .and_then(|earlier| map.get(&earlier).copied())
            .filter(|&earlier| earlier != here)
    };
    // The new ones first: their raw copies still hold the source's numbers.
    for &(p, here, added) in brought {
        if added {
            state(tx, here, wanted(p, here))?;
        }
    }
    for &(p, here, added) in brought {
        let Some(earlier) = wanted(p, here) else {
            continue;
        };
        if added || tx.project().potential(here).and_then(stated).is_some() {
            continue;
        }
        let mut passed = BTreeSet::new();
        let mut at = Some(earlier);
        while let Some(id) = at
            && id != here
            && passed.insert(id)
        {
            at = tx.project().potential(id).and_then(stated);
        }
        if at != Some(here) {
            state(tx, here, Some(earlier))?;
        }
    }
    Ok(())
}

/// Merges potential `from` into `into`: every feed, label, supply terminal,
/// feed symbol and potential system that named `from` names `into`, and
/// `from` is removed. One undo step when called inside one transaction.
pub fn merge_potential(tx: &mut Tx<'_>, from: PotentialId, into: PotentialId) -> Result<()> {
    if from == into {
        return Ok(());
    }
    let project = tx.project();
    let wires: Vec<_> = project
        .wires()
        .filter(|w| w.potential == Some(from))
        .map(|w| w.id)
        .collect();
    let terminals: Vec<_> = project
        .terminals()
        .filter(|t| t.feed == Some(from))
        .map(|t| t.id)
        .collect();
    let symbols: Vec<_> = project
        .symbols()
        .filter(|s| {
            matches!(s.role, SymbolRole::PotentialFeed { potential } if potential == from)
                || s.feeds.iter().any(|f| f.potential == from)
        })
        .map(|s| s.id)
        .collect();
    retarget_continues(tx, from, into)?;
    let project = tx.project();
    let systems: Vec<_> = project
        .potential_systems()
        .filter(|s| s.members.contains(&from))
        .map(|s| s.id)
        .collect();
    for id in wires {
        tx.update::<Wire>(id, |w| w.potential = Some(into))?;
    }
    for id in terminals {
        tx.update::<Terminal>(id, |t| t.feed = Some(into))?;
    }
    for id in symbols {
        tx.update::<SymbolInstance>(id, |s| {
            if let SymbolRole::PotentialFeed { potential } = &mut s.role
                && *potential == from
            {
                *potential = into;
            }
            for f in &mut s.feeds {
                if f.potential == from {
                    f.potential = into;
                }
            }
            s.feeds.sort();
            s.feeds.dedup();
        })?;
    }
    for id in systems {
        tx.update::<novo_core::PotentialSystem>(id, |s| {
            let mut seen = false;
            s.members.retain_mut(|m| {
                if *m == from {
                    *m = into;
                }
                let keep = *m != into || !seen;
                seen |= *m == into;
                keep
            });
        })?;
    }
    tx.remove(AnyId::Potential(from))?;
    Ok(())
}
