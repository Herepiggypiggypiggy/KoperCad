//! Whether the current of a wire goes out and back over one phase, two
//! phases or three: what decides the formula and the reference voltage of a
//! voltage drop. The potential alone does not say: `L1` of a 400 V system
//! feeds a 230 V socket, a 400 V two-phase heater and a three-phase motor.
//!
//! The count is the number of line conductors of the loads fed through the
//! wire: the most that any one load device has (its wired potentials, or its
//! terminals named `U V W` or `L1 L2 L3`). With no load beyond the wire, the
//! devices the wire ends on decide.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use novo_core::{
    DeviceId, Endpoint, NetId, Netlist, PotentialId, PotentialKind, Project, SymbolInstance,
    SymbolRole, Wire,
};

use crate::calc::drop::Supply;

/// Line voltages from here up have a phase voltage of their own (400/230).
const FOUR_WIRE_MIN_V: f64 = 380.0;

/// The drawing, indexed once to answer [`Feeds::lines`] for many wires.
pub struct Feeds<'a> {
    project: &'a Project,
    netlist: &'a Netlist,
    /// The symbols with a pin on each net.
    on_net: BTreeMap<NetId, Vec<&'a SymbolInstance>>,
    /// Nets joined by the poles of a device.
    through: BTreeMap<NetId, Vec<NetId>>,
    /// Poles away from the nearest potential feed.
    depth: BTreeMap<NetId, u32>,
    of_device: BTreeMap<DeviceId, Vec<&'a SymbolInstance>>,
}

fn pins(symbol: &SymbolInstance) -> impl Iterator<Item = (Endpoint, &str)> {
    symbol.pins.iter().enumerate().filter_map(|(i, p)| {
        let i = u16::try_from(i).ok()?;
        Some((Endpoint::pin(symbol.id, i), p.name.as_str()))
    })
}

fn device_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    match symbol.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

impl<'a> Feeds<'a> {
    pub fn new(project: &'a Project, netlist: &'a Netlist) -> Self {
        let mut feeds = Feeds {
            project,
            netlist,
            on_net: BTreeMap::new(),
            through: BTreeMap::new(),
            depth: BTreeMap::new(),
            of_device: BTreeMap::new(),
        };
        let mut queue = VecDeque::new();
        for symbol in project.symbols() {
            if let Some(device) = device_of(symbol) {
                feeds.of_device.entry(device).or_default().push(symbol);
            }
            for (end, _) in pins(symbol) {
                let Some(net) = netlist.net_of(end) else {
                    continue;
                };
                feeds.on_net.entry(net).or_default().push(symbol);
                if matches!(symbol.role, SymbolRole::PotentialFeed { .. })
                    && feeds.depth.insert(net, 0).is_none()
                {
                    queue.push_back(net);
                }
            }
            for group in &symbol.pass_through {
                let nets: Vec<NetId> = group
                    .iter()
                    .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                    .collect();
                for pair in nets.windows(2).filter(|p| p[0] != p[1]) {
                    feeds.through.entry(pair[0]).or_default().push(pair[1]);
                    feeds.through.entry(pair[1]).or_default().push(pair[0]);
                }
            }
        }
        while let Some(net) = queue.pop_front() {
            let next = feeds.depth[&net] + 1;
            for &other in feeds.through.get(&net).into_iter().flatten() {
                feeds.depth.entry(other).or_insert_with(|| {
                    queue.push_back(other);
                    next
                });
            }
        }
        feeds
    }

    /// The line potential on a pin, if it has one at `volts`: a transformer
    /// secondary of another voltage is not a conductor of this circuit.
    fn line_at(&self, end: Endpoint, volts: Option<f64>) -> Option<PotentialId> {
        let net = self.netlist.net_of(end)?;
        let id = self.netlist.net(net).potential()?;
        let p = self.project.potential(id)?;
        let same = p.voltage.is_none() || p.voltage == volts;
        (p.kind == PotentialKind::Line && same).then_some(id)
    }

    fn on_neutral(&self, end: Endpoint) -> bool {
        self.netlist
            .net_of(end)
            .and_then(|n| self.netlist.net(n).potential())
            .and_then(|p| self.project.potential(p))
            .is_some_and(|p| p.kind == PotentialKind::Neutral)
    }

