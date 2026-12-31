//! Simulation engine (owned by WS-19, Phase 4): solves the connectivity graph
//! step by step for energized conductors, coil and contact states and timers.
//!
//! First piece: live potentials. The netlist shows the *declared* potentials
//! (what the drawing says each conductor carries, with every switched pole
//! counted as able to conduct). A [`PoleState`] says which switched poles are
//! closed right now, and [`solve`] returns the potential each net carries
//! under that state. Nothing here is stored in the project: the declared
//! potential stays what is drawn, the live one is a view on top of it.
//!
//! A potential flows from the nets that define it through closed poles into
//! nets that define nothing of their own; it never enters a net that has its
//! own definition, and a net reached by two different potentials is `Shorted`.
//! A pole is one group of `SymbolInstance::pass_through`: with the group
//! closed every pin of it conducts to every other.
//!
//! A converter or transformer (power supply, drive, rectifier, transformer) defines its output
//! potentials only while its wired input carries a potential: behind an open breaker its output is
//! dead. One whose input pins are not wired to anything stays a plain source, so a drawing that
//! shows only the output side still has its supply.

pub mod analog;
pub mod cog;
mod coupling;
mod devices;
pub mod explain;
pub mod fault;
pub mod feeder;
pub mod inject;
mod loads;
pub mod machine;
pub mod measure;
pub mod network;
pub mod order;
mod outlet;
pub mod pins;
mod plc;
pub mod program;
pub mod protection;
mod pull_in;
pub mod recorder;
pub mod recorder_measure;
pub mod recorder_trigger;
pub mod scenario;
pub mod study;
pub mod timing;
pub mod trace;
pub mod transformer;
pub mod walkthrough;
pub mod winch_build;
pub mod winch_check;

pub use coupling::{
    Clock, DEFAULT_DELAY, Faults, Settled, TimerMode, delay_seconds, is_coil, is_timer_contact,
    settle, settle_faulted, settle_timed, timer_mode, unpowered_poles,
};
pub use devices::{
    DeviceStates, Direction, MotorRun, TimerKind, TimerProgress, device_states, is_lamp, is_motor,
    lamp_color, phase_number, timer_progress,
};
pub use plc::{inputs_seen, is_plc_input, is_plc_output, output_drives};

pub use coupling::rest_state;
pub use loads::{is_load, loads_on};

use std::collections::{HashSet, VecDeque};

use novo_core::{Endpoint, NetId, Netlist, PotentialId, Project, SymbolId};

/// Which switched poles are closed: `(symbol, group index into
/// `SymbolInstance::pass_through`)`. Everything not listed is open, so the
/// default state is a plant at rest with all contacts drawn open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PoleState {
    closed: HashSet<(SymbolId, usize)>,
}

impl PoleState {
    /// Every pole open.
    pub fn all_open() -> Self {
        Self::default()
    }

    /// Closes (`true`) or opens (`false`) one pole.
    pub fn set(&mut self, symbol: SymbolId, group: usize, closed: bool) {
        if closed {
            self.closed.insert((symbol, group));
        } else {
            self.closed.remove(&(symbol, group));
        }
    }

    /// Closes or opens every pole of a symbol (a contactor's main contacts).
    pub fn set_all(&mut self, project: &Project, symbol: SymbolId, closed: bool) {
        let groups = project.symbol(symbol).map_or(0, |s| s.pass_through.len());
        for group in 0..groups {
            self.set(symbol, group, closed);
        }
    }

    pub fn is_closed(&self, symbol: SymbolId, group: usize) -> bool {
        self.closed.contains(&(symbol, group))
    }
}

/// What one net carries under a [`PoleState`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Live {
    /// Nothing reaches this net.
    #[default]
    Dead,
    /// Exactly one potential.
    Carries(PotentialId),
    /// Two or more different potentials meet here.
    Shorted(Vec<PotentialId>),
}

impl Live {
    pub fn potential(&self) -> Option<PotentialId> {
        match self {
            Live::Carries(p) => Some(*p),
            _ => None,
        }
    }
}

/// The live potential of every net of one netlist.
#[derive(Debug, Clone)]
pub struct Solution {
    nets: Vec<Live>,
}

