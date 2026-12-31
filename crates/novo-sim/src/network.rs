//! The drawing as an analog circuit: what voltage every net carries and what
//! current every load draws, solved by [`analog`](crate::analog) for the
//! poles closed right now.
//!
//! Sources come from the project's potentials (voltage, frequency, phase from
//! the L1/L2/L3 names), closed poles are switches, and the loads are built
//! from the device data: a motor from its nameplate, a lamp or valve from its
//! power. Everything the drawing does not say is either assumed with a
//! stated typical value or left out, and every such decision is listed in
//! [`Analysis::notes`] so the view can show it. Nothing here is stored.
//!
//! Limits, stated in the notes too: conductors are ideal (their length is
//! not known to the schematic), loads are linear (a motor at its rated
//! point), and only one AC frequency is solved.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use novo_core::{
    Endpoint, NetId, Netlist, PotentialId, PotentialKind, Project, SymbolId, SymbolInstance, Value,
};

use crate::analog::motor::{Connection, Motor, Nameplate};
use crate::analog::{self, Circuit, Complex, GROUND, Node, Wave};
use crate::transformer::{self, Rating, Stated, VectorGroup};
use crate::{PoleState, is_coil, is_lamp, is_load, is_motor};

/// What a net carries: the DC voltage and the AC RMS phasor, both relative
/// to the earth reference (the PE/N potentials, else the supply midpoint).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub dc: f64,
    pub ac: Complex,
}

impl Reading {
    /// Volts RMS (AC) or volts (DC), whichever the net carries.
    pub fn magnitude(&self) -> f64 {
        self.ac.abs().max(self.dc.abs())
    }
}

/// What a load draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadFlow {
    pub symbol: SymbolId,
    /// Line current, A (RMS for AC).
    pub current: f64,
    /// Active power, W.
    pub power_w: f64,
    /// Reactive power, var (0 for DC).
    pub reactive_var: f64,
}

/// What a supply potential delivers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupplyFlow {
    pub potential: PotentialId,
    pub current: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// A value the drawing lacks was filled in with a typical one.
    Assumed,
    /// A device could not be simulated for lack of data.
    Missing,
    /// The drawing contradicts itself.
    Conflict,
    /// A modelling limit the user should know about.
    Limit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub kind: NoteKind,
    pub symbol: Option<SymbolId>,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Analysis {
    /// Indexed by `NetId.0`.
    pub nets: Vec<Reading>,
    pub loads: Vec<LoadFlow>,
    pub supplies: Vec<SupplyFlow>,
    pub notes: Vec<Note>,
    pub hz: f64,
    /// What each transformer with a known rating gives under the present load.
    pub transformers: Vec<TransformerFlow>,
}

/// The coils behind a pull-in figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PullIn {
    /// Coils pulling in together in the worst case.
    pub together: usize,
    /// Coils no command of the drawing could be traced to; each is counted alone.
    pub untraced: usize,
    /// A coil's power or pull-in draw is not stated and was estimated.
    pub coil_estimated: bool,
}

/// A transformer's secondary under load (see [`crate::transformer`]).
#[derive(Debug, Clone, PartialEq)]
pub struct TransformerFlow {
    pub symbol: SymbolId,
    pub rating: Rating,
    /// What the secondary gives with nothing connected, V (follows the tap
    /// ratio of the primary).
    pub no_load_v: f64,
    /// What it gives now, V.
    pub loaded_v: f64,
    /// Secondary current now, A.
    pub current: f64,
    /// Apparent power now, percent of rated.
    pub load_pct: f64,
    /// Secondary voltage, percent of no-load, while the coils on the drawing
    /// pull in: the worst group of coils that one command switches together,
    /// while the others are sealed. `None` without a coil fed in the drawing.
    pub inrush_pct: Option<f64>,
    /// What [`TransformerFlow::inrush_pct`] assumed.
    pub pull_in: Option<PullIn>,
    /// Short-circuit current of the supply at the primary, kA, when stated
    /// (`short_circuit_ka` on its potential or system, else the project's
    /// `supply.short_circuit_ka`).
    pub upstream_ik_ka: Option<f64>,
    /// Voltage on the primary, V (line-to-line for three phase), when a line
    /// potential is wired to it.
    pub primary_v: Option<f64>,
    /// Prospective short-circuit current at the secondary terminals, kA:
    /// the transformer's impedance plus the supply's.
    pub secondary_ik_ka: f64,
    /// Vector group (`vector_group`), three-phase only.
    pub group: Option<VectorGroup>,
    /// Single-phase-to-earth current at the secondary, kA, from the group's
    /// zero-sequence behaviour; `None` without a secondary star point.
    pub ik1_ka: Option<f64>,
    /// Energising inrush (keys `inrush_ratio`, `inrush_tau_s`, else typical
    /// for the rated power).
    pub magnetising: transformer::MagnetisingInrush,
}

impl TransformerFlow {
    /// Loaded voltage in percent of the no-load voltage.
    pub fn loaded_pct(&self) -> f64 {
        if self.no_load_v > 0.0 {
            self.loaded_v / self.no_load_v * 100.0
        } else {
            100.0
        }
    }
}

impl Analysis {
    pub fn net(&self, net: NetId) -> Reading {
        self.nets.get(net.0 as usize).copied().unwrap_or_default()
    }

    pub fn load(&self, symbol: SymbolId) -> Option<&LoadFlow> {
        self.loads.iter().find(|l| l.symbol == symbol)
    }
}

/// A numeric property of a device, or of the first of its parts that has it.
pub(crate) fn number(project: &Project, symbol: &SymbolInstance, keys: &[&str]) -> Option<f64> {
    let device = project.device(symbol.device()?)?;
    let read = |p: &novo_core::Properties| {
        keys.iter().find_map(|k| match p.get(*k)? {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
            Value::Bool(_) => None,
        })
    };
    let typed_watts = keys.contains(&"power_kw").then(|| {
        match device.properties.get("power_w")? {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
            Value::Bool(_) => None,
        }
        .filter(|w: &f64| *w > 0.0)
        .map(|w| w / 1000.0)
    });
    if let Some(kw) = typed_watts.flatten() {
        return Some(kw);
    }
    read(&device.properties).or_else(|| {
        device
            .parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| read(&p.properties))
    })
}

fn text(project: &Project, symbol: &SymbolInstance, key: &str) -> Option<String> {
    let device = project.device(symbol.device()?)?;
    match device.properties.get(key)? {
        Value::Text(t) => Some(t.trim().to_lowercase()),
        _ => None,
    }
}

/// The voltage the usual names stand for, where the drawing states none: a meter that read
/// 0 V on a live conductor would teach the wrong thing.
fn usual_volts(p: &novo_core::Potential) -> Option<f64> {
    match (p.kind, p.name.as_str()) {
        (PotentialKind::Line, "L1" | "L2" | "L3") => Some(400.0),
        (PotentialKind::Line, "L") => Some(230.0),
        (PotentialKind::DcPositive, name) if name.starts_with("+24V") => Some(24.0),
        _ => None,
    }
}

