//! Connectivity: which endpoints are electrically one node.
//!
//! A [`Netlist`] is derived from the project, never stored. Two endpoints are
//! in the same net when they are joined by:
//! - a wire,
//! - a bridge inside a symbol (`SymbolInstance::bridges`),
//! - being pins of the same terminal (a terminal conducts end to end; each
//!   level of a multi-level terminal is its own terminal),
//! - a jumper between terminals of one strip (same `Terminal::jumper` group),
//! - interruption points with the same name,
//! - terminals sharing a designation, when the project rule
//!   [`SameName::Join`] is on.
//!
//! Contacts never join nets: whether a contact conducts is simulation state.
//! A potential is defined on a net by a potential definition point
//! (`SymbolRole::PotentialFeed`), a source pin (`SymbolInstance::feeds`), a
//! supply terminal (`Terminal::feed`), a wire with `Wire::potential`, or a
//! terminal named like a supply potential (`-X4:PE` defines `PE`) when
//! [`PotentialRules::from_terminal_names`](crate::PotentialRules) is on. A
//! potential carries on through switched poles (`SymbolInstance::pass_through`), so the
//! wire after a contactor or breaker still reads `L1`.

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

use crate::entity::{Endpoint, PotentialKind, SameName, SymbolRole, Wire};
use crate::id::{AnyId, DeviceId, PageId, PotentialId, SymbolId, WireId};
use crate::project::Project;

/// Index of a net within one [`Netlist`]. Only meaningful for the netlist
/// that produced it; nets are renumbered whenever the netlist is rebuilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetId(pub u32);

/// A set of endpoints that are electrically one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Net {
    pub id: NetId,
    /// Every pin and junction in the net, sorted.
    pub endpoints: Vec<Endpoint>,
    /// Wires inside the net, sorted.
    pub wires: Vec<WireId>,
    /// The net's potentials, sorted: `defined` when the net has its own
    /// definition, otherwise `carried`. What a wire label shows.
    pub potentials: Vec<PotentialId>,
    /// Potentials defined by a potential definition point in this net itself.
    /// More than one is a short.
    pub defined: Vec<PotentialId>,
    /// Potentials that reach this net through contacts, breakers and fuses,
    /// sorted: those of the nearest feeds, counted in poles crossed. Empty
    /// when the net defines its own. More than one means the
    /// net is switched between them (a changeover, a reversing starter), which
    /// is not a short.
    pub carried: Vec<PotentialId>,
    /// Every potential that can reach this net through switched poles,
    /// however many, sorted. `carried` keeps only the nearest for labels, so
    /// a transfer switch whose mains path crosses more poles than its
    /// generator path shows only the generator there; checks that ask
    /// "which sources can feed this net" read this instead. Empty when the
    /// net defines its own potential.
    pub reachable: Vec<PotentialId>,
    /// What defines each of `defined`, sorted: a feed symbol, a source
    /// symbol's pin feed or a supply terminal, a wire, or a terminal named
    /// like the potential. A short names both sides here.
    pub sources: Vec<PotentialSource>,
}

/// One definition of a potential on a net.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PotentialSource {
    pub potential: PotentialId,
    /// The symbol, wire or terminal that defines it.
    pub by: AnyId,
}

impl Net {
    fn define(&mut self, potential: PotentialId, by: impl Into<AnyId>) {
        self.defined.push(potential);
        self.sources.push(PotentialSource {
            potential,
            by: by.into(),
        });
    }

    /// The net's potential when exactly one applies; `None` for a net without
    /// one, a short, or a net switched between several.
    pub fn potential(&self) -> Option<PotentialId> {
        match self.potentials.as_slice() {
            [single] => Some(*single),
            _ => None,
        }
    }
}

/// The connectivity graph of one project revision.
///
/// Building one is a full pass (about 15 ms for 10k symbols in a release
/// build; see `examples/scale.rs`). Keep it and rebuild only when
/// [`Netlist::is_current`] says the project changed, never per frame.
#[derive(Debug, Clone)]
pub struct Netlist {
    revision: u64,
    nets: Vec<Net>,
    by_endpoint: HashMap<Endpoint, NetId, IdHash>,
}

