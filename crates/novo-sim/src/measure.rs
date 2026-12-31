//! Meter readings: what a multimeter or a clamp meter shows at two points of the drawing, worked
//! out from the same solution the Live view shows.
//!
//! Three readings, as a technician takes them:
//!
//! * **Voltage** between two pins, from the nodal solution of the live circuit
//!   ([`crate::network::analyse_with`]). A net that nothing feeds reads 0 V against anything, but a
//!   net that a winding or lamp ties to a live conductor reads that conductor's voltage, as a real
//!   meter does across an open contact in series with a coil.
//! * **Resistance and continuity** between two pins with the supply isolated. Closed contacts and
//!   conductors are ideal, open contacts and open windings read open (`OL`), and coils, lamps
//!   and motor windings read their estimated winding resistance. Isolated means no coil is
//!   pulled in: contacts a coil drives sit at rest ([`crate::unpowered_poles`]); a held push
//!   button, a welded contact and a cut wire count.
//! * **Current** in the conductor at a pin (a clamp meter): the sum of the currents of the loads
//!   fed through that conductor.
//!
//! Honest limits, repeated in every reading's `note`: conductors have no resistance (cable length
//! is not in the schematic), coil and lamp resistances are estimates from rated power unless the
//! device states them, AC currents of loads on one conductor are added as magnitudes, and
//! fault currents (a hard short) are not shown by the clamp.

use std::collections::{BTreeSet, VecDeque};

use novo_core::{Endpoint, NetId, Netlist, Project, SymbolId};

use crate::PoleState;
use crate::analog::{self, Circuit, GROUND, Wave};
use crate::network::{self, Analysis};

/// What a reading measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Quantity {
    /// Volts between two pins.
    #[default]
    Voltage,
    /// Ohms between two pins, supply isolated; also the continuity beep.
    Resistance,
    /// Amperes in the conductor at one pin (clamp).
    Current,
}

impl Quantity {
    /// The word a lesson file uses: `voltage`, `resistance` (`continuity` is the same reading)
    /// or `current`.
    pub fn parse(text: &str) -> Option<Quantity> {
        match text.trim().to_ascii_lowercase().as_str() {
            "voltage" | "volt" | "volts" => Some(Quantity::Voltage),
            "resistance" | "continuity" | "ohm" | "ohms" => Some(Quantity::Resistance),
            "current" | "amp" | "amps" | "clamp" => Some(Quantity::Current),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Quantity::Voltage => "voltage",
            Quantity::Resistance => "resistance",
            Quantity::Current => "current",
        }
    }

    /// Whether the reading needs two pins (a current needs one).
    pub fn needs_two_pins(self) -> bool {
        self != Quantity::Current
    }
}

/// A resistance above this reads as open, ohms (a multimeter's `OL`).
pub const OPEN_OHMS: f64 = 1.0e6;
/// A resistance below this makes the continuity beep, ohms.
pub const BEEP_OHMS: f64 = 30.0;
/// Below this a voltage reads 0, volts.
const ZERO_VOLTS: f64 = 0.05;

/// One reading, as the meter shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub quantity: Quantity,
    /// The number in base units: volts (signed for DC, RMS for AC), ohms or amperes. Infinite
    /// for an open circuit.
    pub value: f64,
    /// The meter's display: `230 V AC`, `-24.0 V DC`, `0.4 Ω`, `OL`, `1.82 A`.
    pub text: String,
    /// The reading is open (`OL`, no continuity).
    pub open: bool,
    /// The continuity beeper sounds.
    pub beep: bool,
    /// What the number rests on and what it leaves out: shown under the reading.
    pub note: String,
}

impl Reading {
    /// The magnitude a lesson check compares against: volts or amperes as read, ohms for a
    /// resistance, infinite when open.
    pub fn magnitude(&self) -> f64 {
        self.value.abs()
    }
}

/// A voltage as a meter shows it, `230 V`, with one decimal below 100 V.
fn volts_text(v: f64) -> String {
    let a = v.abs();
    if a < ZERO_VOLTS {
        "0.0 V".to_owned()
    } else if a < 100.0 {
        format!("{v:.1} V")
    } else {
        format!("{v:.0} V")
    }
}