/// Trailing digit of a potential's name (`L2` is 2).
fn phase_digit(name: &str) -> Option<u32> {
    // A source output is named `<tag>:<pin>` (`-T1:115`): the digits are the
    // device's number and a tap's name, never a phase.
    if name.contains(':') {
        return None;
    }
    name.chars().rev().find_map(|c| c.to_digit(10))
}

/// Typical efficiency and power factor of an IE3 four-pole motor at `kw`
/// (planning values for a motor whose nameplate is not in the drawing).
fn typical_motor(kw: f64) -> (f64, f64) {
    const TABLE: [(f64, f64, f64); 8] = [
        (0.75, 0.80, 0.75),
        (2.2, 0.865, 0.80),
        (4.0, 0.885, 0.82),
        (7.5, 0.90, 0.83),
        (11.0, 0.91, 0.84),
        (22.0, 0.93, 0.86),
        (45.0, 0.945, 0.87),
        (90.0, 0.955, 0.88),
    ];
    let k = kw.clamp(TABLE[0].0, TABLE[7].0);
    let i = TABLE.iter().position(|r| r.0 >= k).unwrap_or(7).max(1);
    let (a, b) = (TABLE[i - 1], TABLE[i]);
    let f = ((k / a.0).ln() / (b.0 / a.0).ln()).clamp(0.0, 1.0);
    (a.1 + f * (b.1 - a.1), a.2 + f * (b.2 - a.2))
}

/// Typical full-load slip of a four-pole motor at `kw`.
fn typical_slip(kw: f64) -> f64 {
    (0.06 - 0.0078 * (kw.max(0.75)).ln()).clamp(0.012, 0.06)
}

/// One branch of a load: its supply node, its return node and the first
/// element of the branch, whose current is the branch current.
type Branch = (Node, Node, usize);

/// No coil pulls in: the steady state.
static NONE_PULLING: BTreeSet<SymbolId> = BTreeSet::new();

struct Builder<'a> {
    project: &'a Project,
    netlist: &'a Netlist,
    circuit: Circuit,
    hz: f64,
    notes: Vec<Note>,
    three_phase: bool,
    /// The coils pulling in at the moment being solved (see [`analyse`]).
    pulling: &'a BTreeSet<SymbolId>,
}

impl Builder<'_> {
    fn node(&self, net: NetId) -> Node {
        net.0 as usize + 1
    }

    fn note(&mut self, kind: NoteKind, symbol: Option<SymbolId>, text: impl Into<String>) {
        self.notes.push(Note {
            kind,
            symbol,
            text: text.into(),
        });
    }

    fn pin_node(&self, symbol: &SymbolInstance, pin: usize) -> Option<Node> {
        self.netlist
            .net_of(Endpoint::pin(symbol.id, pin as u16))
            .map(|n| self.node(n))
    }

    /// An impedance `z` at the circuit's frequency between two nodes.
    fn impedance(&mut self, a: Node, b: Node, z: Complex) {
        let w = 2.0 * PI * self.hz;
        if z.im.abs() < 1e-12 {
            self.circuit.resistor(a, b, z.re.max(1e-6));
        } else {
            let mid = self.circuit.node();
            self.circuit.resistor(a, mid, z.re.max(1e-6));
            if z.im > 0.0 {
                self.circuit.inductor(mid, b, z.im / w);
            } else {
                self.circuit.capacitor(mid, b, -1.0 / (z.im * w));
            }
        }
    }

    /// The nominal voltage between two nets from the potentials they carry:
    /// line-to-line for two lines, line-to-neutral for a line and a neutral
    /// or earth, the supply voltage for DC.
    fn nominal(&self, a: NetId, b: NetId) -> Option<f64> {
        let pot = |n: NetId| -> Option<(PotentialKind, Option<f64>)> {
            let net = self.netlist.net(n);
            net.potentials
                .iter()
                .chain(net.reachable.iter())
                .find_map(|&p| self.project.potential(p).map(|p| (p.kind, p.voltage)))
        };
        let ((ka, va), (kb, vb)) = (pot(a)?, pot(b)?);
        use PotentialKind::*;
        match (ka, kb) {
            (Line, Line) => va.or(vb),
            (Line, _) => va.map(|v| if self.three_phase { v / 3f64.sqrt() } else { v }),
            (_, Line) => vb.map(|v| if self.three_phase { v / 3f64.sqrt() } else { v }),
            _ => va.or(vb),
        }
    }
}

/// The tap list of a transformer device (`taps.primary`, written by the
/// tap editor): pin name and the voltage that tap is rated for.
fn primary_taps(project: &Project, device: novo_core::DeviceId) -> Vec<(String, Option<f64>)> {
    let Some(Value::Text(t)) = project
        .device(device)
        .and_then(|d| d.properties.get("taps.primary"))
    else {
        return Vec::new();
    };
    t.split(',')
        .filter_map(|item| {
            let item = item.trim();
            let (n, v) = item.split_once('=').unwrap_or((item, ""));
            (!n.is_empty()).then(|| (n.trim().to_owned(), v.trim().parse::<f64>().ok()))
        })
        .collect()
}

/// The factor the secondary outputs of a single-phase transformer are scaled
/// by: the voltage its primary gets (between `1.1` and the tap the supply is
/// wired to, from the potentials on those nets) over the voltage that tap is
/// rated for. The stated secondary voltage is what the transformer gives at
/// its rated primary voltage, so the secondary follows the winding ratio: an
/// ideal winding, no regulation, no load drop, no magnetising current. `None`
/// (the stated voltage is used as it is) when the primary is not wired to one
/// tap with a stated voltage and a known supply voltage.
fn tap_ratio(b: &mut Builder<'_>, potential: &novo_core::Potential) -> Option<f64> {
    let Some(Value::Text(owner)) = potential.properties.get("source.pin") else {
        return None;
    };
    let (sid, _) = owner.split_once(':')?;
    let sid: u64 = sid.parse().ok()?;
    let symbol = b.project.symbols().find(|s| s.id.raw() == sid)?;
    if !symbol.symbol.0.contains("/transformers/transformer_1ph") {
        return None;
    }
    let device = symbol.device()?;
    let taps = primary_taps(b.project, device);
    if taps.is_empty() {
        return None;
    }
    let net = |name: &str| {
        let pin = symbol.pins.iter().position(|p| p.name == name)?;
        b.netlist.net_of(Endpoint::pin(symbol.id, pin as u16))
    };
    let common = net("1.1")?;
    let used: Vec<(&(String, Option<f64>), f64)> = taps
        .iter()
        .filter_map(|t| {
            let n = net(&t.0)?;
            let applied = b.nominal(common, n)?;
            (applied > 0.0).then_some((t, applied))
        })
        .collect();
    let [(tap, applied)] = used.as_slice() else {
        if used.len() > 1 {
            b.note(
                NoteKind::Limit,
                Some(symbol.id),
                "more than one primary tap is supplied: the secondary voltage is the stated one",
            );
        }
        return None;
    };
    let rated = tap.1.filter(|v| *v > 0.0)?;
    let ratio = applied / rated;
    if (ratio - 1.0).abs() > 1e-9 {
        let tag = b.project.device(device).map(|d| d.tag.to_string());
        b.note(
            NoteKind::Assumed,
            Some(symbol.id),
            format!(
                "{} secondary follows its primary: {applied:.0} V on tap {} ({rated:.0} V), ideal winding ratio {ratio:.3}",
                tag.unwrap_or_default(),
                tap.0
            ),
        );
    }
    Some(ratio)
}