impl Solution {
    pub fn net(&self, net: NetId) -> &Live {
        &self.nets[net.0 as usize]
    }

    /// What the net of `end` carries; `Dead` for an endpoint in no net.
    pub fn of(&self, netlist: &Netlist, end: impl Into<Endpoint>) -> &Live {
        static DEAD: Live = Live::Dead;
        netlist.net_of(end).map_or(&DEAD, |n| self.net(n))
    }
}

/// Solves live potentials: each net that defines potentials keeps them; a
/// defined potential then flows breadth first through closed poles into
/// nets with no definition of their own.
pub fn solve(project: &Project, netlist: &Netlist, state: &PoleState) -> Solution {
    solve_driven(project, netlist, state, &[])
}

/// [`solve`] with outputs switched on: each `(pin, potential)` puts that
/// potential on the pin's net, as a source, unless the net defines potentials
/// of its own.
pub fn solve_driven(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    drives: &[(Endpoint, PotentialId)],
) -> Solution {
    solve_with(project, netlist, state, drives, &Defects::default())
}

/// What injected defects change in a solution (see [`inject`]): potentials that are gone from
/// the plant, and pins that leak into a potential even where the net defines its own.
#[derive(Debug, Clone, Default)]
pub struct Defects {
    /// A supply that is lost: no net carries it any more (a phase gone).
    pub lost: std::collections::BTreeSet<PotentialId>,
    /// A pin joined to a potential by a fault: the net then carries it too, so a net with a
    /// potential of its own becomes `Shorted`.
    pub leaks: Vec<(Endpoint, PotentialId)>,
    /// Two pins joined by a closed contact the symbol does not draw as a pole (a contact of a
    /// device model on a block symbol): potentials pass between their nets.
    pub links: Vec<(Endpoint, Endpoint)>,
}

/// [`solve_driven`] with injected [`Defects`].
pub fn solve_with(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    drives: &[(Endpoint, PotentialId)],
    defects: &Defects,
) -> Solution {
    let wiring = Wiring::of(project, netlist);
    settle_supplies(project, netlist, state, drives, defects, &wiring).0
}

/// What the drawing alone decides about its supplies, whatever is switched: the converters and
/// the outlets. A run that solves one drawing many times finds it once.
#[derive(Debug)]
pub(crate) struct Wiring {
    gates: Vec<Gate>,
    outlets: outlet::Outlets,
}

impl Wiring {
    pub(crate) fn of(project: &Project, netlist: &Netlist) -> Self {
        let gates = converter_gates(project, netlist);
        let outlets = outlet::find(project, netlist, &gates);
        Self { gates, outlets }
    }
}

/// [`solve_with`] for a caller that already has the drawing's [`Wiring`].
pub(crate) fn solve_wired(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    drives: &[(Endpoint, PotentialId)],
    defects: &Defects,
    wiring: &Wiring,
) -> Solution {
    settle_supplies(project, netlist, state, drives, defects, wiring).0
}

/// [`solve_with`], with which supply names behind a switch or power supply stand.
fn settle_supplies(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    drives: &[(Endpoint, PotentialId)],
    defects: &Defects,
    wiring: &Wiring,
) -> (Solution, Vec<bool>) {
    // A converter or transformer whose input is wired gives its output only while the input
    // carries something, and a supply named again behind a switch is fed through that switch
    // (see [`outlet`]): solve, see which of them are fed, solve again until it settles (a
    // converter can feed the input of the next one). Without either this is one pass.
    let Wiring { gates, outlets } = wiring;
    let mut active: std::collections::BTreeSet<novo_core::SymbolId> = Default::default();
    let mut fed = outlets.fed(state, None);
    let mut solution = solve_pass(
        project, netlist, state, drives, defects, gates, &active, outlets, &fed,
    );
    // A lost supply gives a drive no run command. Another supply that reaches the input
    // arrives in what its net carries.
    let fed_drives: Vec<(Endpoint, PotentialId)> = drives
        .iter()
        .copied()
        .filter(|(_, p)| !defects.lost.contains(p))
        .collect();
    for _ in 0..gates.len() + outlets.len() {
        let next: std::collections::BTreeSet<novo_core::SymbolId> = gates
            .iter()
            .filter(|g| {
                g.inputs
                    .iter()
                    .all(|&n| !matches!(solution.nets[n], Live::Dead))
                    && g.commanded(project, netlist, state, &fed_drives, &solution)
            })
            .map(|g| g.symbol)
            .collect();
        let next_fed = outlets.fed(state, Some(&solution));
        if next == active && next_fed == fed {
            break;
        }
        (active, fed) = (next, next_fed);
        solution = solve_pass(
            project, netlist, state, drives, defects, gates, &active, outlets, &fed,
        );
    }
    (solution, fed)
}

