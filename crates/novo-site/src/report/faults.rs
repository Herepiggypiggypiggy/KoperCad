//! What stops when something fails: a failed machine or a broken cable, followed through the
//! power, control, network and process links of the site.
//!
//! This follows the links of the site model. It knows nothing about redundancy inside a machine
//! or about stored energy, so it shows where to look and is not a failure analysis of the plant.

use std::collections::BTreeMap;

use super::tag;
use crate::model::{InstanceId, LinkId, LinkKind, Site};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    /// The machine stops working (tripped, failed or switched off).
    Machine(InstanceId),
    /// The cable or pipe of one link is broken.
    Link(LinkId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub instance: InstanceId,
    pub tag: String,
    pub name: String,
    /// Why, in words.
    pub reason: String,
}

/// The reason a link passes a failure from one end to the other, if it does.
fn passes(kind: LinkKind, source: &str, down: bool) -> Option<String> {
    Some(match (kind, down) {
        (LinkKind::Power, true) => format!("loses its supply from {source}"),
        (LinkKind::Signal, true) => format!("gets no command from {source}"),
        (LinkKind::Bus, true) => format!("loses the bus from {source}"),
        (LinkKind::Interlock | LinkKind::Safety, true) => format!("is held because of {source}"),
        (LinkKind::Process, true) => format!("gets nothing from {source}"),
        (LinkKind::Process, false) => format!("cannot deliver to {source}"),
        _ => return None,
    })
}

/// The machines that stop, in the order the failure reaches them. The failed machine itself is
/// not listed. `cut` is a broken link that no longer passes anything.
fn spread(site: &Site, start: &[(InstanceId, String)], cut: Option<LinkId>) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let mut reason: BTreeMap<InstanceId, String> = BTreeMap::new();
    let mut queue: Vec<InstanceId> = Vec::new();
    for (id, why) in start {
        if reason.insert(*id, why.clone()).is_none() {
            queue.push(*id);
        }
    }
    let mut at = 0;
    while at < queue.len() {
        let id = queue[at];
        at += 1;
        let source = tag(site, id);
        for l in site.links.values() {
            if Some(l.id) == cut {
                continue;
            }
            // Down the link from the giving end; a full process also backs up to the giver.
            let (next, down) = if l.from.instance == id {
                (l.to.instance, true)
            } else if l.to.instance == id && l.kind == LinkKind::Process {
                (l.from.instance, false)
            } else {
                continue;
            };
            // A signal back to a controller is information, not something the controller needs.
            if down && l.kind == LinkKind::Signal && is_feedback(site, l.from.instance) {
                continue;
            }
            if reason.contains_key(&next) {
                continue;
            }
            if let Some(why) = passes(l.kind, &source, down) {
                reason.insert(next, why);
                queue.push(next);
            }
        }
    }
    for id in queue {
        let Some(i) = site.instances.get(&id) else {
            continue;
        };
        hits.push(Hit {
            instance: id,
            tag: tag(site, id),
            name: i.name.clone(),
            reason: reason.remove(&id).unwrap_or_default(),
        });
    }
    hits
}

/// Whether the signals this machine gives are status for a controller: it has no bus master and
/// commands nothing, such as a pump reporting that it runs.
fn is_feedback(site: &Site, id: InstanceId) -> bool {
    let commanded = site
        .links
        .values()
        .any(|l| l.kind == LinkKind::Signal && l.to.instance == id);
    let has_bus = site
        .links
        .values()
        .any(|l| l.kind == LinkKind::Bus && (l.from.instance == id || l.to.instance == id));
    commanded && !has_bus
}

/// What a fault stops, apart from the failed machine itself.
pub fn effect(site: &Site, fault: Fault) -> Vec<Hit> {
    match fault {
        Fault::Machine(id) => {
            let mut hits = spread(site, &[(id, String::new())], None);
            hits.retain(|h| h.instance != id);
            hits
        }
        Fault::Link(link) => {
            let Some(l) = site.links.get(&link) else {
                return Vec::new();
            };
            let from = tag(site, l.from.instance);
            let mut start = Vec::new();
            let status = l.kind == LinkKind::Signal && is_feedback(site, l.from.instance);
            if let Some(why) = passes(l.kind, &from, true)
                && !status
            {
                start.push((l.to.instance, why));
            }
            if l.kind == LinkKind::Process {
                let to = tag(site, l.to.instance);
                start.extend(passes(l.kind, &to, false).map(|why| (l.from.instance, why)));
            }
            spread(site, &start, Some(link))
        }
    }
}

/// Every machine with how many others stop when it fails, the worst first.
pub fn ranking(site: &Site) -> Vec<(InstanceId, String, String, usize)> {
    let mut list: Vec<_> = site
        .instances
        .values()
        .map(|i| {
            (
                i.id,
                tag(site, i.id),
                i.name.clone(),
                effect(site, Fault::Machine(i.id)).len(),
            )
        })
        .collect();
    list.sort_by(|a, b| b.3.cmp(&a.3).then(a.0.cmp(&b.0)));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::testing::{add, connect};

    fn line() -> (Site, InstanceId, InstanceId, InstanceId, InstanceId) {
        let mut site = Site::new("f");
        let board = add(&mut site, "core.board", "B1", 0.0);
        let plc = add(&mut site, "core.plc", "PLC", 3000.0);
        let pump = add(&mut site, "core.pump", "P1", 6000.0);
        let tank = add(&mut site, "core.tank", "T1", 9000.0);
        connect(&mut site, board, "out400", pump, "supply");
        connect(&mut site, plc, "do0", pump, "run_cmd");
        connect(&mut site, pump, "run_fb", plc, "di0");
        connect(&mut site, pump, "discharge", tank, "inlet");
        (site, board, plc, pump, tank)
    }

    #[test]
    fn a_failed_board_stops_what_it_feeds_and_what_comes_after() {
        let (site, board, plc, pump, tank) = line();
        let hit: Vec<InstanceId> = effect(&site, Fault::Machine(board))
            .iter()
            .map(|h| h.instance)
            .collect();
        assert_eq!(hit, vec![pump, tank]);
        assert!(!hit.contains(&plc), "a status signal stops nobody");
        assert_eq!(ranking(&site)[0].3, 2);
    }

    #[test]
    fn a_broken_pipe_blocks_the_pump_and_starves_the_tank() {
        let (site, .., pump, tank) = line();
        let pipe = site
            .links
            .values()
            .find(|l| l.kind == LinkKind::Process)
            .expect("pipe")
            .id;
        let hits = effect(&site, Fault::Link(pipe));
        let ids: Vec<InstanceId> = hits.iter().map(|h| h.instance).collect();
        assert!(ids.contains(&pump) && ids.contains(&tank), "{hits:?}");
        assert!(hits.iter().any(|h| h.reason.starts_with("cannot deliver")));
    }
}