/// The rating of a transformer from its device data (or part).
fn rating_of(b: &Builder<'_>, symbol: &SymbolInstance, u2_default: f64) -> Option<Rating> {
    let s_va = number(b.project, symbol, &["rated_power_va", "power_va"]).or_else(|| {
        number(b.project, symbol, &["rated_power_kva", "power_kva"]).map(|k| k * 1000.0)
    })?;
    let u2 = number(b.project, symbol, &["secondary_voltage_v"]).unwrap_or(u2_default);
    let phases = if symbol.symbol.0.contains("transformer_3ph") {
        3
    } else {
        1
    };
    Rating::new(
        s_va,
        u2,
        phases,
        Stated {
            uk: number(b.project, symbol, &["uk_percent", "uk"]),
            ukr: number(b.project, symbol, &["ukr_percent", "ukr"]),
            regulation: number(b.project, symbol, &["regulation_percent"]),
        },
    )
}

/// A transformer found behind a source potential, with what the simulator
/// takes from its drawing besides the rating.
#[derive(Debug, Clone, Copy)]
struct Xf {
    sid: SymbolId,
    rating: Rating,
    /// Series impedance of the supply behind it, referred to the secondary.
    upstream: Option<(f64, f64)>,
    upstream_ik_ka: Option<f64>,
    /// Voltage on the primary, V (line-to-line for three phase).
    primary_v: Option<f64>,
    group: Option<VectorGroup>,
    magnetising: transformer::MagnetisingInrush,
    /// Which phase output (0, 1, 2) the potential is, for a three-phase unit.
    ordinal: Option<usize>,
}

/// A short-circuit current stated on a potential or its system, kA.
fn stated_ik(project: &Project, id: PotentialId) -> Option<f64> {
    let system = project
        .potential_systems()
        .find(|s| s.members.contains(&id));
    [
        project.potential(id).map(|p| &p.properties),
        system.map(|s| &s.properties),
    ]
    .into_iter()
    .flatten()
    .find_map(|props| match props.get("short_circuit_ka")? {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        _ => None,
    })
    .filter(|k| *k > 0.0)
}

/// The supply behind a transformer's primary: its short-circuit current (on
/// the line potential at a primary pin, else the project's) and the voltage
/// it carries.
fn primary_supply(b: &Builder<'_>, symbol: &SymbolInstance) -> Option<(Option<f64>, f64)> {
    let project_ik = match b.project.info().properties.get("supply.short_circuit_ka") {
        Some(Value::Float(f)) => Some(*f),
        Some(Value::Int(i)) => Some(*i as f64),
        _ => None,
    }
    .filter(|k| *k > 0.0);
    for (i, pin) in symbol.pins.iter().enumerate() {
        if !pin.name.starts_with('1') {
            continue;
        }
        let Some(net) = b.netlist.net_of(Endpoint::pin(symbol.id, i as u16)) else {
            continue;
        };
        let n = b.netlist.net(net);
        for &pid in n.potentials.iter().chain(n.reachable.iter()) {
            let Some(p) = b.project.potential(pid) else {
                continue;
            };
            if p.kind != PotentialKind::Line {
                continue;
            }
            if let Some(v) = p.voltage {
                return Some((stated_ik(b.project, pid).or(project_ik), v));
            }
        }
    }
    None
}

/// The rating of the transformer that owns `potential` as an output, with a
/// note (once per transformer) about what is estimated or missing.
fn transformer_rating(
    b: &mut Builder<'_>,
    potential: &novo_core::Potential,
    noted: &mut Vec<SymbolId>,
) -> Option<Xf> {
    let Some(Value::Text(owner)) = potential.properties.get("source.pin") else {
        return None;
    };
    let sid: u64 = owner.split_once(':')?.0.parse().ok()?;
    let symbol = b.project.symbols().find(|s| s.id.raw() == sid)?;
    if !symbol.symbol.0.contains("/transformers/transformer_") || symbol.device().is_none() {
        return None;
    }
    let tag = b
        .project
        .device(symbol.device()?)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let first = !noted.contains(&symbol.id);
    let Some(rating) = rating_of(b, symbol, potential.voltage.unwrap_or(0.0)) else {
        if first {
            noted.push(symbol.id);
            b.note(
                NoteKind::Limit,
                Some(symbol.id),
                format!("{tag} has no rated power (power_va): its load regulation is not shown"),
            );
        }
        return None;
    };
    if first {
        noted.push(symbol.id);
        if rating.basis.is_estimate() {
            b.note(
                NoteKind::Assumed,
                Some(symbol.id),
                format!(
                    "{tag} regulation: uk {:.1} %, ukr {:.1} % ({})",
                    rating.uk,
                    rating.ukr,
                    match rating.basis {
                        transformer::Basis::Estimated => "typical for its size",
                        transformer::Basis::PartlyStated => "ukr typical for its size",
                        _ => "from the stated regulation",
                    }
                ),
            );
        }
    }
    let supply = primary_supply(b, symbol);
    let upstream_ik = supply.and_then(|(ik, u1)| Some((ik?, u1)));
    let upstream = upstream_ik
        .and_then(|(ik, u1)| transformer::upstream_on_secondary(ik, u1, rating.u2, rating.phases));
    if first && let Some((ik, u1)) = upstream_ik {
        b.note(
            NoteKind::Assumed,
            Some(symbol.id),
            format!(
                "{tag}: supply behind the primary {ik:.1} kA at {u1:.0} V, added to the transformer's impedance (X/R {})",
                transformer::SUPPLY_X_OVER_R
            ),
        );
    }
    let group = raw_text(b.project, symbol, "vector_group").and_then(|t| VectorGroup::parse(&t));
    if first && rating.phases == 3 && group.is_none() {
        b.note(
            NoteKind::Missing,
            Some(symbol.id),
            format!("{tag} has no vector group (vector_group, e.g. Dyn11): phase shift and zero sequence not modelled"),
        );
    }
    let owner_pin: usize = owner.split_once(':')?.1.parse().ok()?;
    let ordinal = symbol
        .pins
        .get(owner_pin)
        .and_then(|p| p.name.chars().last())
        .and_then(|c| "UVW".find(c.to_ascii_uppercase()));
    Some(Xf {
        sid: symbol.id,
        rating,
        upstream,
        upstream_ik_ka: upstream_ik.map(|(ik, _)| ik),
        primary_v: supply.map(|(_, u1)| u1),
        group,
        magnetising: transformer::MagnetisingInrush::new(
            rating.s_va,
            number(b.project, symbol, &["inrush_ratio"]),
            number(b.project, symbol, &["inrush_tau_s"]),
        ),
        ordinal,
    })
}