/// A source device whose output exists only while its input is live: the nets of its wired
/// input pins.
#[derive(Clone, Debug)]
struct Gate {
    symbol: novo_core::SymbolId,
    inputs: Vec<usize>,
    /// The nets of its output pins, to which a drawing may give a supply's name.
    outputs: Vec<usize>,
    /// A frequency drive (see [`motors_waiting`]).
    drive: bool,
    /// The nets of a drawn run command: the drive's `U1:DI1`, fed through contacts. Empty
    /// when the drawing draws none; the drive then runs on its supply alone.
    command: Vec<usize>,
}

impl Gate {
    /// Whether the drive has its run command: a DC supply (or a driven output) reaches the
    /// drawn input through closed contacts.
    fn commanded(
        &self,
        project: &Project,
        netlist: &Netlist,
        state: &PoleState,
        drives: &[(Endpoint, PotentialId)],
        solution: &Solution,
    ) -> bool {
        if self.command.is_empty() {
            return true;
        }
        let mut reached: std::collections::BTreeSet<usize> = self.command.iter().copied().collect();
        through_closed_poles(project, netlist, state, &mut reached);
        let kind = |p: PotentialId| project.potential(p).map(|p| p.kind);
        let dc = |p: PotentialId| kind(p) == Some(novo_core::PotentialKind::DcPositive);
        let signal = |p: PotentialId| kind(p) == Some(novo_core::PotentialKind::Signal);
        reached.iter().any(|&n| match &solution.nets[n] {
            Live::Carries(p) => dc(*p),
            // The input's own signal name beside the supply that reaches it is no short.
            Live::Shorted(all) => {
                all.iter().any(|&p| dc(p)) && all.iter().all(|&p| dc(p) || signal(p))
            }
            Live::Dead => false,
        }) || drives.iter().any(|&(pin, p)| {
            dc(p)
                && netlist
                    .net_of(pin)
                    .is_some_and(|n| reached.contains(&(n.0 as usize)))
        })
    }
}

/// Grows `reached` over every closed pole that touches it.
fn through_closed_poles(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    reached: &mut std::collections::BTreeSet<usize>,
) {
    let net = |symbol, pin| {
        netlist
            .net_of(Endpoint::pin(symbol, pin))
            .map(|n| n.0 as usize)
    };
    loop {
        let before = reached.len();
        for symbol in project.symbols() {
            for (g, group) in symbol.pass_through.iter().enumerate() {
                let nets: Vec<usize> = group.iter().filter_map(|&p| net(symbol.id, p)).collect();
                if state.is_closed(symbol.id, g) && nets.iter().any(|n| reached.contains(n)) {
                    reached.extend(nets);
                }
            }
        }
        if reached.len() == before {
            break;
        }
    }
}

/// The nets on which a drawing names the run input of the drive `symbol` (`U1:DI1` for a drive
/// tagged `-U1`).
fn run_command_nets(
    project: &Project,
    netlist: &Netlist,
    symbol: novo_core::SymbolId,
) -> Vec<usize> {
    let Some(tag) = project
        .pin_designation(novo_core::PinRef::new(symbol, 0))
        .and_then(|d| Some(d.rsplit_once(':')?.0.rsplit_once('-')?.1.to_owned()))
    else {
        return Vec::new();
    };
    let name = format!("{tag}:DI1");
    project
        .symbols()
        .filter(|s| {
            matches!(&s.role, novo_core::SymbolRole::PotentialFeed { potential }
                if project.potential(*potential).is_some_and(|p| p.name == name))
        })
        .filter_map(|s| netlist.net_of(Endpoint::pin(s.id, 0)))
        .map(|n| n.0 as usize)
        .collect()
}