fn ohms_text(r: f64) -> String {
    if r >= 100_000.0 {
        format!("{:.0} kΩ", r / 1000.0)
    } else if r >= 1000.0 {
        format!("{:.2} kΩ", r / 1000.0)
    } else if r >= 100.0 {
        format!("{r:.0} Ω")
    } else if r >= 10.0 {
        format!("{r:.1} Ω")
    } else {
        format!("{r:.2} Ω")
    }
}

fn amps_text(a: f64) -> String {
    if a < 0.005 {
        "0.00 A".to_owned()
    } else if a < 0.1 {
        format!("{:.0} mA", a * 1000.0)
    } else if a < 10.0 {
        format!("{a:.2} A")
    } else {
        format!("{a:.1} A")
    }
}

/// The net a probe sits on, if the pin is wired to anything.
fn net_of(netlist: &Netlist, pin: Endpoint) -> Option<NetId> {
    netlist.net_of(pin)
}

/// What the solver could not do, as words for a reading's note: a supply without a voltage, a
/// contradiction at the source.
fn problems(analysis: &Analysis) -> String {
    let mut out = String::new();
    for n in &analysis.notes {
        if matches!(
            n.kind,
            network::NoteKind::Missing | network::NoteKind::Conflict
        ) && !out.contains(&n.text)
        {
            out.push(' ');
            out.push_str(&n.text);
            out.push('.');
        }
    }
    out
}

/// Voltage from `a` (red lead) to `b` (black lead) in a solved circuit.
pub fn voltage(analysis: &Analysis, netlist: &Netlist, a: Endpoint, b: Endpoint) -> Reading {
    let note = format!(
        "From the nodal solution of the live circuit; conductors are ideal. A pin that nothing \
         feeds reads 0 V, but one tied to a live conductor through a coil or a lamp reads that \
         conductor's voltage.{}",
        problems(analysis)
    );
    let (na, nb) = (net_of(netlist, a), net_of(netlist, b));
    let read = |n: Option<NetId>| n.map(|n| analysis.net(n)).unwrap_or_default();
    let (ra, rb) = (read(na), read(nb));
    let ac = ra.ac - rb.ac;
    let dc = ra.dc - rb.dc;
    let (value, text) = if ac.abs() >= dc.abs() && ac.abs() >= ZERO_VOLTS {
        let v = ac.abs();
        (v, format!("{} AC", volts_text(v)))
    } else if dc.abs() >= ZERO_VOLTS {
        (dc, format!("{} DC", volts_text(dc)))
    } else {
        (0.0, volts_text(0.0))
    };
    Reading {
        quantity: Quantity::Voltage,
        value,
        text,
        open: false,
        beep: false,
        note,
    }
}

/// The resistance between `a` and `b` with the supply isolated, `poles` being the contacts as
/// they sit then ([`crate::unpowered_poles`]).
pub fn resistance(
    project: &Project,
    netlist: &Netlist,
    poles: &PoleState,
    a: Endpoint,
    b: Endpoint,
) -> Reading {
    resistance_with(project, netlist, poles, &crate::Faults::default(), a, b)
}