/// A text property of the device as typed (case kept).
fn raw_text(project: &Project, symbol: &SymbolInstance, key: &str) -> Option<String> {
    let device = project.device(symbol.device()?)?;
    let read = |p: &novo_core::Properties| match p.get(key)? {
        Value::Text(t) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        _ => None,
    };
    read(&device.properties).or_else(|| {
        device
            .parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| read(&p.properties))
    })
}

/// Solves the drawing under the poles in `state`. A transformer whose rated
/// power is known is an ideal winding behind its short-circuit impedance, so
/// the voltages after it are the loaded ones; while AC coils are closed the
/// moment they pull in is solved too and reported per transformer.
pub fn analyse(project: &Project, netlist: &Netlist, state: &PoleState) -> Analysis {
    analyse_with(project, netlist, state, &Extra::default())
}

/// What faults and outputs put into the circuit beyond the drawing, for [`analyse_with`].
#[derive(Debug, Clone, Default)]
pub struct Extra {
    /// Supplies that are gone: no source is built for them (a phase lost).
    pub lost: std::collections::BTreeSet<PotentialId>,
    /// Pins that touch a potential through [`FAULT_OHMS`] (an insulation fault, an earth fault).
    pub leaks: Vec<(Endpoint, PotentialId)>,
    /// Pairs of pins joined by a closed contact the symbol does not draw.
    pub links: Vec<(Endpoint, Endpoint)>,
    /// Potentials put on pins from outside the drawing (an output switched on).
    pub drives: Vec<(Endpoint, PotentialId)>,
}

/// The resistance an insulation or earth fault is assumed to have, ohms. A short that is
/// perfectly stiff would leave the solver no answer; one ohm is a hard fault and still solves.
pub const FAULT_OHMS: f64 = 1.0;

impl Extra {
    /// The faults of a live view (see [`crate::Faults`]) as circuit changes.
    pub fn from_faults(faults: &crate::Faults) -> Extra {
        Extra {
            lost: faults.defects.lost.clone(),
            leaks: faults.defects.leaks.clone(),
            links: faults.defects.links.clone(),
            drives: faults.drives.clone(),
        }
    }

    /// The same with the outputs a live solution has on (`output_drives`).
    pub fn with_drives(
        mut self,
        drives: impl IntoIterator<Item = (Endpoint, PotentialId)>,
    ) -> Self {
        self.drives.extend(drives);
        self
    }
}