/// The converters and transformers with a wired input. A device whose input pins are not wired
/// to anything stays a plain source (an example may draw only the output side of a supply).
fn converter_gates(project: &Project, netlist: &Netlist) -> Vec<Gate> {
    use novo_symbols::{Library, Pack};
    let mut out = Vec::new();
    for symbol in project.symbols() {
        let Some(pack) = Pack::of(&symbol.symbol.0) else {
            continue;
        };
        let Some(def) = Library::shared(pack).get(&symbol.symbol.0) else {
            continue;
        };
        let b = &def.behavior;
        // A brake rectifier module is a plain box to the drawing, but a converter here: a
        // drawing names its DC side as a supply, which must die with its AC feed.
        let ports = if symbol.symbol.0.contains("/modules/brake_rectifier") {
            vec![vec!["AC1", "AC2"], vec!["DC1", "DC2"]]
        } else if matches!(b.kind.as_str(), "converter" | "transformer")
            && b.params.get("carries").and_then(|v| v.as_bool()) != Some(true)
        {
            b.ports()
        } else {
            continue;
        };
        let [input, output] = &ports[..] else {
            continue;
        };
        let outputs: Vec<usize> = output
            .iter()
            .filter_map(|id| symbol.pins.iter().position(|p| p.name == *id))
            .filter_map(|i| u16::try_from(i).ok())
            .filter_map(|i| netlist.net_of(Endpoint::pin(symbol.id, i)))
            .map(|n| n.0 as usize)
            .collect();
        let inputs: Vec<usize> = input
            .iter()
            .filter_map(|id| symbol.pins.iter().position(|p| p.name == *id))
            .filter_map(|i| u16::try_from(i).ok())
            .filter_map(|i| netlist.net_of(Endpoint::pin(symbol.id, i)))
            .map(|n| n.0 as usize)
            .filter(|&n| {
                // Wired: the net has more than this device's own pins on it.
                netlist.nets()[n].endpoints.iter().any(|e| match e {
                    Endpoint::Pin { symbol: s, .. } => *s != symbol.id,
                    _ => true,
                })
            })
            .collect();
        if !inputs.is_empty() {
            let drive = def.function.as_str() == "converter.vfd";
            out.push(Gate {
                command: if drive {
                    run_command_nets(project, netlist, symbol.id)
                } else {
                    Vec::new()
                },
                drive,
                symbol: symbol.id,
                inputs,
                outputs,
            });
        }
    }
    out
}