/// A quick hash for ids. The netlist is rebuilt after every edit and looks up each endpoint many
/// times; on a large project the standard hasher was a large share of that. The keys are ids the
/// program made itself, so it needs no protection against chosen keys.
#[derive(Default)]
struct IdHasher(u64);

type IdHash = BuildHasherDefault<IdHasher>;

impl IdHasher {
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.mix(u64::from_le_bytes(word));
        }
    }

    fn finish(&self) -> u64 {
        // The table picks a bucket from the low bits and a tag from the high ones.
        self.0 ^ (self.0 >> 32)
    }
}

/// One way across a switched pole: from `from_pin` (in the current net) to
/// `to_pin` (in net `to`) of pole `group` of `symbol`.
#[derive(Debug, Clone, Copy)]
struct PassEdge {
    symbol: SymbolId,
    group: usize,
    from_pin: u16,
    to_pin: u16,
    to: usize,
}

/// How far a potential gets from the nets that define it, walking outward
/// through switched poles: for each net reached, the fewest poles crossed.
///
/// Having crossed a pole, the walk does not cross back out of the pin it
/// arrived on or through the same pole again, so the break and make sides of
/// a changeover contact stay apart (fed from the common, the potential still
/// reaches both), while poles wired in series pass it on. Within one group
/// every pin passes to every other, so a changeover needs two groups
/// (`[common, break]`, `[common, make]`), not one. The walk never enters a
/// net that defines its own potential. Starting nets are not listed.
fn carried_nets(edges: &[Vec<PassEdge>], starts: &[usize], defines: &[bool]) -> Vec<(usize, u32)> {
    type Arrival = Option<(SymbolId, usize, u16)>;
    let mut seen: std::collections::HashSet<(usize, Arrival)> = Default::default();
    let mut distance: Vec<Option<u32>> = vec![None; edges.len()];
    let mut queue: std::collections::VecDeque<(usize, Arrival, u32)> =
        starts.iter().map(|&n| (n, None, 0)).collect();
    while let Some((net, arrival, steps)) = queue.pop_front() {
        if !seen.insert((net, arrival)) {
            continue;
        }
        if arrival.is_some() {
            if defines[net] {
                continue;
            }
            // Breadth first, so the first visit is the shortest.
            distance[net].get_or_insert(steps);
        }
        for edge in &edges[net] {
            let blocked = arrival.is_some_and(|(symbol, group, pin)| {
                symbol == edge.symbol && (group == edge.group || pin == edge.from_pin)
            });
            if !blocked {
                queue.push_back((
                    edge.to,
                    Some((edge.symbol, edge.group, edge.to_pin)),
                    steps + 1,
                ));
            }
        }
    }
    distance
        .into_iter()
        .enumerate()
        .filter_map(|(net, d)| Some((net, d?)))
        .collect()
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            // Keep the smaller index as root so results do not depend on
            // union order.
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent[hi] = lo;
        }
    }

    fn union_all(&mut self, nodes: impl IntoIterator<Item = usize>) {
        let mut nodes = nodes.into_iter();
        if let Some(first) = nodes.next() {
            for n in nodes {
                self.union(first, n);
            }
        }
    }
}