/// [`analyse`] with injected faults and driven outputs in the circuit.
pub fn analyse_with(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    extra: &Extra,
) -> Analysis {
    let mut out = solve(project, netlist, state, &BTreeSet::new(), extra);
    let fed: BTreeMap<SymbolId, Vec<usize>> = out
        .loads
        .iter()
        .filter(|l| l.current > 1e-6)
        .filter_map(|l| project.symbol(l.symbol))
        .filter(|s| is_coil(s) && !is_motor(s) && !is_transformer(s))
        .map(|symbol| {
            let mut nets: Vec<usize> = (0..symbol.pins.len())
                .filter_map(|p| u16::try_from(p).ok())
                .filter_map(|p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                .map(|n| n.0 as usize)
                .collect();
            nets.sort_unstable();
            (symbol.id, nets)
        })
        .collect();
    if out.transformers.is_empty() || fed.is_empty() {
        return out;
    }
    // The other coils hold while one group pulls in: the coils one command switches together.
    // Coils on the same wires always belong together.
    let with_parallel = |group: &BTreeSet<SymbolId>| -> BTreeSet<SymbolId> {
        let nets: BTreeSet<&Vec<usize>> = group.iter().filter_map(|id| fed.get(id)).collect();
        fed.iter()
            .filter(|(_, n)| nets.contains(n))
            .map(|(id, _)| *id)
            .collect()
    };
    let commanded: BTreeSet<BTreeSet<SymbolId>> = crate::pull_in::pull_in_groups(project, netlist)
        .together
        .iter()
        .map(with_parallel)
        .filter(|g| !g.is_empty())
        .collect();
    let traced: BTreeSet<SymbolId> = commanded.iter().flatten().copied().collect();
    let untraced = fed.keys().filter(|id| !traced.contains(id)).count();
    let alone = fed
        .keys()
        .filter(|id| !traced.contains(id))
        .map(|id| with_parallel(&BTreeSet::from([*id])));
    let groups: BTreeSet<BTreeSet<SymbolId>> = commanded.iter().cloned().chain(alone).collect();
    let coil_estimated = fed.keys().filter_map(|id| project.symbol(*id)).any(|s| {
        number(project, s, &["coil_inrush_va", "inrush_va"]).is_none()
            || number(project, s, &["power_w", "coil_power_w"]).is_none()
    });
    for pulling in &groups {
        let pulled = solve(project, netlist, state, pulling, extra);
        for t in &mut out.transformers {
            let Some(p) = pulled.transformers.iter().find(|p| p.symbol == t.symbol) else {
                continue;
            };
            let pct = if t.no_load_v > 0.0 {
                p.loaded_v / t.no_load_v * 100.0
            } else {
                100.0
            };
            if t.inrush_pct.is_none_or(|worst| pct < worst) {
                t.inrush_pct = Some(pct);
                t.pull_in = Some(PullIn {
                    together: pulling.len(),
                    untraced,
                    coil_estimated,
                });
            }
        }
    }
    out
}

fn solve(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    pulling: &BTreeSet<SymbolId>,
    extra: &Extra,
) -> Analysis {
    let net_count = netlist.nets().len();
    let mut circuit = Circuit::new();
    for _ in 0..net_count {
        circuit.node();
    }
    if !extra.lost.is_empty() {
        // A supply that is gone leaves floating clusters of closed contacts that no source
        // holds: give every net the 10 megohm input of a meter to ground, so they solve to
        // what the windings around them pull them to.
        for n in 0..net_count {
            circuit.resistor(n + 1, GROUND, 1.0e7);
        }
    }
    let lines: Vec<_> = project
        .potentials()
        .filter(|p| p.kind == PotentialKind::Line)
        .collect();
    let owned_by_3ph = |p: &novo_core::Potential| {
        let Some(Value::Text(owner)) = p.properties.get("source.pin") else {
            return false;
        };
        owner
            .split_once(':')
            .and_then(|(sid, _)| sid.parse::<u64>().ok())
            .and_then(|sid| project.symbols().find(|s| s.id.raw() == sid))
            .is_some_and(|s| s.symbol.0.contains("transformer_3ph"))
    };
    let three_phase = lines
        .iter()
        .filter(|p| phase_digit(&p.name).is_some() || owned_by_3ph(p))
        .count()
        >= 2;
    let system_of = |id: PotentialId| {
        project
            .potential_systems()
            .find(|s| s.members.contains(&id))
    };
    let mut hz = 50.0;
    let mut hz_known = false;
    if let Some(f) = lines
        .iter()
        .find_map(|p| system_of(p.id).and_then(|s| s.frequency_hz))
    {
        hz = f;
        hz_known = true;
    }
    let mut b = Builder {
        project,
        netlist,
        circuit,
        hz,
        notes: Vec::new(),
        three_phase,
        pulling,
    };
    // A supply named again behind a switch or power supply is no source of its own.
    let wiring = crate::Wiring::of(project, netlist);
    let (_, fed) =
        crate::settle_supplies(project, netlist, state, &[], &Default::default(), &wiring);
    let outlets = &wiring.outlets;
    // Sources.
    let mut source_elements: Vec<(PotentialId, usize)> = Vec::new();
    let mut ac_present = false;
    let mut impedance_known = false;
    // Transformers with a known rating: (symbol, rating, net, no-load line
    // voltage, source element) of their highest output.
    let mut xformers: Vec<(Xf, NetId, f64, usize)> = Vec::new();
    let mut noted: Vec<SymbolId> = Vec::new();
    for net in netlist.nets() {
        let Some(&id) = net.defined.first() else {
            continue;
        };
        let n = net.id.0 as usize;
        if !outlets.defines(n, id, &fed) {
            for from in outlets.feeders(n, id, &fed) {
                let (a, c) = (b.node(netlist.nets()[from].id), b.node(net.id));
                b.circuit.resistor(a, c, 1.0e-3);
            }
            continue;
        }
        if net.defined.len() > 1 {
            b.note(
                NoteKind::Conflict,
                None,
                "two potentials are defined on one net: a short at the source",
            );
        }
        let Some(p) = project.potential(id) else {
            continue;
        };
        if extra.lost.contains(&id) {
            continue;
        }
        use PotentialKind::*;
        // A transformer's secondary follows the voltage its primary gets.
        let ratio = (p.kind == Line).then(|| tap_ratio(&mut b, p)).flatten();
        let stated = p.voltage.or_else(|| {
            let v = usual_volts(p)?;
            let text = format!("potential {} states no voltage: {v:.0} V assumed", p.name);
            if !b.notes.iter().any(|n| n.text == text) {
                b.note(NoteKind::Assumed, None, text);
            }
            Some(v)
        });
        let voltage = stated.map(|v| v * ratio.unwrap_or(1.0));
        // Source impedance from the short-circuit current, when the supply
        // states one.
        let ik = [Some(&p.properties), system_of(id).map(|s| &s.properties)]
            .into_iter()
            .flatten()
            .find_map(|props| match props.get("short_circuit_ka")? {
                Value::Float(f) => Some(*f),
                Value::Int(i) => Some(*i as f64),
                _ => None,
            });
        let node = b.node(net.id);
        let xf = if ik.is_none() && p.kind == Line {
            transformer_rating(&mut b, p, &mut noted)
        } else {
            None
        };
        let wave = match p.kind {
            Neutral | ProtectiveEarth | Pen | DcNegative => Some(Wave::Dc(0.0)),
            DcPositive | Signal => voltage.map(Wave::Dc),
            Line => voltage.map(|v| {
                ac_present = true;
                if three_phase && (phase_digit(&p.name).is_some() || owned_by_3ph(p)) {
                    // A three-phase transformer's outputs are U, V, W in
                    // order, shifted by the clock number of its vector group.
                    let (d, shift) = match xf {
                        Some(Xf {
                            ordinal: Some(o),
                            group,
                            rating,
                            ..
                        }) if rating.phases == 3 => {
                            (o as u32 + 1, group.map_or(0.0, |g| g.shift_deg()))
                        }
                        _ => (phase_digit(&p.name).unwrap_or(1), 0.0),
                    };
                    Wave::rms(
                        v / 3f64.sqrt(),
                        hz,
                        -120.0 * f64::from(d.saturating_sub(1)) + shift,
                    )
                } else {
                    Wave::rms(v, hz, 0.0)
                }
            }),
        };
        let Some(wave) = wave else {
            b.note(
                NoteKind::Missing,
                None,
                format!("potential {} has no voltage: not simulated", p.name),
            );
            continue;
        };
        match (ik, p.kind, voltage) {
            (Some(ka), Line, Some(v)) if ka > 0.0 => {
                impedance_known = true;
                let vph = if three_phase { v / 3f64.sqrt() } else { v };
                let z = vph / (ka * 1000.0);
                // X/R = 10, the usual figure for a low-voltage transformer.
                let r = z / (1.0 + 100.0f64).sqrt();
                let src = b.circuit.node();
                let e = b.circuit.voltage(src, GROUND, wave);
                b.impedance(src, node, Complex::new(r, 10.0 * r));
                source_elements.push((id, e));
            }
            (None, Line, Some(v)) if xf.is_some() => {
                let x = xf.expect("checked");
                let rating = x.rating;
                // The impedance is referred to the full secondary; a tap at
                // a lower voltage has fewer turns, so it scales with the
                // square of the voltage ratio.
                let stated = p.voltage.unwrap_or(v);
                let scale = if rating.phases == 1 {
                    (stated / rating.u2).powi(2)
                } else {
                    1.0
                };
                let (ur, ux) = x.upstream.unwrap_or((0.0, 0.0));
                let src = b.circuit.node();
                let e = b.circuit.voltage(src, GROUND, wave);
                b.impedance(
                    src,
                    node,
                    Complex::new((rating.r() + ur) * scale, (rating.x() + ux) * scale),
                );
                source_elements.push((id, e));
                let entry = (x, net.id, v, e);
                match xformers.iter_mut().find(|t| t.0.sid == x.sid) {
                    Some(t) if t.2 >= v => {}
                    Some(t) => *t = entry,
                    None => xformers.push(entry),
                }
            }
            _ => {
                let e = b.circuit.voltage(node, GROUND, wave);
                source_elements.push((id, e));
            }
        }
    }
    if ac_present && !impedance_known {
        b.note(
            NoteKind::Limit,
            None,
            "supply impedance unknown (no short_circuit_ka): voltage drop and fault current are not shown",
        );
    }
    if ac_present && !hz_known {
        b.note(NoteKind::Assumed, None, "supply frequency assumed 50 Hz");
    }
    // Closed poles.
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if !state.is_closed(symbol.id, g) {
                continue;
            }
            let nodes: Vec<Node> = group
                .iter()
                .filter_map(|&pin| b.pin_node(symbol, pin as usize))
                .collect();
            for w in nodes.windows(2) {
                if w[0] != w[1] {
                    b.circuit.switch(w[0], w[1], true);
                }
            }
        }
    }
    // Faults and outputs the drawing does not show.
    for &(a, c) in &extra.links {
        if let (Some(na), Some(nb)) = (netlist.net_of(a), netlist.net_of(c))
            && na != nb
        {
            b.circuit.switch(b.node(na), b.node(nb), true);
        }
    }
    let source_of = |p: PotentialId| {
        netlist
            .nets()
            .iter()
            .find(|n| n.defined.contains(&p))
            .map(|n| n.id)
    };
    for &(pin, p) in &extra.leaks {
        if let (Some(na), Some(ns)) = (netlist.net_of(pin), source_of(p))
            && na != ns
        {
            b.circuit.resistor(b.node(na), b.node(ns), FAULT_OHMS);
        }
    }
    for &(pin, p) in &extra.drives {
        if let (Some(na), Some(ns)) = (netlist.net_of(pin), source_of(p))
            && na != ns
        {
            b.circuit.switch(b.node(na), b.node(ns), true);
        }
    }
    // Loads: (symbol, elements whose currents make up its draw, node pairs
    // for its voltage).
    let mut loads: Vec<(SymbolId, Vec<Branch>)> = Vec::new();
    for symbol in project.symbols() {
        if is_motor(symbol) {
            if let Some(elements) = motor_load(&mut b, symbol) {
                loads.push((symbol.id, elements));
            }
        } else if (is_load(symbol) || is_coil(symbol))
            && !is_transformer(symbol)
            && let Some(elements) = resistive_load(&mut b, symbol)
        {
            loads.push((symbol.id, elements));
        }
    }
    b.note(
        NoteKind::Limit,
        None,
        "conductors are ideal (cable length is not in the schematic); loads are linear",
    );
    // Solve both analyses; they share the circuit because AC and DC
    // sources do not drive each other.
    let mut out = Analysis {
        hz,
        notes: Vec::new(),
        ..Analysis::default()
    };
    let mut dc = analog::solve_dc(&b.circuit);
    let mut ac = analog::solve_ac(&b.circuit, hz);
    if dc.is_err() || ac.is_err() {
        // Closed contacts that no source holds (a welded pole onto a dead motor) float: give
        // every net the 10 megohm input of a meter to ground and solve again.
        for n in 0..net_count {
            b.circuit.resistor(n + 1, GROUND, 1.0e7);
        }
        dc = analog::solve_dc(&b.circuit);
        ac = analog::solve_ac(&b.circuit, hz);
    }
    out.notes = std::mem::take(&mut b.notes);
    let (Ok(dc), Ok(ac)) = (dc, ac) else {
        out.notes.push(Note {
            kind: NoteKind::Conflict,
            symbol: None,
            text: "the circuit has no solution: sources contradict each other".into(),
        });
        out.nets = vec![Reading::default(); net_count];
        return out;
    };
    out.nets = (0..net_count)
        .map(|i| Reading {
            dc: dc.voltage(i + 1).re,
            ac: ac.voltage(i + 1),
        })
        .collect();
    let draws: BTreeMap<SymbolId, Vec<Branch>> = loads.into_iter().collect();
    for (symbol, branches) in draws {
        let (mut p, mut q, mut current) = (0.0, 0.0, 0.0f64);
        for &(a, c, e) in &branches {
            let s_ac = ac.between(a, c) * ac.current(e).conj();
            let p_dc = dc.between(a, c).re * dc.current(e).re;
            p += s_ac.re + p_dc;
            q += s_ac.im;
            current = current.max(ac.current(e).abs()).max(dc.current(e).re.abs());
        }
        out.loads.push(LoadFlow {
            symbol,
            current,
            power_w: p,
            reactive_var: q,
        });
    }
    for (x, net, no_load, e) in xformers {
        let rating = x.rating;
        let phase = if rating.phases == 3 { 3f64.sqrt() } else { 1.0 };
        let current = ac.current(e).abs();
        let loaded_v = ac.voltage(net.0 as usize + 1).abs() * phase;
        out.transformers.push(TransformerFlow {
            symbol: x.sid,
            rating,
            no_load_v: no_load,
            loaded_v,
            current,
            load_pct: current / rating.i2() * 100.0,
            inrush_pct: None,
            pull_in: None,
            upstream_ik_ka: x.upstream_ik_ka,
            primary_v: x.primary_v,
            secondary_ik_ka: rating.secondary_ik_ka(x.upstream),
            group: x.group,
            magnetising: x.magnetising,
            ik1_ka: x
                .group
                .and_then(|g| transformer::secondary_ik1_ka(&rating, &g, x.upstream)),
        });
    }
    for (potential, e) in source_elements {
        out.supplies.push(SupplyFlow {
            potential,
            current: ac.current(e).abs().max(dc.current(e).re.abs()),
        });
    }
    out
}