/// The motors on a powered frequency drive whose holding brake is shut: a braked drive releases
/// its brake when it has its enable and run command, so until then the motor stands. A brake
/// belongs to the motors drawn on its page. A drive without a brake runs on its supply, which
/// the pump and fan drawings switch with a contactor as the run command. A drive whose run input
/// is drawn (`U1:DI1`) and not fed gives no output: its motors are the third set.
pub(crate) fn motors_waiting(
    project: &Project,
    netlist: &Netlist,
    settled: &Settled,
) -> [std::collections::BTreeSet<novo_core::SymbolId>; 3] {
    let powered: Vec<Gate> = converter_gates(project, netlist)
        .into_iter()
        .filter(|g| {
            g.drive
                && g.inputs
                    .iter()
                    .all(|&n| !matches!(settled.solution.nets[n], Live::Dead))
        })
        .collect();
    if powered.is_empty() {
        return Default::default();
    }
    let (on, off): (Vec<Gate>, Vec<Gate>) = powered
        .into_iter()
        .partition(|g| g.commanded(project, netlist, &settled.poles, &[], &settled.solution));
    let net = |symbol, pin| {
        netlist
            .net_of(Endpoint::pin(symbol, pin))
            .map(|n| n.0 as usize)
    };
    // Through terminals, contactors and isolators to the motor.
    let motors = |gates: Vec<Gate>| {
        let mut reached: std::collections::BTreeSet<usize> =
            gates.into_iter().flat_map(|g| g.outputs).collect();
        through_closed_poles(project, netlist, &settled.poles, &mut reached);
        project
            .symbols()
            .filter(|s| is_motor(s))
            .filter(|s| {
                s.pins.iter().enumerate().any(|(i, p)| {
                    !p.name.to_ascii_uppercase().starts_with("PE")
                        && u16::try_from(i)
                            .ok()
                            .and_then(|i| net(s.id, i))
                            .is_some_and(|n| reached.contains(&n))
                })
            })
            .collect::<Vec<_>>()
    };
    let idle = motors(off).into_iter().map(|s| s.id).collect();
    let shut: std::collections::BTreeSet<novo_core::PageId> = project
        .symbols()
        .filter(|s| {
            novo_symbols::Pack::path_of(&s.symbol.0) == "coils/brake"
                && !settled.energized.contains(&s.id)
        })
        .map(|s| s.page)
        .collect();
    // Only a drive with no run input drawn is taken to have its run command.
    let undrawn = on
        .iter()
        .filter(|g| g.command.is_empty())
        .cloned()
        .collect();
    let drawn = on.into_iter().filter(|g| !g.command.is_empty()).collect();
    let (mut waiting, assumed): (Vec<_>, Vec<_>) = motors(undrawn)
        .into_iter()
        .partition(|s| shut.contains(&s.page));
    waiting.extend(motors(drawn).into_iter().filter(|s| shut.contains(&s.page)));
    let ids = |list: Vec<&novo_core::SymbolInstance>| list.into_iter().map(|s| s.id).collect();
    [ids(waiting), ids(assumed), idle]
}

/// Where a short or an output reaches the conductor of a lost supply: the net of its name in
/// front of the switches, or where the name stands only behind one, the first that carries it.
pub(crate) fn anchor(
    netlist: &Netlist,
    outlets: &outlet::Outlets,
    potential: PotentialId,
) -> Option<usize> {
    let named = || {
        netlist
            .nets()
            .iter()
            .enumerate()
            .filter(|(_, net)| net.defined.contains(&potential))
            .map(|(i, _)| i)
    };
    named()
        .find(|&i| outlets.open_to(i, potential))
        .or_else(|| named().next())
}

/// The pairs of nets that stay one conductor when their supply is lost. The live view and the
/// calculated voltage both join them.
pub(crate) fn lost_conductors(
    netlist: &Netlist,
    outlets: &outlet::Outlets,
    lost: &std::collections::BTreeSet<PotentialId>,
) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for &potential in lost {
        let open: Vec<usize> = netlist
            .nets()
            .iter()
            .enumerate()
            .filter(|(i, net)| net.defined.contains(&potential) && outlets.open_to(*i, potential))
            .map(|(i, _)| i)
            .collect();
        pairs.extend(open.windows(2).map(|w| (w[0], w[1])));
        pairs.extend(outlets.named(potential));
    }
    pairs
}

/// The nets that are wires of a lost supply: those carrying its name and what stays joined to
/// them, up to a net where another supply stands.
fn lost_wires(
    netlist: &Netlist,
    outlets: &outlet::Outlets,
    lost: &std::collections::BTreeSet<PotentialId>,
    edges: &[Vec<usize>],
    live: &[Vec<PotentialId>],
    signal: &dyn Fn(PotentialId) -> bool,
) -> Vec<bool> {
    let mut wires: Vec<bool> = netlist
        .nets()
        .iter()
        .map(|net| net.defined.iter().any(|p| lost.contains(p)))
        .collect();
    let real = |net: usize| live[net].iter().any(|&p| !lost.contains(&p) && !signal(p));
    for (i, wire) in wires.iter_mut().enumerate() {
        *wire &= !real(i);
    }
    let mut queue: VecDeque<usize> = (0..wires.len()).filter(|&i| wires[i]).collect();
    while let Some(net) = queue.pop_front() {
        let named = lost.iter().flat_map(|&p| outlets.joined(net, p));
        for &next in edges[net].iter().chain(named) {
            if !wires[next] && !real(next) {
                wires[next] = true;
                queue.push_back(next);
            }
        }
    }
    wires
}