/// [`resistance`] on a plant with injected `faults`: an insulation or earth fault is damage to the
/// wiring, so it is still there with the supply isolated. A leak joins its pin to the potential it
/// touches through [`network::FAULT_OHMS`], an earth leak joins its pin to protective earth through
/// its stated ohms.
pub fn resistance_with(
    project: &Project,
    netlist: &Netlist,
    poles: &PoleState,
    faults: &crate::Faults,
    a: Endpoint,
    b: Endpoint,
) -> Reading {
    let mut note = String::from(
        "Supply isolated, contacts as they sit with every coil released. Conductors and closed \
         contacts have no resistance here; coil, lamp and motor values are estimates from rated \
         power unless the device states them.",
    );
    let (Some(na), Some(nb)) = (net_of(netlist, a), net_of(netlist, b)) else {
        return open_reading(note);
    };
    if na == nb {
        return Reading {
            quantity: Quantity::Resistance,
            value: 0.0,
            text: ohms_text(0.0),
            open: false,
            beep: true,
            note,
        };
    }
    // Closed contacts join nets with no resistance: merge them first (a 1 microohm switch next to
    // a 0.1 nanosiemens leak is more than a solver should be asked to tell apart).
    let count = netlist.nets().len();
    let mut root: Vec<usize> = (0..count).collect();
    fn find(root: &mut [usize], mut n: usize) -> usize {
        while root[n] != n {
            root[n] = root[root[n]];
            n = root[n];
        }
        n
    }
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if !poles.is_closed(symbol.id, g) {
                continue;
            }
            let nets: Vec<usize> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                .map(|n| n.0 as usize)
                .collect();
            for w in nets.windows(2) {
                let (x, y) = (find(&mut root, w[0]), find(&mut root, w[1]));
                root[x] = y;
            }
        }
    }
    let (ra, rb) = (
        find(&mut root, na.0 as usize),
        find(&mut root, nb.0 as usize),
    );
    if ra == rb {
        return Reading {
            quantity: Quantity::Resistance,
            value: 0.0,
            text: ohms_text(0.0),
            open: false,
            beep: true,
            note,
        };
    }
    let mut circuit = Circuit::new();
    for _ in 0..count {
        let n = circuit.node();
        // A floating group still needs an answer: a leak of 10 gigaohms to the meter's ground.
        circuit.resistor(n, GROUND, 1.0e10);
    }
    let mut estimated = false;
    // Injected leaks: pin net to the net that carries the potential it touches.
    let net_of_potential = |p: novo_core::PotentialId| {
        netlist
            .nets()
            .iter()
            .find(|n| n.defined.contains(&p))
            .map(|n| n.id)
    };
    let earth_net = project
        .potentials()
        .find(|p| p.kind == novo_core::PotentialKind::ProtectiveEarth)
        .and_then(|p| net_of_potential(p.id));
    let mut leak_pins: BTreeSet<Endpoint> = BTreeSet::new();
    let mut leak_paths: Vec<(usize, usize, f64)> = Vec::new();
    for &(pin, potential) in &faults.defects.leaks {
        if let (Some(from), Some(to)) = (netlist.net_of(pin), net_of_potential(potential)) {
            leak_pins.insert(pin);
            leak_paths.push((from.0 as usize, to.0 as usize, network::FAULT_OHMS));
        }
    }
    for &(pin, ohms) in &faults.earth_paths {
        if leak_pins.contains(&pin) {
            continue;
        }
        if let (Some(from), Some(to)) = (netlist.net_of(pin), earth_net) {
            leak_paths.push((
                from.0 as usize,
                to.0 as usize,
                ohms.max(network::FAULT_OHMS),
            ));
        }
    }
    if !leak_paths.is_empty() {
        note.push_str(" Injected insulation and earth faults are in the reading.");
    }
    for (from, to, ohms) in leak_paths {
        let (x, y) = (find(&mut root, from) + 1, find(&mut root, to) + 1);
        if x != y {
            circuit.resistor(x, y, ohms);
        }
    }
    for symbol in project.symbols() {
        let winding = crate::is_motor(symbol)
            || ((crate::is_load(symbol) || crate::is_coil(symbol))
                && !symbol.symbol.0.contains("/transformers/transformer_"));
        if !winding {
            continue;
        }
        let Some((ohms, guess)) = network::winding_ohms(project, netlist, symbol) else {
            continue;
        };
        let pins: Vec<usize> = if crate::is_motor(symbol) {
            network::winding_pins(symbol)
        } else {
            vec![0, 1]
        };
        let nodes: Vec<usize> = pins
            .iter()
            .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol.id, p as u16)))
            .map(|n| find(&mut root, n.0 as usize) + 1)
            .collect();
        // Every pair of windings reads the terminal-to-terminal value `ohms`.
        for (i, &x) in nodes.iter().enumerate() {
            for &y in &nodes[i + 1..] {
                if x != y {
                    circuit.resistor(x, y, ohms);
                    estimated |= guess;
                }
            }
        }
    }
    // One ampere pushed from the black lead to the red one: the voltage that appears across the
    // leads is the resistance in ohms.
    circuit.current(rb + 1, ra + 1, Wave::Dc(1.0));
    let Ok(solution) = analog::solve_dc(&circuit) else {
        return open_reading(note);
    };
    let ohms = solution.between(ra + 1, rb + 1).re.abs();
    if ohms >= OPEN_OHMS {
        // An open reading is not an estimate: no winding carried it.
        return open_reading(note);
    }
    if estimated {
        note.push_str(" This reading passes a winding, so it is an estimate.");
    }
    // A meter does not show the nanoohms of an ideal contact.
    let ohms = if ohms < 0.005 { 0.0 } else { ohms };
    Reading {
        quantity: Quantity::Resistance,
        value: ohms,
        text: ohms_text(ohms),
        open: false,
        beep: ohms < BEEP_OHMS,
        note,
    }
}