/// The winding pins of a motor symbol (everything but the PE clamp).
pub(crate) fn winding_pins(symbol: &SymbolInstance) -> Vec<usize> {
    symbol
        .pins
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.name.eq_ignore_ascii_case("pe"))
        .map(|(i, _)| i)
        .collect()
}

/// The motor's stated current, in the order the calculations read it (`novo_checks::motor_current`):
/// typed on the device (Full-load current, Rated current), then, for a typed power, the current of a
/// part that states that same power, and without one the part's current.
fn stated_amps(project: &Project, symbol: &SymbolInstance, kw: f64, volts: f64) -> Option<f64> {
    let device = project.device(symbol.device()?)?;
    let read = |p: &novo_core::Properties, k: &str| match p.get(k)? {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        Value::Bool(_) => None,
    };
    let typed = |k: &str| read(&device.properties, k).filter(|a| *a > 0.0);
    if let Some(a) = typed("flc_a").or_else(|| typed("rated_current_a")) {
        return Some(a);
    }
    let own_power = ["power_w", "power_kw", "rated_power_kw"]
        .iter()
        .any(|k| typed(k).is_some());
    device
        .parts
        .iter()
        .filter_map(|p| project.part(*p))
        .find_map(|part| {
            let stated = |k: &str| read(&part.properties, k);
            let amps = stated("rated_current_a").or_else(|| stated("flc_a"))?;
            let same = !own_power || {
                let power = stated("rated_power_kw")
                    .or_else(|| stated("power_kw"))
                    .or_else(|| stated("power_w").map(|w| w / 1000.0));
                let at = stated("rated_voltage_v").or_else(|| stated("voltage_v"));
                power.is_some_and(|p| (p - kw).abs() < 1e-6)
                    && at.is_none_or(|v| (v - volts).abs() <= volts * 0.01)
            };
            (same && amps > 0.0).then_some(amps)
        })
}