    /// The line conductors of a set of symbols of one device: its line
    /// potentials and the wired pins that carry no potential at all (the
    /// output of a switch often has none), or three when it has terminals for
    /// three phases.
    fn lines_of(&self, symbols: &[&SymbolInstance], volts: Option<f64>) -> usize {
        let mut wired = BTreeSet::new();
        let mut unmarked = BTreeSet::new();
        let mut named = BTreeSet::new();
        for symbol in symbols {
            // Open pins count on a small load that shows its supply side: a
            // module's signal pins are not supply conductors.
            let supplied = symbol.pins.len() <= 4
                && pins(symbol).any(|(end, name)| {
                    name.eq_ignore_ascii_case("N")
                        || self.line_at(end, volts).is_some()
                        || self.on_neutral(end)
                });
            for (end, name) in pins(symbol) {
                let name = name.to_ascii_uppercase();
                match phase_of(&name) {
                    Some(phase) => {
                        named.insert(phase);
                    }
                    None if matches!(name.as_str(), "N" | "PE") => continue,
                    None => {}
                }
                let Some(net) = self.netlist.net_of(end) else {
                    continue;
                };
                wired.extend(self.line_at(end, volts));
                if supplied
                    && self.netlist.net(net).potential().is_none()
                    && self.project.wires_at(end).next().is_some()
                {
                    unmarked.insert(net);
                }
            }
        }
        if named.len() == 3 || symbols.iter().any(|s| self.three_poles(s)) {
            3
        } else {
            (wired.len() + unmarked.len()).min(3)
        }
    }

    /// A three-pole device drawn without its poles joined (an overload relay
    /// with bridges): connection points 1 to 6 with 1, 3 and 5 wired.
    fn three_poles(&self, symbol: &SymbolInstance) -> bool {
        symbol.pins.len() == 6
            && ["1", "3", "5"].iter().all(|n| {
                pins(symbol)
                    .any(|(end, name)| name == *n && self.project.wires_at(end).next().is_some())
            })
    }

    /// The most line conductors any of these devices has.
    fn most(&self, devices: &BTreeSet<DeviceId>, volts: Option<f64>) -> Option<usize> {
        devices
            .iter()
            .filter_map(|d| self.of_device.get(d))
            .map(|all| {
                // A contactor's coil is not fed by what its poles switch: take
                // the symbols that draw, when the device has any.
                let loads: Vec<&SymbolInstance> = all
                    .iter()
                    .copied()
                    .filter(|s| s.pass_through.is_empty())
                    .collect();
                self.lines_of(if loads.is_empty() { all } else { &loads }, volts)
            })
            .max()
            .filter(|n| *n > 0)
    }