fn open_reading(note: String) -> Reading {
    Reading {
        quantity: Quantity::Resistance,
        value: f64::INFINITY,
        text: "OL".to_owned(),
        open: true,
        beep: false,
        note,
    }
}

/// The current in the conductor at `at`, as a clamp meter reads it.
///
/// Each running load (a current above a milliampere in the solution) sends its current from every
/// winding pin to the nearest supply along closed contacts; a conductor reads the sum of what
/// runs through it.
pub fn current(
    project: &Project,
    netlist: &Netlist,
    analysis: &Analysis,
    poles: &PoleState,
    extra: &network::Extra,
    faults: &crate::Faults,
    at: Endpoint,
) -> Reading {
    let note = format!(
        "Sum of the currents of the loads fed through this conductor, plus the current of every \
         injected earth or insulation fault it carries (a hard fault taken as {} ohm, an earth leak at \
         its stated ohms without the earth loop), times the factor of an injected overload, from the \
         solution of the live circuit at the nameplate point. Currents on one conductor add as \
         magnitudes. Protective devices are not tripped by it and the supply is stiff, so a hard \
         fault reads its limit, not a prospective short-circuit current.{}",
        network::FAULT_OHMS,
        problems(analysis)
    );
    let none = |note: String| Reading {
        quantity: Quantity::Current,
        value: 0.0,
        text: amps_text(0.0),
        open: false,
        beep: false,
        note,
    };
    let Some(target) = net_of(netlist, at) else {
        return none(note);
    };
    // Net adjacency across closed contacts.
    let count = netlist.nets().len();
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); count];
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if !poles.is_closed(symbol.id, g) {
                continue;
            }
            let nets: Vec<usize> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                .map(|n| n.0 as usize)
                .collect();
            for &x in &nets {
                for &y in &nets {
                    if x != y {
                        edges[x].push(y);
                    }
                }
            }
        }
    }
    let wiring = crate::Wiring::of(project, netlist);
    // A net fed by name from an outlet (a page arrow) is no source: the current comes from there.
    // Only a fed outlet gives its name on, as in the solution.
    let (_, fed) =
        crate::settle_supplies(project, netlist, poles, &[], &Default::default(), &wiring);
    for (net, out) in netlist.nets().iter().zip(&mut edges) {
        for &p in &net.defined {
            out.extend(wiring.outlets.feeders(net.id.0 as usize, p, &fed));
        }
    }
    let is_source = |n: usize| {
        let defined = &netlist.nets()[n].defined;
        !defined.is_empty() && !wiring.behind.contains(&n) && !wiring.outlets.takes_all(n, defined)
    };
    let mut sum = 0.0;
    for flow in &analysis.loads {
        if flow.current < 1e-3 {
            continue;
        }
        let Some(symbol) = project.symbol(flow.symbol) else {
            continue;
        };
        let pins: Vec<usize> = if crate::is_motor(symbol) {
            network::winding_pins(symbol)
        } else {
            vec![0, 1]
        };
        for pin in pins {
            let Some(start) = netlist.net_of(Endpoint::pin(flow.symbol, pin as u16)) else {
                continue;
            };
            if path_to_source(&edges, start.0 as usize, &is_source)
                .is_some_and(|path| path.contains(&(target.0 as usize)))
            {
                sum += flow.current * faults.load_factor.get(&flow.symbol).copied().unwrap_or(1.0);
            }
        }
    }
    // Fault currents: each leak sends (V at the pin - V at the potential) / FAULT_OHMS from the
    // nearest supply, along closed contacts, to the pin and back through the potential's net.
    for &(pin, potential) in &extra.leaks {
        let Some(pin_net) = netlist.net_of(pin) else {
            continue;
        };
        let Some(source) = netlist
            .nets()
            .iter()
            .find(|n| n.defined.contains(&potential))
            .map(|n| n.id)
        else {
            continue;
        };
        if pin_net == source {
            continue;
        }
        let (a, b) = (analysis.net(pin_net), analysis.net(source));
        let amps = (a.ac - b.ac).abs().max((a.dc - b.dc).abs()) / network::FAULT_OHMS;
        if amps < 1e-3 {
            continue;
        }
        let feeds = path_to_source(&edges, pin_net.0 as usize, &is_source)
            .is_some_and(|path| path.contains(&(target.0 as usize)));
        if feeds || source == target {
            sum += amps;
        }
    }
    // An earth leak through a stated resistance (no net changes its potential): the voltage of the
    // net over that resistance, the earth loop not included.
    for &(pin, ohms) in &faults.earth_paths {
        if extra.leaks.iter().any(|(p, _)| *p == pin) {
            continue;
        }
        let Some(pin_net) = netlist.net_of(pin) else {
            continue;
        };
        let reading = analysis.net(pin_net);
        let amps = reading.ac.abs().max(reading.dc.abs()) / ohms.max(network::FAULT_OHMS);
        if amps < 1e-3 {
            continue;
        }
        let feeds = path_to_source(&edges, pin_net.0 as usize, &is_source)
            .is_some_and(|path| path.contains(&(target.0 as usize)));
        if feeds {
            sum += amps;
        }
    }
    Reading {
        quantity: Quantity::Current,
        value: sum,
        text: amps_text(sum),
        open: false,
        beep: false,
        note,
    }
}