/// The equivalent circuit of a motor from its device data, with typical
/// values (listed in a note) for what the drawing does not say.
fn motor_model(b: &mut Builder<'_>, symbol: &SymbolInstance) -> Option<Motor> {
    let windings = winding_pins(symbol);
    let Some(kw) = number(b.project, symbol, &["power_kw", "rated_power_kw"]) else {
        b.note(
            NoteKind::Missing,
            Some(symbol.id),
            "motor has no power (power_kw): not simulated",
        );
        return None;
    };
    let net = |i: usize| b.netlist.net_of(Endpoint::pin(symbol.id, i as u16));
    let v_ll = number(b.project, symbol, &["voltage_v", "rated_voltage_v"])
        .or_else(|| {
            // Line-to-line voltage of the lines feeding it.
            let (a, c) = (net(*windings.first()?)?, net(*windings.get(1)?)?);
            b.nominal(a, c)
        })
        .unwrap_or_else(|| {
            b.note(
                NoteKind::Assumed,
                Some(symbol.id),
                "motor voltage assumed 400 V",
            );
            400.0
        });
    let (eff_t, pf_t) = typical_motor(kw);
    let mut assumed = Vec::new();
    let mut get = |keys: &[&str], default: f64, what: &str| {
        number(b.project, symbol, keys).unwrap_or_else(|| {
            assumed.push(what.to_string());
            default
        })
    };
    let eff_given = number(b.project, symbol, &["efficiency_pct", "efficiency"]).is_some();
    let pf_given = number(b.project, symbol, &["power_factor", "cos_phi"]).is_some();
    // The Inspector row `efficiency_pct` (percent) is the one a person types; the older key
    // `efficiency` (a fraction) keeps working.
    let mut eff = match number(b.project, symbol, &["efficiency_pct"]) {
        Some(p) if p > 0.0 && p <= 100.0 => p / 100.0,
        _ => get(&["efficiency"], eff_t, "efficiency"),
    };
    let mut pf = get(&["power_factor", "cos_phi"], pf_t, "power factor");
    let slip = typical_slip(kw);
    let rpm = get(&["rpm", "rated_speed_rpm"], 1500.0 * (1.0 - slip), "speed");
    let ilr_given = number(b.project, symbol, &["lr_current_ratio", "ilr_ratio"]).is_some();
    let ilr = get(
        &["lr_current_ratio", "ilr_ratio"],
        7.0,
        "locked-rotor current",
    );
    let amps_default = kw * 1000.0 / (3f64.sqrt() * v_ll * eff * pf);
    let amps = stated_amps(b.project, symbol, kw, v_ll).unwrap_or_else(|| {
        assumed.push("rated current".to_string());
        amps_default
    });
    // A nameplate current is data, a typical efficiency or power factor is a guess: where the
    // two disagree (small motors often draw more than the typical values give), the guess
    // gives way (PC2-179). Two typed values that disagree with the current are still refused.
    let shaft_per_va = kw * 1000.0 / (3f64.sqrt() * v_ll * amps);
    if (shaft_per_va / (eff * pf) - 1.0).abs() > 0.03 {
        if !pf_given {
            pf = (shaft_per_va / eff).clamp(0.4, 0.95);
        } else if !eff_given {
            eff = (shaft_per_va / pf).clamp(0.3, 0.97);
        }
    }
    let connection = match text(b.project, symbol, "connection").as_deref() {
        Some("star" | "y") => Connection::Star,
        _ => Connection::Delta,
    };
    if !assumed.is_empty() {
        b.note(
            NoteKind::Assumed,
            Some(symbol.id),
            format!("typical IE3 values used for: {}", assumed.join(", ")),
        );
    }
    // The typical locked-rotor current is a guess too: a small motor with a low power factor
    // only fits the model with a lower one.
    let ilr_tries: &[f64] = if ilr_given {
        &[0.0]
    } else {
        &[1.0, 6.0 / 7.0, 5.0 / 7.0]
    };
    let fit = |share: f64| {
        Motor::from_nameplate(Nameplate {
            power_w: kw * 1000.0,
            v_ll,
            hz: b.hz,
            rpm,
            current: amps,
            power_factor: pf,
            efficiency: eff,
            lr_current_ratio: if share > 0.0 { ilr * share } else { ilr },
            connection,
        })
    };
    let mut fitted = fit(ilr_tries[0]);
    for &share in &ilr_tries[1..] {
        if fitted.is_ok() {
            break;
        }
        fitted = fit(share);
    }
    match fitted {
        Ok(m) => Some(m),
        Err(e) => {
            b.note(
                NoteKind::Missing,
                Some(symbol.id),
                format!("motor nameplate does not fit a motor model ({e}): not simulated"),
            );
            None
        }
    }
}

/// The motor model of a motor symbol and the notes about what was assumed,
/// for the start simulation. The frequency is the supply's (50 Hz when the
/// drawing does not say).
pub fn motor_of(
    project: &Project,
    netlist: &Netlist,
    symbol: SymbolId,
) -> Result<(Motor, Vec<Note>), String> {
    let symbol = project
        .symbol(symbol)
        .filter(|s| is_motor(s))
        .ok_or("not a motor")?;
    let hz = project
        .potentials()
        .filter(|p| p.kind == PotentialKind::Line)
        .find_map(|p| {
            project
                .potential_systems()
                .find(|s| s.members.contains(&p.id))
                .and_then(|s| s.frequency_hz)
        })
        .unwrap_or(50.0);
    let mut b = Builder {
        project,
        netlist,
        circuit: Circuit::new(),
        hz,
        notes: Vec::new(),
        three_phase: true,
        pulling: &NONE_PULLING,
    };
    match motor_model(&mut b, symbol) {
        Some(m) => Ok((m, b.notes)),
        None => Err(b
            .notes
            .iter()
            .find(|n| n.kind == NoteKind::Missing)
            .map_or_else(
                || "motor cannot be modelled".to_string(),
                |n| n.text.clone(),
            )),
    }
}

/// What each of `motors` draws, A, for those the analysis modelled. A motor it
/// could not model (not three winding terminals, no power entered, a nameplate
/// that fits no motor) is left out rather than given 0 A.
pub fn motor_currents(
    analysis: &Analysis,
    motors: impl Iterator<Item = SymbolId>,
) -> Vec<(SymbolId, f64)> {
    motors
        .filter_map(|m| analysis.load(m).map(|f| (m, f.current)))
        .collect()
}

/// A three-phase motor at its rated point: three equal impedances to a
/// floating star point. Returns the branches to read the current from.
fn motor_load(b: &mut Builder<'_>, symbol: &SymbolInstance) -> Option<Vec<Branch>> {
    let windings = winding_pins(symbol);
    if windings.len() != 3 {
        b.note(
            NoteKind::Limit,
            Some(symbol.id),
            "only three-winding motors are simulated",
        );
        return None;
    }
    let nodes: Vec<Node> = windings
        .iter()
        .filter_map(|&i| b.pin_node(symbol, i))
        .collect();
    if nodes.len() != 3 {
        return None;
    }
    let motor = motor_model(b, symbol)?;
    let zw = motor.z_in(motor.rated_slip());
    let zy = match motor.connection {
        Connection::Star => zw,
        Connection::Delta => zw / Complex::real(3.0),
    };
    let star = b.circuit.node();
    let mut elements: Vec<Branch> = Vec::new();
    for n in nodes {
        elements.push((n, star, b.circuit.elements().len()));
        b.impedance(n, star, zy);
    }
    Some(elements)
}