impl Netlist {
    /// Builds the netlist of a project. Linear in the size of the project.
    pub fn build(project: &Project) -> Netlist {
        // Number every endpoint: all pins in symbol order, then junctions.
        let mut endpoints: Vec<Endpoint> = Vec::new();
        let mut first_pin: HashMap<SymbolId, usize, IdHash> = HashMap::default();
        for symbol in project.symbols() {
            first_pin.insert(symbol.id, endpoints.len());
            for pin in 0..symbol.pins.len() {
                let pin = u16::try_from(pin).expect("pin count fits u16");
                endpoints.push(Endpoint::pin(symbol.id, pin));
            }
        }
        for junction in project.junctions() {
            endpoints.push(Endpoint::junction(junction.id));
        }
        let index: HashMap<Endpoint, usize, IdHash> =
            endpoints.iter().enumerate().map(|(i, &e)| (e, i)).collect();
        let pins_of = |symbol: SymbolId, count: usize| {
            let base = first_pin[&symbol];
            base..base + count
        };

        let mut uf = UnionFind::new(endpoints.len());
        // An open end belongs to no node: it joins nothing.
        for wire in project.wires() {
            if let (Some(&a), Some(&b)) = (index.get(&wire.from), index.get(&wire.to)) {
                uf.union(a, b);
            }
        }
        let mut by_terminal: HashMap<_, Vec<usize>, IdHash> = HashMap::default();
        let mut by_interruption: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for symbol in project.symbols() {
            let base = first_pin[&symbol.id];
            for group in &symbol.bridges {
                uf.union_all(group.iter().map(|&p| base + usize::from(p)));
            }
            match &symbol.role {
                SymbolRole::Terminal { .. } => {
                    for pin in 0..symbol.pins.len() {
                        let pin16 = u16::try_from(pin).expect("pin count fits u16");
                        if let Some(terminal) = symbol.terminal_of_pin(pin16) {
                            by_terminal.entry(terminal).or_default().push(base + pin);
                        }
                    }
                }
                SymbolRole::Interruption { name } => {
                    by_interruption
                        .entry(name.as_str())
                        .or_default()
                        .extend(pins_of(symbol.id, symbol.pins.len()));
                }
                _ => {}
            }
        }
        for nodes in by_terminal.values().chain(by_interruption.values()) {
            uf.union_all(nodes.iter().copied());
        }
        // Jumpers: terminals of one strip sharing a jumper group.
        let mut jumpers: HashMap<(DeviceId, u32), Vec<usize>> = HashMap::new();
        for terminal in project.terminals() {
            if let (Some(group), Some(nodes)) = (terminal.jumper, by_terminal.get(&terminal.id))
                && let Some(&node) = nodes.first()
            {
                jumpers
                    .entry((terminal.strip, group))
                    .or_default()
                    .push(node);
            }
        }
        for nodes in jumpers.values() {
            uf.union_all(nodes.iter().copied());
        }
        // Project rule: terminals sharing a designation are one point.
        if project.info().rules.terminals.same_name == SameName::Join {
            for group in project.terminal_designation_groups() {
                uf.union_all(
                    group
                        .iter()
                        .filter_map(|t| by_terminal.get(t)?.first().copied()),
                );
            }
        }

        // Collect nets in order of their first endpoint.
        let mut net_of_root: HashMap<usize, NetId, IdHash> = HashMap::default();
        let mut nets: Vec<Net> = Vec::new();
        let mut by_endpoint = HashMap::with_capacity_and_hasher(endpoints.len(), IdHash::default());
        for (i, &end) in endpoints.iter().enumerate() {
            let root = uf.find(i);
            let id = *net_of_root.entry(root).or_insert_with(|| {
                let id = NetId(u32::try_from(nets.len()).expect("net count fits u32"));
                nets.push(Net {
                    id,
                    endpoints: Vec::new(),
                    wires: Vec::new(),
                    potentials: Vec::new(),
                    defined: Vec::new(),
                    carried: Vec::new(),
                    reachable: Vec::new(),
                    sources: Vec::new(),
                });
                id
            });
            nets[id.0 as usize].endpoints.push(end);
            by_endpoint.insert(end, id);
        }
        let net_of_wire = |wire: &Wire| {
            by_endpoint
                .get(&wire.from)
                .or_else(|| by_endpoint.get(&wire.to))
                .copied()
        };
        for wire in project.wires() {
            if let Some(net) = net_of_wire(wire) {
                nets[net.0 as usize].wires.push(wire.id);
            }
        }
        // Pass-through edges: a potential crosses a switched pole from any
        // of its pins to the others, without joining the nets.
        let mut edges: Vec<Vec<PassEdge>> = vec![Vec::new(); nets.len()];
        for symbol in project.symbols() {
            let base = first_pin[&symbol.id];
            let net_of_pin = |p: u16| by_endpoint[&endpoints[base + usize::from(p)]].0 as usize;
            for (group, pins) in symbol.pass_through.iter().enumerate() {
                for &from_pin in pins {
                    for &to_pin in pins.iter().filter(|&&p| p != from_pin) {
                        edges[net_of_pin(from_pin)].push(PassEdge {
                            symbol: symbol.id,
                            group,
                            from_pin,
                            to_pin,
                            to: net_of_pin(to_pin),
                        });
                    }
                }
            }
        }
        for symbol in project.symbols() {
            if let SymbolRole::PotentialFeed { potential } = symbol.role {
                for node in pins_of(symbol.id, symbol.pins.len()) {
                    let net = by_endpoint[&endpoints[node]].0 as usize;
                    nets[net].define(potential, symbol.id);
                }
            }
        }
        // Source pins define their potential on the pin's net.
        for symbol in project.symbols() {
            let base = first_pin[&symbol.id];
            for feed in &symbol.feeds {
                let net = by_endpoint[&endpoints[base + usize::from(feed.pin)]].0 as usize;
                nets[net].define(feed.potential, symbol.id);
            }
        }
        // Wires with a potential define it on their net.
        for wire in project.wires() {
            if let Some(potential) = wire.potential
                && let Some(net) = net_of_wire(wire)
            {
                nets[net.0 as usize].define(potential, wire.id);
            }
        }
        // Under the rule, a terminal named like a supply potential
        // (`-X4:PE`) defines it, unless its net is that supply's incoming
        // side (`L1.IN`, ahead of the main switch): the strip is labelled L1,
        // but L1 is what comes out of the switch.
        let from_names = project.info().rules.potentials.from_terminal_names;
        let supply: HashMap<&str, Vec<PotentialId>> = project
            .potentials()
            .filter(|p| from_names && p.kind.is_supply())
            .fold(HashMap::new(), |mut by_name, p| {
                by_name.entry(p.name.as_str()).or_default().push(p.id);
                by_name
            });
        for terminal in project.terminals() {
            if let (Some(potential), Some(&node)) = (
                terminal.feed,
                by_terminal.get(&terminal.id).and_then(|n| n.first()),
            ) {
                let net = by_endpoint[&endpoints[node]].0 as usize;
                nets[net].define(potential, terminal.id);
            }
            if let (Some(potentials), Some(nodes)) = (
                supply.get(terminal.name.as_str()),
                by_terminal.get(&terminal.id),
            ) && let Some(&node) = nodes.first()
            {
                let net = by_endpoint[&endpoints[node]].0 as usize;
                let incoming = format!("{}.IN", terminal.name);
                // `L1.IN` merged into another incoming line leaves the strip's `L1`
                // ahead of the switch all the same.
                let merged_away = !project.potentials().any(|p| p.name == incoming)
                    && potentials.iter().any(|&id| {
                        project
                            .potential(id)
                            .is_some_and(|p| p.kind == PotentialKind::Line)
                    });
                let ahead_of_the_switch = nets[net]
                    .defined
                    .iter()
                    .filter_map(|&id| project.potential(id))
                    .any(|p| p.name == incoming || (merged_away && p.name.ends_with(".IN")));
                if !ahead_of_the_switch {
                    for &potential in potentials {
                        nets[net].define(potential, terminal.id);
                    }
                }
            }
        }
        let feeds: BTreeMap<PotentialId, Vec<usize>> =
            nets.iter()
                .enumerate()
                .fold(BTreeMap::new(), |mut feeds, (i, net)| {
                    for &potential in &net.defined {
                        feeds.entry(potential).or_default().push(i);
                    }
                    feeds
                });
        let defines: Vec<bool> = nets.iter().map(|n| !n.defined.is_empty()).collect();
        // Each net keeps the potentials of its nearest feeds (fewest poles
        // crossed). Paths that need several contacts closed at once, as
        // around the loop of a star-delta starter, lose to the direct feed.
        let mut nearest: Vec<(u32, Vec<PotentialId>)> = vec![(u32::MAX, Vec::new()); nets.len()];
        for (potential, starts) in feeds {
            for (net, steps) in carried_nets(&edges, &starts, &defines) {
                nets[net].reachable.push(potential);
                let (best, potentials) = &mut nearest[net];
                if steps < *best {
                    *best = steps;
                    potentials.clear();
                }
                if steps == *best {
                    potentials.push(potential);
                }
            }
        }
        for (net, (_, potentials)) in nets.iter_mut().zip(nearest) {
            net.carried = potentials;
        }
        for net in &mut nets {
            net.endpoints.sort();
            net.wires.sort();
            net.defined.sort();
            net.defined.dedup();
            net.carried.sort();
            net.carried.dedup();
            net.sources.sort();
            net.sources.dedup();
            net.potentials = if net.defined.is_empty() {
                net.carried.clone()
            } else {
                net.defined.clone()
            };
        }
        Netlist {
            revision: project.revision(),
            nets,
            by_endpoint,
        }
    }

