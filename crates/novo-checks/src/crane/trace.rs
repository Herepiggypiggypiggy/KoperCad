//! Tracing through the netlist: which devices lie between a pin and a defined potential.
//!
//! The nets of a project are joined by the switched poles of contacts, breakers and fuses
//! (`pass_through` groups). A path from a pin's net to a net that defines a potential, crossing
//! such poles, lists the devices whose contacts are in series on that way.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{DeviceId, Endpoint, NetId, Netlist, Project, SymbolRole};

/// At most this many paths per start; a larger fan-out is cut (and reported by [`Paths::cut`]).
pub const MAX_PATHS: usize = 64;
/// Longest chain of switched poles followed.
pub const MAX_DEPTH: usize = 12;

/// Paths found from one start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paths {
    /// Each path: the devices crossed, in order from the start.
    pub paths: Vec<Vec<DeviceId>>,
    /// The search stopped at [`MAX_PATHS`]: the list is not complete.
    pub cut: bool,
}

/// Net graph over switched poles.
pub struct Graph<'a> {
    pub netlist: &'a Netlist,
    edges: BTreeMap<NetId, Vec<(NetId, DeviceId)>>,
}

impl<'a> Graph<'a> {
    pub fn build(project: &Project, netlist: &'a Netlist) -> Self {
        let mut edges: BTreeMap<NetId, Vec<(NetId, DeviceId)>> = BTreeMap::new();
        for s in project.symbols() {
            let SymbolRole::Device { device, .. } = &s.role else {
                continue;
            };
            for group in &s.pass_through {
                let nets: Vec<NetId> = group
                    .iter()
                    .filter_map(|p| netlist.net_of(Endpoint::pin(s.id, *p)))
                    .collect();
                for (i, a) in nets.iter().enumerate() {
                    for b in &nets[i + 1..] {
                        if a != b {
                            edges.entry(*a).or_default().push((*b, *device));
                            edges.entry(*b).or_default().push((*a, *device));
                        }
                    }
                }
            }
        }
        Graph { netlist, edges }
    }

    /// Simple paths from `start` to a net that defines a potential. A start that defines one
    /// itself has the single empty path.
    pub fn paths_to_feed(&self, start: NetId) -> Paths {
        let mut out = Paths::default();
        let mut seen = BTreeSet::from([start]);
        self.walk(start, &mut Vec::new(), &mut seen, &mut out);
        out
    }

    fn walk(
        &self,
        at: NetId,
        trail: &mut Vec<DeviceId>,
        seen: &mut BTreeSet<NetId>,
        out: &mut Paths,
    ) {
        if out.paths.len() >= MAX_PATHS {
            out.cut = true;
            return;
        }
        if !self.netlist.net(at).defined.is_empty() {
            out.paths.push(trail.clone());
            return;
        }
        if trail.len() >= MAX_DEPTH {
            return;
        }
        for (next, device) in self.edges.get(&at).into_iter().flatten() {
            if seen.insert(*next) {
                trail.push(*device);
                self.walk(*next, trail, seen, out);
                trail.pop();
                seen.remove(next);
            }
        }
    }
}
