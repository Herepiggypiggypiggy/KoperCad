//! Two different potentials on one wire: what the refusal says and the fixes
//! it offers.
//!
//! A wire that would put two *defined* potentials on one net is a short and
//! is refused. A net that only *carries* potentials through contacts and
//! breakers (a reversing starter: `L2.1` through the breaker, `HV` through
//! both contactors) is switched, not shorted, and is never refused. The
//! refusal names each potential and where it is defined, and the editor
//! offers to merge one into the other or to show where it comes from.

use std::collections::BTreeMap;

use novo_core::{
    AnyId, NetId, PotentialId, PotentialSource, Project, Result, SymbolInstance, SymbolRole,
    Terminal, Tx, Value, Wire,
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

/// Everything that stated it is a further name of `from` states that of `into`.
fn retarget_continues(tx: &mut Tx<'_>, from: PotentialId, into: PotentialId) -> Result<()> {
    let gone = id_value(from);
    let further: Vec<_> = tx
        .project()
        .potentials()
        .filter(|p| p.properties.get(CONTINUES_KEY) == Some(&gone))
        .map(|p| p.id)
        .collect();
    for id in further {
        tx.update::<novo_core::Potential>(id, |p| {
            if p.id == into {
                p.properties.remove(CONTINUES_KEY);
            } else {
                p.properties
                    .insert(CONTINUES_KEY.to_owned(), id_value(into));
            }
        })?;
    }
    Ok(())
}

/// A feed was renamed and `new` was made for the name: it states what `old` stated, and once
/// nothing names `old` any more, what continued `old` continues `new`.
pub(crate) fn carry_continues(tx: &mut Tx<'_>, old: PotentialId, new: PotentialId) -> Result<()> {
    let project = tx.project();
    let stated = project
        .potential(old)
        .and_then(|p| p.properties.get(CONTINUES_KEY).cloned());
    let still_named = project.wires().any(|w| w.potential == Some(old))
        || project.terminals().any(|t| t.feed == Some(old))
        || project.symbols().any(|s| {
            matches!(s.role, SymbolRole::PotentialFeed { potential } if potential == old)
                || s.feeds.iter().any(|f| f.potential == old)
        });
    if let Some(stated) = stated {
        tx.update::<novo_core::Potential>(new, |p| {
            p.properties.insert(CONTINUES_KEY.to_owned(), stated);
        })?;
    }
    if !still_named {
        retarget_continues(tx, old, new)?;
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