    /// The project revision this netlist was built from.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether this netlist still matches the project.
    pub fn is_current(&self, project: &Project) -> bool {
        self.revision == project.revision()
    }

    pub fn nets(&self) -> &[Net] {
        &self.nets
    }

    pub fn net(&self, id: NetId) -> &Net {
        &self.nets[id.0 as usize]
    }

    /// The net an endpoint belongs to.
    pub fn net_of(&self, end: impl Into<Endpoint>) -> Option<NetId> {
        self.by_endpoint.get(&end.into()).copied()
    }

    /// The net a wire belongs to: that of its connected end (either end
    /// when both connect, as they are one net). `None` for a wire open at
    /// both ends.
    pub fn net_of_wire(&self, wire: &Wire) -> Option<NetId> {
        self.net_of(wire.from).or_else(|| self.net_of(wire.to))
    }

    /// Whether two endpoints are electrically connected.
    pub fn connected(&self, a: impl Into<Endpoint>, b: impl Into<Endpoint>) -> bool {
        match (self.net_of(a), self.net_of(b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }

    /// The potential of the net an endpoint is in, when exactly one is assigned.
    pub fn potential_of(&self, end: impl Into<Endpoint>) -> Option<PotentialId> {
        self.net_of(end).and_then(|n| self.net(n).potential())
    }

    /// Nets carrying a potential.
    pub fn nets_with_potential(&self, potential: PotentialId) -> impl Iterator<Item = &Net> {
        self.nets
            .iter()
            .filter(move |n| n.potentials.contains(&potential))
    }

    /// Nets where two or more potentials are defined (a short between them).
    /// A net switched between potentials (`Net::carried`) is not a conflict.
    pub fn potential_conflicts(&self) -> impl Iterator<Item = &Net> {
        self.nets.iter().filter(|n| n.defined.len() > 1)
    }

    /// Devices with a pin in the net, sorted, each once.
    pub fn devices_on_net(&self, project: &Project, net: NetId) -> Vec<DeviceId> {
        let mut devices: Vec<DeviceId> = self
            .net(net)
            .endpoints
            .iter()
            .filter_map(|e| e.as_pin())
            .filter_map(|p| project.symbol(p.symbol)?.device())
            .collect();
        devices.sort();
        devices.dedup();
        devices
    }

    /// Pages the net appears on, sorted, each once.
    pub fn pages_of_net(&self, project: &Project, net: NetId) -> Vec<PageId> {
        let mut pages: Vec<PageId> = self
            .net(net)
            .endpoints
            .iter()
            .filter_map(|&e| match e {
                Endpoint::Pin { symbol, .. } => project.symbol(symbol).map(|s| s.page),
                Endpoint::Junction { junction } => project.junction(junction).map(|j| j.page),
                Endpoint::Free { .. } => None,
            })
            .collect();
        pages.sort();
        pages.dedup();
        pages
    }
}