    /// The load devices reached from `start` without using `without`, and
    /// whether a potential feed is reached.
    fn side(&self, start: Endpoint, without: &Wire) -> (bool, BTreeSet<DeviceId>) {
        let (mut fed, mut loads) = (false, BTreeSet::new());
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            let mut next: Vec<Endpoint> = self
                .project
                .wires_at(at)
                .filter(|w| *w != without.id)
                .filter_map(|w| self.project.wire(w))
                .map(|w| if w.from == at { w.to } else { w.from })
                .collect();
            if let Endpoint::Pin { symbol, pin } = at
                && let Some(s) = self.project.symbol(symbol)
            {
                if matches!(s.role, SymbolRole::PotentialFeed { .. }) {
                    fed = true;
                } else if let Some(device) = device_of(s) {
                    if s.pass_through.is_empty() {
                        loads.insert(device);
                    }
                } else {
                    // A terminal or a sheet link: the conductor goes on.
                    let here = self.netlist.net_of(at);
                    next.extend(
                        pins(s)
                            .map(|(end, _)| end)
                            .filter(|end| self.netlist.net_of(*end) == here),
                    );
                }
                for group in s.pass_through.iter().filter(|g| g.contains(&pin)) {
                    next.extend(group.iter().map(|&p| Endpoint::pin(symbol, p)));
                }
            }
            for end in next {
                if seen.insert(end) {
                    queue.push_back(end);
                }
            }
        }
        (fed, loads)
    }

    /// 1, 2 or 3 line conductors for the circuit this wire is part of; `None`
    /// when the drawing does not say.
    pub fn lines(&self, wire: &Wire) -> Option<usize> {
        let volts = self
            .netlist
            .net_of_wire(wire)
            .and_then(|n| self.netlist.net(n).potential())
            .and_then(|p| self.project.potential(p))
            .and_then(|p| p.voltage);
        // What lies beyond the wire, seen from the supply. A potential feed
        // behind one end decides; without one, the connection point numbers.
        let (from, to) = (self.side(wire.from, wire), self.side(wire.to, wire));
        let to_is_beyond = match (from.0, to.0) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => match (self.is_supply_end(wire.from), self.is_supply_end(wire.to)) {
                (a, b) if a == b => None,
                (Some(a), _) => Some(a),
                (None, Some(b)) => Some(!b),
                (None, None) => None,
            },
        };
        to_is_beyond
            .and_then(|yes| self.most(if yes { &to.1 } else { &from.1 }, volts))
            .or_else(|| self.lines_on_net(wire, volts))
    }

    /// Whether a wire end faces the supply, from the pin it is on: connection
    /// points of a switching device are numbered odd on the line side and
    /// even on the load side (IEC 60445), and a load is never the supply.
    fn is_supply_end(&self, end: Endpoint) -> Option<bool> {
        let Endpoint::Pin { symbol, pin } = end else {
            return None;
        };
        let symbol = self.project.symbol(symbol)?;
        if symbol.pass_through.is_empty() {
            return device_of(symbol).map(|_| false);
        }
        let number: u32 = symbol.pins.get(usize::from(pin))?.name.parse().ok()?;
        Some(number.is_multiple_of(2))
    }

    /// The same from the nets, for a drawing whose wires do not show the way
    /// (sheet links, a ring): the wire's net and everything farther away.
    fn lines_on_net(&self, wire: &Wire, volts: Option<f64>) -> Option<usize> {
        let start = self.netlist.net_of_wire(wire)?;
        if self.depth.is_empty() {
            return None;
        }
        let mut nets = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(net) = queue.pop_front() {
            for &other in self.through.get(&net).into_iter().flatten() {
                let away = match (self.depth.get(&net), self.depth.get(&other)) {
                    (Some(a), Some(b)) => b > a,
                    _ => true,
                };
                if away && nets.insert(other) {
                    queue.push_back(other);
                }
            }
        }
        let loads: BTreeSet<DeviceId> = nets
            .iter()
            .flat_map(|n| self.on_net.get(n).into_iter().flatten())
            .filter(|s| s.pass_through.is_empty())
            .filter_map(|s| device_of(s))
            .collect();
        self.most(&loads, volts).or_else(|| {
            self.most(
                &self
                    .on_net
                    .get(&start)
                    .into_iter()
                    .flatten()
                    .filter_map(|s| device_of(s))
                    .collect(),
                volts,
            )
        })
    }
}

/// The phase a terminal name stands for: `U1`, `1U` and `L1` are the first.
fn phase_of(name: &str) -> Option<u8> {
    match name {
        "L1" => Some(1),
        "L2" => Some(2),
        "L3" => Some(3),
        _ => match name.trim_matches(|c: char| c.is_ascii_digit()) {
            "U" => Some(1),
            "V" => Some(2),
            "W" => Some(3),
            _ => None,
        },
    }
}

/// The formula and reference voltage for a drop on a circuit with `lines`
/// line conductors at `line_voltage` between phases. One line of a 400 V
/// system is a phase-to-neutral circuit at `400 / √3`.
pub fn drop_basis(lines: usize, line_voltage: f64) -> (Supply, f64) {
    match lines {
        1 if line_voltage >= FOUR_WIRE_MIN_V => (Supply::TwoWire, line_voltage / 3.0_f64.sqrt()),
        1 | 2 => (Supply::TwoWire, line_voltage),
        _ => (Supply::ThreePhase, line_voltage),
    }
}

/// [`drop_basis`] for a wire on a line potential; a drawing that does not
/// say is taken by its voltage, three-phase from 380 V.
pub fn line_drop_basis(feeds: &Feeds<'_>, wire: &Wire, line_voltage: f64) -> (Supply, f64) {
    let lines = feeds
        .lines(wire)
        .unwrap_or(if line_voltage >= FOUR_WIRE_MIN_V {
            3
        } else {
            2
        });
    drop_basis(lines, line_voltage)
}