/// A load that is a plain resistance: a lamp, valve, horn or coil, from its
/// power and the nominal voltage across it.
fn resistive_load(b: &mut Builder<'_>, symbol: &SymbolInstance) -> Option<Vec<Branch>> {
    let nets = (
        b.netlist.net_of(Endpoint::pin(symbol.id, 0)),
        b.netlist.net_of(Endpoint::pin(symbol.id, 1)),
    );
    let (Some(na), Some(nb)) = nets else {
        return None;
    };
    let volts =
        number(b.project, symbol, &["voltage_v", "coil_voltage_v"]).or_else(|| b.nominal(na, nb));
    let Some(volts) = volts else {
        b.note(
            NoteKind::Missing,
            Some(symbol.id),
            "no voltage across the load: not simulated",
        );
        return None;
    };
    let watts = number(b.project, symbol, &["power_w", "coil_power_w"]).unwrap_or_else(|| {
        let w = if is_lamp(symbol) {
            2.0
        } else if is_coil(symbol) {
            3.0
        } else {
            5.0
        };
        b.note(
            NoteKind::Assumed,
            Some(symbol.id),
            format!("power assumed {w} W"),
        );
        w
    });
    let id = b.circuit.elements().len();
    if b.pulling.contains(&symbol.id) && is_coil(symbol) && ac_coil(b, na, nb) {
        // Pulling in: an open magnetic circuit draws several times the
        // sealed apparent power at a low power factor.
        let coil = transformer::CoilVa::new(
            watts,
            number(b.project, symbol, &["coil_inrush_va", "inrush_va"]),
            number(b.project, symbol, &["coil_inrush_cos", "inrush_cos"]),
        );
        let z = volts * volts / coil.pull_in_va.max(1e-6);
        let (r, x) = (
            z * coil.pull_in_cos,
            z * (1.0 - coil.pull_in_cos.powi(2)).sqrt(),
        );
        b.impedance(b.node(na), b.node(nb), Complex::new(r, x));
    } else {
        b.circuit
            .resistor(b.node(na), b.node(nb), volts * volts / watts.max(1e-6));
    }
    Some(vec![(b.node(na), b.node(nb), id)])
}

/// Whether a coil sits on an AC supply: one of its nets carries a line
/// potential.
fn ac_coil(b: &Builder<'_>, na: NetId, nb: NetId) -> bool {
    [na, nb].into_iter().any(|n| {
        let net = b.netlist.net(n);
        net.potentials.iter().chain(net.reachable.iter()).any(|&p| {
            b.project
                .potential(p)
                .is_some_and(|p| p.kind == PotentialKind::Line)
        })
    })
}

/// A transformer drawn in the coil style has "coil" in its library name but
/// is a source, not a coil to energise.
fn is_transformer(symbol: &SymbolInstance) -> bool {
    symbol.symbol.0.contains("/transformers/transformer_")
}

/// The coil voltage a part states, and whether it is DC: its `coil_voltage` text ("24 V DC"),
/// else the "coil 24 V DC" in its description.
fn rated_coil_volts(project: &Project, symbol: &SymbolInstance) -> Option<(f64, bool)> {
    let device = project.device(symbol.device()?)?;
    let parse = |text: &str| {
        let text = text.trim().to_ascii_uppercase();
        let digits: String = text
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let volts: f64 = digits.parse().ok()?;
        let rest = text[digits.len()..].trim_start().strip_prefix('V')?;
        Some((volts, rest.trim_start().starts_with("DC")))
    };
    let stated = |p: &novo_core::Properties| match p.get("coil_voltage")? {
        Value::Text(t) => parse(t),
        _ => None,
    };
    stated(&device.properties).or_else(|| {
        let mut parts = device.parts.iter().filter_map(|p| project.part(*p));
        parts.find_map(|p| {
            stated(&p.properties).or_else(|| {
                let lower = p.description.to_ascii_lowercase();
                let at = lower.find("coil ")?;
                parse(&p.description[at + "coil ".len()..])
            })
        })
    })
}

/// The winding resistance a meter reads between two terminals of a load, ohms, and whether the
/// number is an estimate. A motor: twice the star-equivalent stator resistance of its nameplate
/// model. A coil: its `coil_resistance_ohm`, else a fraction of the hot value `V^2 / P` for an AC
/// coil (the winding is far lower than the impedance it shows on AC) and the whole of it for a DC
/// coil. A lamp or valve: `V^2 / P`.
pub(crate) fn winding_ohms(
    project: &Project,
    netlist: &Netlist,
    symbol: &SymbolInstance,
) -> Option<(f64, bool)> {
    let three_phase = project
        .potentials()
        .filter(|p| p.kind == PotentialKind::Line && phase_digit(&p.name).is_some())
        .count()
        >= 2;
    let mut b = Builder {
        project,
        netlist,
        circuit: Circuit::new(),
        hz: 50.0,
        notes: Vec::new(),
        three_phase,
        pulling: &NONE_PULLING,
    };
    if is_motor(symbol) {
        let m = motor_model(&mut b, symbol)?;
        let star = match m.connection {
            Connection::Star => m.r1,
            Connection::Delta => m.r1 / 3.0,
        };
        return Some((2.0 * star, true));
    }
    if let Some(r) = number(project, symbol, &["coil_resistance_ohm", "resistance_ohm"]) {
        return Some((r, false));
    }
    let (na, nb) = (
        netlist.net_of(Endpoint::pin(symbol.id, 0))?,
        netlist.net_of(Endpoint::pin(symbol.id, 1))?,
    );
    // The coil's own rating comes before the supply drawn to it: a coil behind a dead output
    // has no voltage there, and 230 V would give a 24 V coil kilo-ohms (PC2-197).
    let rated = is_coil(symbol)
        .then(|| rated_coil_volts(project, symbol))
        .flatten();
    let volts = number(project, symbol, &["voltage_v", "coil_voltage_v"])
        .or_else(|| rated.map(|(v, _)| v))
        .or_else(|| b.nominal(na, nb))
        // No rating and no supply voltage drawn: the mains of the sample projects, said in the reading's note.
        .unwrap_or(230.0);
    let watts =
        number(project, symbol, &["power_w", "coil_power_w"]).unwrap_or(if is_lamp(symbol) {
            2.0
        } else if is_coil(symbol) {
            3.0
        } else {
            5.0
        });
    let hot = volts * volts / watts.max(1e-6);
    Some((
        if is_coil(symbol) && !rated.is_some_and(|(_, dc)| dc) && ac_coil(&b, na, nb) {
            hot * 0.1
        } else {
            hot
        },
        true,
    ))
}