/// The nets on a shortest path from `start` to the nearest net that defines a potential.
fn path_to_source(
    edges: &[Vec<usize>],
    start: usize,
    is_source: &impl Fn(usize) -> bool,
) -> Option<Vec<usize>> {
    let mut came: Vec<Option<usize>> = vec![None; edges.len()];
    let mut seen: BTreeSet<usize> = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(n) = queue.pop_front() {
        if is_source(n) {
            let mut path = vec![n];
            let mut at = n;
            while let Some(prev) = came[at] {
                path.push(prev);
                at = prev;
            }
            return Some(path);
        }
        for &m in &edges[n] {
            if seen.insert(m) {
                came[m] = Some(n);
                queue.push_back(m);
            }
        }
    }
    None
}

/// A symbol's pin as the endpoint a probe lands on.
pub fn probe(symbol: SymbolId, pin: u16) -> Endpoint {
    Endpoint::pin(symbol, pin)
}

/// Takes one reading of a live bench: the circuit as the Live view solved it (`settled`, with the
/// `faults` injected and the outputs in `forced` switched on) and, for a resistance, the same
/// plant with the supply isolated (`manual` are the poles set by hand).
///
/// `b` is the second probe; a current reads at `a` only. A voltage or resistance without a
/// second probe reads 0 (the leads are not both on the circuit).
#[allow(clippy::too_many_arguments)]
pub fn take(
    project: &Project,
    netlist: &Netlist,
    settled: &crate::Settled,
    manual: &PoleState,
    faults: &crate::Faults,
    forced: &BTreeSet<SymbolId>,
    quantity: Quantity,
    a: Endpoint,
    b: Option<Endpoint>,
) -> Reading {
    let extra = network::Extra::from_faults(faults)
        .with_drives(crate::output_drives(project, &faults.drive_outputs(forced)));
    match quantity {
        Quantity::Voltage => {
            let analysis = network::analyse_with(project, netlist, &settled.poles, &extra);
            voltage(&analysis, netlist, a, b.unwrap_or(a))
        }
        Quantity::Resistance => {
            let poles = crate::unpowered_poles(project, manual, faults);
            resistance_with(project, netlist, &poles, faults, a, b.unwrap_or(a))
        }
        Quantity::Current => {
            let analysis = network::analyse_with(project, netlist, &settled.poles, &extra);
            current(
                project,
                netlist,
                &analysis,
                &settled.poles,
                &extra,
                faults,
                a,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed contact reads nothing, an open one reads open, a resistor reads its ohms.
    #[test]
    fn the_probe_circuit_reads_what_sits_between_the_leads() {
        let read = |build: &dyn Fn(&mut Circuit)| {
            let mut c = Circuit::new();
            let (a, b) = (c.node(), c.node());
            c.resistor(a, GROUND, 1.0e10);
            c.resistor(b, GROUND, 1.0e10);
            build(&mut c);
            c.current(b, a, Wave::Dc(1.0));
            let s = analog::solve_dc(&c).expect("solves");
            s.between(a, b).re.abs()
        };
        let open = read(&|_| {});
        assert!(open > OPEN_OHMS, "{open}");
        let r = read(&|c| {
            c.resistor(1, 2, 470.0);
        });
        assert!((r - 470.0).abs() < 0.5, "{r}");
    }

    /// PC2-197: a 24 V DC coil with nothing feeding it read as a 230 V one, 17.6 kOhm.
    #[test]
    fn a_dead_coil_reads_by_its_own_rated_voltage() {
        use novo_core::{DeviceTag, Document, Page, Pin, Placement, Point, SymbolRole};
        let mut doc = Document::default();
        let (coil, _) = doc
            .transact("set up", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<Page>(page, |p| p.structure = "+CAB".parse().unwrap())?;
                let k = tx.add_device(DeviceTag::parse("-K1").unwrap(), "")?;
                let part = tx.add_part("Generic", "CONT-24VDC")?;
                tx.update::<novo_core::Part>(part, |p| {
                    p.description = "Contactor 3 pole, coil 24 V DC".into();
                })?;
                tx.update::<novo_core::Device>(k, |d| d.parts.push(part))?;
                tx.place_symbol(
                    page,
                    "iec/coils/coil",
                    Placement::at(Point::new(40.0, 40.0)),
                    vec![Pin::new("A1", 0.0, 0.0), Pin::new("A2", 0.0, 10.0)],
                    SymbolRole::Device {
                        device: k,
                        main: true,
                    },
                )
            })
            .unwrap();
        let symbol = doc.project().symbol(coil).unwrap();
        let netlist = Netlist::build(doc.project());
        let (ohms, _) = network::winding_ohms(doc.project(), &netlist, symbol).unwrap();
        assert!((ohms - 192.0).abs() < 1.0, "{ohms}");
    }

    /// B7-522: an open reading across two separate coils said it "passes a winding, so it is an
    /// estimate"; only a reading that really goes through a winding is one.
    #[test]
    fn an_open_reading_is_not_called_an_estimate() {
        use novo_core::{DeviceTag, Document, Page, Pin, Placement, Point, SymbolRole};
        let mut doc = Document::default();
        let ((k1, k2), _) = doc
            .transact("set up", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<Page>(page, |p| p.structure = "+CAB".parse().unwrap())?;
                let mut coil = |tag: &str, x: f64| {
                    let k = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                    tx.place_symbol(
                        page,
                        "iec/coils/coil",
                        Placement::at(Point::new(x, 40.0)),
                        vec![Pin::new("A1", 0.0, 0.0), Pin::new("A2", 0.0, 10.0)],
                        SymbolRole::Device {
                            device: k,
                            main: true,
                        },
                    )
                };
                Ok((coil("-K1", 40.0)?, coil("-K2", 80.0)?))
            })
            .unwrap();
        let project = doc.project();
        let netlist = Netlist::build(project);
        let (poles, faults) = (PoleState::default(), crate::Faults::default());
        let read = |a: (SymbolId, u16), b: (SymbolId, u16)| {
            resistance_with(
                project,
                &netlist,
                &poles,
                &faults,
                probe(a.0, a.1),
                probe(b.0, b.1),
            )
        };
        let open = read((k1, 0), (k2, 0));
        assert!(open.open, "{open:?}");
        assert!(!open.note.contains("passes a winding"), "{}", open.note);
        let through = read((k1, 0), (k1, 1));
        assert!(!through.open, "{through:?}");
        assert!(
            through.note.contains("passes a winding"),
            "{}",
            through.note
        );
    }
}