#[allow(clippy::too_many_arguments)]
fn solve_pass(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    drives: &[(Endpoint, PotentialId)],
    defects: &Defects,
    gates: &[Gate],
    active: &std::collections::BTreeSet<novo_core::SymbolId>,
    outlets: &outlet::Outlets,
    fed: &[bool],
) -> Solution {
    let count = netlist.nets().len();
    // net -> (neighbour net) for every closed pole, both directions.
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); count];
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if !state.is_closed(symbol.id, g) {
                continue;
            }
            let nets: Vec<usize> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                .map(|n| n.0 as usize)
                .collect();
            for &a in &nets {
                for &b in &nets {
                    if a != b {
                        edges[a].push(b);
                    }
                }
            }
        }
    }
    for &(a, b) in &defects.links {
        if let (Some(a), Some(b)) = (netlist.net_of(a), netlist.net_of(b)) {
            let (a, b) = (a.0 as usize, b.0 as usize);
            if a != b {
                edges[a].push(b);
                edges[b].push(a);
            }
        }
    }
    // What each net defines right now: a potential that only a digital PLC
    // output declares (its pin feed) exists while the output is on, not
    // while it is off.
    let live: Vec<Vec<PotentialId>> = netlist
        .nets()
        .iter()
        .map(|net| {
            net.defined
                .iter()
                .copied()
                .filter(|&p| outlets.defines(net.id.0 as usize, p, fed))
                .filter(|&p| {
                    net.sources.iter().any(|s| {
                        s.potential == p
                            && match s.by {
                                novo_core::AnyId::Symbol(id) => {
                                    (active.contains(&id) || !gates.iter().any(|g| g.symbol == id))
                                        && !project.symbol(id).is_some_and(plc::is_plc_output)
                                        || drives
                                            .iter()
                                            .any(|(pin, _)| *pin == Endpoint::pin(id, 0))
                                }
                                _ => true,
                            }
                    })
                })
                .collect()
        })
        .collect();
    // A net whose potentials are all lost holds none of them: a walk may enter it, so what is
    // joined to it (a short, a closed contact) feeds it.
    let defines: Vec<bool> = netlist
        .nets()
        .iter()
        .zip(&live)
        .map(|(net, d)| {
            d.iter().any(|p| !defects.lost.contains(p))
                || net
                    .defined
                    .iter()
                    .any(|&p| outlets.takes(net.id.0 as usize, p) && !defects.lost.contains(&p))
        })
        .collect();
    // A lost supply's conductors are still wires: what one is joined to by its name, or shorted
    // to, feeds it. A part behind a switch is reached through its own closed pole only.
    for (a, b) in lost_conductors(netlist, outlets, &defects.lost) {
        edges[a].push(b);
        edges[b].push(a);
    }
    // A lost supply is no source, and that is all: what a short or an output joins to it stays
    // joined, and carries whatever else reaches the conductor.
    for &(pin, potential) in defects.leaks.iter().chain(drives) {
        if !defects.lost.contains(&potential) {
            continue;
        }
        let pin_net = netlist.net_of(pin).map(|n| n.0 as usize);
        if let (Some(a), Some(b)) = (pin_net, anchor(netlist, outlets, potential))
            && a != b
        {
            edges[a].push(b);
            edges[b].push(a);
        }
    }
    let mut found: Vec<Vec<PotentialId>> = vec![Vec::new(); count];
    for (i, defined) in live.iter().enumerate() {
        found[i].extend(
            defined
                .iter()
                .copied()
                .filter(|p| !defects.lost.contains(p)),
        );
    }
    // One walk per distinct (potential, source net); never enters a net
    // that defines its own potential.
    let mut sources: Vec<(PotentialId, usize)> = Vec::new();
    for (i, defined) in live.iter().enumerate() {
        sources.extend(
            defined
                .iter()
                .filter(|p| !defects.lost.contains(p))
                .map(|&p| (p, i)),
        );
    }
    // A lost potential is no source.
    for &(pin, potential) in &defects.leaks {
        if let Some(net) = netlist.net_of(pin).map(|n| n.0 as usize)
            && !defects.lost.contains(&potential)
        {
            found[net].push(potential);
            sources.push((potential, net));
        }
    }
    for &(pin, potential) in drives {
        if let Some(net) = netlist.net_of(pin).map(|n| n.0 as usize)
            && !defines[net]
            && !defects.lost.contains(&potential)
        {
            found[net].push(potential);
            sources.push((potential, net));
        }
    }
    // A signal name is no supply: it never feeds the conductors of a lost one.
    let signal = |p: PotentialId| {
        project
            .potential(p)
            .is_some_and(|p| p.kind == novo_core::PotentialKind::Signal)
    };
    let orphaned = lost_wires(netlist, outlets, &defects.lost, &edges, &live, &signal);
    // Whether a signal name stays off `net`: any lost wire but the signal's own, and its own
    // too when the lost supply's name stands on it.
    let barred = |net: usize, p: PotentialId| {
        signal(p)
            && orphaned[net]
            && (!live[net].contains(&p)
                || netlist.nets()[net]
                    .defined
                    .iter()
                    .any(|d| defects.lost.contains(d)))
    };
    for (i, names) in found.iter_mut().enumerate() {
        names.retain(|&p| !barred(i, p));
    }
    // A net of a lost supply that only signal names stand on. A real supply goes on through
    // it, to the lost wires behind it; the net keeps its signal name unless the lost
    // supply's name stands on it too.
    let named_only = |i: usize| {
        orphaned[i]
            && netlist.nets()[i]
                .defined
                .iter()
                .all(|&p| signal(p) || defects.lost.contains(&p))
    };
    let lost_name = |i: usize| {
        let defined = &netlist.nets()[i].defined;
        defined.iter().any(|p| defects.lost.contains(p))
    };
    // An output on from a supply that is not lost is a source on such a net too. The net
    // shows it where the lost supply's name stands on it.
    for &(pin, potential) in drives {
        if let Some(net) = netlist.net_of(pin).map(|n| n.0 as usize)
            && defines[net]
            && named_only(net)
            && !signal(potential)
            && !defects.lost.contains(&potential)
        {
            if lost_name(net) {
                found[net].push(potential);
            }
            sources.push((potential, net));
        }
    }
    for (potential, start) in sources {
        if barred(start, potential) {
            continue;
        }
        let real = !signal(potential);
        let mut seen = vec![false; count];
        seen[start] = true;
        // Whether the walk has gone through such a net: then it enters lost wires only. A
        // signal's own walk goes on as usual, and from the lost wire to the name's other places.
        let mut queue = VecDeque::from([(start, real && named_only(start))]);
        while let Some((net, through)) = queue.pop_front() {
            // On such a net the signal names carry the walk on to their other places.
            let carried = netlist.nets()[net]
                .defined
                .iter()
                .filter(|_| real && named_only(net))
                .flat_map(|&p| outlets.joined(net, p));
            let by_name = outlets.joined(net, potential).iter().chain(carried);
            for (&next, by_name) in by_name
                .map(|n| (n, true))
                .chain(edges[net].iter().map(|n| (n, false)))
            {
                if seen[next] || barred(next, potential) {
                    continue;
                }
                if real && defines[next] && named_only(next) {
                    seen[next] = true;
                    // Its signal names are barred where the lost name stands: the supply
                    // is what such a wire carries.
                    if lost_name(next) {
                        found[next].push(potential);
                    }
                    queue.push_back((next, true));
                } else if (!through || orphaned[next] || (by_name && lost_name(net)))
                    && (by_name || !defines[next])
                {
                    seen[next] = true;
                    found[next].push(potential);
                    queue.push_back((next, through && orphaned[next]));
                }
            }
        }
    }
    let nets = found
        .into_iter()
        .map(|mut p| {
            p.sort();
            p.dedup();
            match p.len() {
                0 => Live::Dead,
                1 => Live::Carries(p[0]),
                _ => Live::Shorted(p),
            }
        })
        .collect();
    Solution { nets }
}
