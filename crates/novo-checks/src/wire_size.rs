//! Wire sizing: the cross-section every power wire needs for the current it
//! carries, and whether the wire that is drawn has it.
//!
//! Nothing here is typed in by hand. The loads and the protective devices
//! come from the single-line model ([`crate::single_line`]): the current a
//! run carries (stated, or calculated from the motor, heater or what hangs
//! below it) and the device above it. The conditions come from the wire
//! (`installation_method`, `insulation`, `ambient_c`, `grouped_circuits`), else
//! the project (`machine.installation_method`, `machine.ambient_c`), and the
//! grouping can be counted from the ducts the routed wires lie in
//! ([`grouping_from_ducts`]).
//!
//! # Method (IEC 60364-5-52 with IEC 60364-4-43 §433 and IEC 60204-1 §12)
//!
//! 1. Design current for the cable: `max(Ib, In)`: the load current, or the
//!    rating of the device that protects the run against overload when that
//!    is larger (`Ib ≤ In ≤ Iz`). The cable must be rated for the device that
//!    guards it, not only for what it carries today.
//! 2. The smallest standard section whose `Iz = Iz0 · k1 · k2` is at least
//!    that, with `Iz0` from the installation method and insulation, `k1`
//!    the ambient factor and `k2` the grouping factor
//!    ([`crate::calc::tables::TableSet`]).
//! 3. The smallest section that keeps the voltage drop of the run within the
//!    project's limit at the load current, where the run has a length.
//! 4. The required section is the larger of the two. The wire is *undersized*
//!    when the drawn section is smaller.
//!
//! The tables are planning values until the user loads licensed ones, so a
//! result is marked `(estimate)` whenever the load current is not stated or
//! a condition is a default the drawing does not state.
//!
//! Where the user finds it: the wire list's "Needs mm²" and "Sizing"
//! columns, the 3D cabinet view (wire thickness follows the section, and a
//! wire with none is drawn at the section it needs), and the Autopilot
//! proposals.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    Netlist, PotentialKind, Project, Rail, RailId, SymbolId, SymbolRole, Wire, WireId,
};

use crate::calc::Insulation;
use crate::calc::cable::{Circuit, Loaded, Method};
use crate::calc::drop::{Run, Supply};
use crate::calc::tables::TableSet;
use crate::calc_checks::{
    AMBIENT_C, GROUPED_CIRCUITS, installation_method_text, number, overload_behind,
    stated_setting_a, wire_insulation, wire_number,
};
use crate::single_line::{Kind, Origin, SingleLine, single_line_with};
use crate::standards::keys;

/// The air temperature taken for a wire inside a cabinet when neither the
/// wire nor the project states one: the upper ambient of IEC 60204-1 §4.4.3.
pub const CABINET_AMBIENT_C: f64 = 40.0;

/// The air temperature a proposed section is chosen for: the wire's (or its
/// cable's) `ambient_c`, else the project's machine ambient, else for a wire
/// inside the cabinet [`CABINET_AMBIENT_C`] and for a cable core 30 °C. The
/// flag is true when the value is assumed.
pub fn proposal_ambient_c(project: &Project, wire: &Wire) -> (f64, bool) {
    let stated = wire_number(project, wire, AMBIENT_C)
        .or_else(|| number(&project.info().properties, keys::AMBIENT_C))
        .filter(|a| a.is_finite());
    match stated {
        Some(a) => (a, false),
        None if project.core_of_wire(wire.id).is_some() => (30.0, true),
        None => (CABINET_AMBIENT_C, true),
    }
}

/// What the sizing says about a wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The drawn section carries the design current and keeps the drop.
    Adequate,
    /// The drawn section is smaller than the one needed.
    Undersized,
    /// The wire has no section: the one it needs is shown.
    NoSection,
    /// Thinner than the rating table starts, with no protective device to
    /// show it too small: its rating is not checked.
    NotRated,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Adequate => "ok",
            Verdict::Undersized => "undersized",
            Verdict::NoSection => "no section",
            Verdict::NotRated => "not rated",
        }
    }
}

/// Which limit set the required section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Governs {
    /// Current-carrying capacity (`Iz`).
    Current,
    /// Voltage drop.
    Drop,
    /// Thermal withstand of a short circuit (`k²S² ≥ I²t`).
    ShortCircuit,
}

/// The sizing of one wire.
#[derive(Debug, Clone, PartialEq)]
pub struct WireSize {
    pub wire: WireId,
    /// Load current `Ib` of the run, A, and where it came from.
    pub load_a: f64,
    pub load_origin: Origin,
    /// The protective device above the run and its rating `In`, A.
    pub protector: Option<(String, f64)>,
    /// `max(Ib, In)`, A: what the cable has to be rated for.
    pub design_a: f64,
    pub method: Method,
    pub insulation: Insulation,
    pub loaded: Loaded,
    pub ambient_c: f64,
    pub grouped_circuits: u32,
    /// Combined derating `k1 · k2`.
    pub derating: f64,
    /// The smallest standard section that carries the design current here.
    pub for_current_mm2: Option<f64>,
    /// The smallest standard section that keeps the drop (needs a length).
    pub for_drop_mm2: Option<f64>,
    /// The smallest standard section that withstands the let-through energy
    /// the protective device states (`let_through_i2t`); `None` when the
    /// device states none (not checked).
    pub for_short_circuit_mm2: Option<f64>,
    /// The larger of the limits, the section the wire needs. `None` above
    /// 120 mm² or outside the tables.
    pub required_mm2: Option<f64>,
    pub governs: Governs,
    /// The wire's own (or its cable core's) section, mm².
    pub stated_mm2: Option<f64>,
    /// `Iz` of the drawn section in these conditions, A.
    pub iz_a: Option<f64>,
    pub verdict: Verdict,
    /// What was assumed because the drawing does not say.
    pub assumed: Vec<&'static str>,
    /// One sentence each: why the verdict is what it is.
    pub reasons: Vec<String>,
}

impl WireSize {
    /// The result rests on a default or a current that is not stated.
    pub fn is_estimate(&self) -> bool {
        !self.assumed.is_empty() || matches!(self.load_origin, Origin::Assumed | Origin::Proposed)
    }

    /// The section to draw: the drawn one, else the one the wire needs.
    /// The flag is true when it is the needed one (an estimate).
    pub fn drawn_mm2(&self) -> Option<(f64, bool)> {
        match (self.stated_mm2, self.required_mm2) {
            (Some(s), _) => Some((s, false)),
            (None, Some(r)) => Some((r, true)),
            _ => None,
        }
    }

    /// `16 mm² (estimate)`: the section the wire needs, for a table cell.
    pub fn needs_text(&self) -> String {
        match self.required_mm2 {
            Some(r) => {
                let mut t = format!("{} mm²", crate::single_line::fmt(r));
                if self.is_estimate() {
                    t.push_str(" (estimate)");
                }
                t
            }
            None => "above 120 mm²".to_owned(),
        }
    }

    /// The verdict in a few words for a table cell.
    pub fn verdict_text(&self) -> String {
        match self.verdict {
            Verdict::Adequate => "ok".to_owned(),
            Verdict::Undersized => format!(
                "undersized: {}",
                self.reasons.first().map_or("see the Check list", |r| r)
            ),
            Verdict::NoSection => "no section".to_owned(),
            Verdict::NotRated => "below the rating table".to_owned(),
        }
    }
}

/// The sizing of every power wire that sits on a run of the diagram.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WireSizes {
    pub by_wire: BTreeMap<WireId, WireSize>,
    /// Protective and neutral wires of the runs, against their phases.
    pub conductors: BTreeMap<WireId, crate::wire_conductors::ConductorSize>,
}

impl WireSizes {
    pub fn get(&self, wire: WireId) -> Option<&WireSize> {
        self.by_wire.get(&wire)
    }

    pub fn undersized(&self) -> impl Iterator<Item = &WireSize> {
        self.by_wire
            .values()
            .filter(|w| w.verdict == Verdict::Undersized)
    }
}

/// The sizing for a project: builds the single-line model and the duct
/// grouping and sizes every wire on a run.
pub fn size_wires(project: &Project, netlist: &Netlist, tables: &TableSet) -> WireSizes {
    let diagram = plain(project, netlist, tables);
    let grouping = grouping_from_ducts(
        project,
        &diagram,
        &novo_routing::model::route_project(project),
    );
    size_from(project, &diagram, tables, &grouping)
}

/// [`size_wires`] for a drawing KoperCAD is making: an unstated wire inside
/// the cabinet is sized for [`CABINET_AMBIENT_C`], the air it will see.
pub fn size_wires_for_drawing(
    project: &Project,
    netlist: &Netlist,
    tables: &TableSet,
) -> WireSizes {
    let diagram = plain(project, netlist, tables);
    let grouping = grouping_from_ducts(
        project,
        &diagram,
        &novo_routing::model::route_project(project),
    );
    size_from_at(project, &diagram, tables, &grouping, CABINET_AMBIENT_C)
}

/// The circuits counted with each wire that lies in a duct: the one count
/// every check, table and diagram rates a wire with when the wire states
/// none.
pub fn duct_grouping(
    project: &Project,
    netlist: &Netlist,
    tables: &TableSet,
) -> BTreeMap<WireId, u32> {
    let diagram = plain(project, netlist, tables);
    grouping_from_ducts(
        project,
        &diagram,
        &novo_routing::model::route_project(project),
    )
}

/// The diagram with no circuits counted: what the counting itself reads.
fn plain(project: &Project, netlist: &Netlist, tables: &TableSet) -> SingleLine {
    single_line_with(project, netlist, tables, &BTreeMap::new(), &BTreeMap::new())
}

/// Circuits lying side by side in a duct: for every wire of a run, the largest
/// number of circuits (see [`circuit_of`]) present at one cross-section of a
/// duct the wire
/// passes through. Runs that use the same duct at different places along it
/// are not counted together. A wire whose place in a duct is not known counts
/// over the whole duct. The three wires of one three-phase run are one
/// circuit. A circuit carrying no more than 30 % of what its thinnest
/// conductor is rated for in that bunch is not counted against the others
/// (IEC 60364-5-52 523.5). `1` entries are left out.
pub fn grouping_from_ducts(
    project: &Project,
    diagram: &SingleLine,
    routed: &novo_routing::model::Routed,
) -> BTreeMap<WireId, u32> {
    // Where each run, and each of its wires, lies along each duct.
    let mut run_spans: BTreeMap<u64, BTreeMap<usize, Vec<(f64, f64)>>> = BTreeMap::new();
    let mut wire_spans: BTreeMap<WireId, BTreeMap<u64, Vec<(f64, f64)>>> = BTreeMap::new();
    let mut runs_of: BTreeMap<WireId, BTreeSet<usize>> = BTreeMap::new();
    let mut loads: BTreeMap<usize, (Option<f64>, Option<f64>)> = BTreeMap::new();
    let tables = TableSet::builtin();
    for node in &diagram.nodes {
        let Some(link) = &node.link else { continue };
        let stated_load = link
            .current_a
            .value
            .filter(|_| !matches!(link.current_a.origin, Origin::Assumed | Origin::Proposed));
        let circuit = circuit_of(diagram, node.id);
        // A circuit is as loaded as its heaviest run; one run with no stated
        // load leaves it counted.
        let iz = link.iz_a.value;
        loads
            .entry(circuit)
            .and_modify(|(load, rated): &mut (Option<f64>, Option<f64>)| {
                *load = load.zip(stated_load).map(|(a, b)| a.max(b));
                *rated = rated.zip(iz).map(|(a, b)| a.min(b));
            })
            .or_insert((stated_load, iz));
        for seg in &link.segments {
            let Some(route) = routed.routes.get(&seg.wire.raw()) else {
                continue;
            };
            for d in &route.ducts {
                let spans = spans_in_duct(project, *d, &route.points);
                run_spans
                    .entry(*d)
                    .or_default()
                    .entry(circuit)
                    .or_default()
                    .extend(&spans);
                wire_spans.entry(seg.wire).or_default().insert(*d, spans);
                runs_of.entry(seg.wire).or_default().insert(circuit);
            }
        }
    }
    let covers = |spans: &[(f64, f64)], at: f64| spans.iter().any(|(a, b)| *a <= at && at <= *b);
    wire_spans
        .into_iter()
        .filter_map(|(wire, ducts)| {
            let mut most = 0;
            for (d, mine) in &ducts {
                let Some(all) = run_spans.get(d) else {
                    continue;
                };
                // The count only rises where a run begins, so those places
                // and the wire's own ends are enough.
                let starts = all.values().flatten().map(|(a, _)| *a);
                for at in starts.chain(mine.iter().map(|(a, _)| *a)) {
                    if !covers(mine, at) {
                        continue;
                    }
                    let here: Vec<usize> = all
                        .iter()
                        .filter(|(_, spans)| covers(spans, at))
                        .map(|(id, _)| *id)
                        .collect();
                    // `iz_a` rates the run alone, so scale it to the bunch.
                    let k = tables.grouping_factor(u32::try_from(here.len()).unwrap_or(u32::MAX));
                    let light = |id: &usize| {
                        matches!(loads.get(id), Some((Some(load), Some(iz)))
                            if *load <= 0.3 * iz * k)
                    };
                    let own_light = runs_of
                        .get(&wire)
                        .is_some_and(|r| r.iter().any(|id| here.contains(id) && light(id)));
                    // The wire's own circuit is always one of them.
                    let n = here.iter().filter(|id| !light(id)).count() + usize::from(own_light);
                    most = most.max(n);
                }
            }
            (most > 1).then_some((wire, most as u32))
        })
        .collect()
}

/// The stretches of a duct (distance along it, mm) that a route runs in: its
/// segments along the duct inside its width, and the places it crosses it.
/// The whole duct when the route cannot be placed in it.
fn spans_in_duct(project: &Project, duct: u64, points: &[novo_routing::Point]) -> Vec<(f64, f64)> {
    let whole = vec![(f64::MIN, f64::MAX)];
    let Some(rail) = project.get::<Rail>(RailId::from(duct)) else {
        return whole;
    };
    let half = rail.width / 2.0 + 0.5;
    // (along, across) from the duct's start and centre line.
    let local = |p: &novo_routing::Point| {
        if rail.vertical {
            (p.y - rail.y, p.x - rail.x)
        } else {
            (p.x - rail.x, p.y - rail.y)
        }
    };
    let mut spans = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (local(&pair[0]), local(&pair[1]));
        let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
        let (near, far) = (a.1.min(b.1), a.1.max(b.1));
        if far < -half || near > half || hi < -0.5 || lo > rail.length + 0.5 {
            continue;
        }
        spans.push((lo.max(0.0), hi.min(rail.length)));
    }
    if spans.is_empty() { whole } else { spans }
}

/// The circuit a box belongs to: its own or nearest protective device above
/// it. The cable to a breaker, the contactors behind it and the motor cable
/// are one loaded circuit in a duct, however many runs the diagram draws.
fn circuit_of(diagram: &SingleLine, node: usize) -> usize {
    let mut at = node;
    loop {
        let here = &diagram.nodes[at];
        match here.parent {
            _ if here.kind.is_protective() => return at,
            // Nothing protective on the way up: each run counts by itself.
            None => return node,
            Some(parent) => at = parent,
        }
    }
}

/// Whether the protective device `tag` has a setting range.
fn adjustable(
    project: &Project,
    diagram: &SingleLine,
    devices: &BTreeMap<&str, novo_core::DeviceId>,
    tag: &str,
) -> bool {
    let ranged = devices.get(tag).is_some_and(|d| {
        crate::calc_checks::device_number(project, *d, crate::calc_checks::SETTING_MAX_A).is_some()
    });
    ranged
        || diagram.nodes.iter().any(|n| {
            n.tag == tag && matches!(n.kind, Kind::MotorProtection | Kind::MotorCircuitProtector)
        })
}

/// What a wire end belongs to: its device (a terminal's strip counts as one
/// device), else the symbol itself.
fn owner(project: &Project, symbol: SymbolId) -> (u8, u64) {
    match project.symbol(symbol).map(|s| &s.role) {
        Some(SymbolRole::Device { device, .. }) => (0, device.raw()),
        Some(SymbolRole::Terminal { terminals }) => terminals
            .first()
            .and_then(|t| project.terminal(*t))
            .map_or((1, symbol.raw()), |t| (0, t.strip.raw())),
        _ => (1, symbol.raw()),
    }
}

/// The two devices a wire joins, smaller first: the phases of one run lie
/// between the same two devices even when each ends on its own terminal.
pub(crate) fn pair_of(project: &Project, wire: &Wire) -> Option<Pair> {
    let a = owner(project, wire.from.as_pin()?.symbol);
    let b = owner(project, wire.to.as_pin()?.symbol);
    Some(if a <= b { (a, b) } else { (b, a) })
}

pub(crate) type Pair = ((u8, u64), (u8, u64));

/// The smallest standard section whose `Iz = Iz0 · k1 · k2` is at least
/// `design_a` for the installation: the textbook selection step of
/// IEC 60364-5-52. `None` above 120 mm² or outside the tables.
pub fn smallest_for_current(
    tables: &TableSet,
    design_a: f64,
    insulation: Insulation,
    method: Method,
    loaded: Loaded,
    ambient_c: f64,
    circuits: u32,
) -> Option<f64> {
    tables.sections().iter().copied().find(|s| {
        Circuit {
            design_current: design_a,
            device_rating: design_a,
            section_mm2: *s,
            insulation,
            method,
            loaded,
            ambient_c,
            grouped_circuits: circuits,
        }
        .rating_with(tables)
        .is_some_and(|iz| iz * (1.0 + 1e-9) >= design_a)
    })
}

/// Sizes every wire of the diagram's runs. `grouping` gives the circuits
/// bunched with a wire where the wire states none.
pub fn size_from(
    project: &Project,
    diagram: &SingleLine,
    tables: &TableSet,
    grouping: &BTreeMap<WireId, u32>,
) -> WireSizes {
    size_from_at(project, diagram, tables, grouping, 30.0)
}

fn size_from_at(
    project: &Project,
    diagram: &SingleLine,
    tables: &TableSet,
    grouping: &BTreeMap<WireId, u32>,
    cabinet_ambient: f64,
) -> WireSizes {
    let props = &project.info().properties;
    let project_ambient = number(props, keys::AMBIENT_C).filter(|a| a.is_finite());
    let project_method = match props.get(keys::DEFAULT_INSTALLATION_METHOD) {
        Some(novo_core::Value::Text(t)) => Method::parse(t),
        _ => None,
    };
    let mut pairs: BTreeMap<Pair, Vec<WireId>> = BTreeMap::new();
    let netlist = project.netlist();
    for w in project.wires() {
        // Earth and neutral conductors carry no load current of the run.
        let kind = netlist
            .net_of_wire(w)
            .and_then(|n| netlist.net(n).potential())
            .and_then(|p| project.potential(p))
            .map(|p| p.kind);
        if matches!(
            kind,
            Some(PotentialKind::ProtectiveEarth | PotentialKind::Neutral | PotentialKind::Pen)
        ) {
            continue;
        }
        if let Some(key) = pair_of(project, w) {
            pairs.entry(key).or_default().push(w.id);
        }
    }
    let behind = overload_behind(project);
    let mut out = WireSizes::default();
    let devices: BTreeMap<&str, novo_core::DeviceId> = diagram
        .nodes
        .iter()
        .filter_map(|n| Some((n.tag.as_str(), n.device?)))
        .collect();
    for node in &diagram.nodes {
        let Some(link) = &node.link else { continue };
        // A circuit of a board states no load: the cable then has to carry
        // what its protective device lets through (IEC 60364-4-43).
        let stated_load = link.current_a.value.filter(|a| *a > 0.0);
        let loaded = if link.three_phase {
            Loaded::Three
        } else {
            Loaded::Two
        };
        let supply = if link.three_phase {
            Supply::ThreePhase
        } else {
            Supply::TwoWire
        };
        let voltage = link.voltage_v.value.unwrap_or(diagram.voltage_v);
        // An adjustable breaker with a usable setting is rated at that setting.
        let set = link.protected_by.as_ref().and_then(|(tag, _)| {
            devices
                .get(tag.as_str())
                .and_then(|d| stated_setting_a(project, *d, stated_load))
        });
        let protector = link
            .protected_by
            .clone()
            .map(|(tag, n)| (tag, set.map_or(n, |s| s.min(n))));
        // An adjustable breaker with no usable setting is judged at the top of
        // its range, the cautious value, and the message says so.
        let range_top = set.is_none()
            && protector
                .as_ref()
                .is_some_and(|(tag, _)| adjustable(project, diagram, &devices, tag));
        // The diagram follows one conductor of a run; the other phases lie
        // between the same two symbols and carry the same current.
        // Each member keeps the drawn wire it stands beside: the other phases
        // share its ducts, so they count the same circuits.
        let mut members: Vec<(WireId, Option<f64>, WireId)> = Vec::new();
        for seg in &link.segments {
            members.push((
                seg.wire,
                seg.section_mm2
                    .value
                    .filter(|_| seg.section_mm2.origin == Origin::Stated),
                seg.wire,
            ));
            if link.poles > 1
                && let Some(key) = project.wire(seg.wire).and_then(|w| pair_of(project, w))
                && let Some(all) = pairs.get(&key)
            {
                for other in all
                    .iter()
                    .filter(|w| **w != seg.wire && !link.segments.iter().any(|s| s.wire == **w))
                    .take(link.poles - 1)
                {
                    let section = project
                        .wire(*other)
                        .and_then(|w| crate::calc_checks::wire_section(project, w));
                    members.push((*other, section, seg.wire));
                }
            }
        }
        for (wire_id, section, beside) in members {
            let Some(wire) = project.wire(wire_id) else {
                continue;
            };
            // A lead of a star-delta motor carries its share of the current.
            // An overload relay on the way to every load gives the overload
            // protection (IEC 60364-4-43 §433.1, §433.2.2), so the breaker or
            // fuse above it does not have to be covered by the cable.
            let (relay, share) = behind.get(&wire_id).copied().unwrap_or((None, 1.0));
            let above = protector
                .as_ref()
                .map(|(_, n)| n * share)
                .filter(|a| *a > 0.0);
            let guard = match (above, relay) {
                (Some(a), Some(r)) => Some(a.min(r)),
                (a, r) => a.or(r),
            };
            let Some(load) = stated_load.map(|l| l * share).or(guard) else {
                continue;
            };
            let design = guard.map_or(load, |n| load.max(n));
            let mut assumed: Vec<&'static str> = Vec::new();
            if stated_load.is_none() {
                assumed.push("no load stated: the protective device's current");
            }
            if range_top && guard == above {
                assumed.push("top of the setting range (no setting stated)");
            }
            let (method, from_wire) = match installation_method_text(project, wire)
                .as_deref()
                .and_then(Method::parse)
            {
                Some(m) => (m, true),
                None => match project_method {
                    Some(m) => (m, true),
                    None => (Method::C, false),
                },
            };
            if !from_wire {
                assumed.push("installation method C");
            }
            let insulation = wire_insulation(project, wire);
            let ambient = match wire_number(project, wire, AMBIENT_C).or(project_ambient) {
                Some(a) => a,
                None if cabinet_ambient > 30.0 && project.core_of_wire(wire.id).is_none() => {
                    assumed.push("40 °C ambient");
                    cabinet_ambient
                }
                None => {
                    assumed.push("30 °C ambient");
                    30.0
                }
            };
            let circuits = match wire_number(project, wire, GROUPED_CIRCUITS)
                .filter(|n| *n >= 1.0)
                .map(|n| n.round() as u32)
            {
                Some(n) => n,
                None => match grouping.get(&wire_id).max(grouping.get(&beside)) {
                    Some(n) => *n,
                    None => {
                        assumed.push("one circuit (not grouped)");
                        1
                    }
                },
            };
            let at = |section: f64| Circuit {
                design_current: load,
                device_rating: design,
                section_mm2: section,
                insulation,
                method,
                loaded,
                ambient_c: ambient,
                grouped_circuits: circuits,
            };
            let derating = tables
                .ambient_factor(ambient, insulation)
                .map(|k1| k1 * tables.grouping_factor(circuits))
                .unwrap_or(f64::NAN);
            let for_current = smallest_for_current(
                tables, design, insulation, method, loaded, ambient, circuits,
            );
            // A voltage drop at the breaker's rating would be a guess.
            let for_drop = match (
                link.length_m.value.filter(|_| stated_load.is_some()),
                diagram.drop_limit_percent,
            ) {
                (Some(l), limit) if l > 0.0 && limit > 0.0 => {
                    tables.sections().iter().copied().find(|s| {
                        let mut r = Run::new(l, *s, load, supply, voltage);
                        r.power_factor = link.power_factor.value.unwrap_or(1.0);
                        r.temperature_c = insulation.max_temperature();
                        r.drop_percent().is_some_and(|d| d <= limit)
                    })
                }
                _ => None,
            };
            // Thermal withstand: k²S² ≥ I²t of the device that guards the run,
            // where the maker's let-through energy is stated on it.
            let i2t = link.protected_by.as_ref().and_then(|(tag, _)| {
                let device = project.devices().find(|d| d.tag.to_string() == *tag)?;
                crate::calc_checks::device_number(
                    project,
                    device.id,
                    crate::calc_checks::LET_THROUGH_I2T,
                )
                .filter(|e| e.is_finite() && *e > 0.0)
            });
            let k = insulation.k_copper();
            let for_short = i2t.and_then(|e| {
                tables
                    .sections()
                    .iter()
                    .copied()
                    .find(|s| k * k * s * s * (1.0 + 1e-9) >= e)
            });
            let rated_ok = tables.ambient_factor(ambient, insulation).is_some()
                && tables.has_column(insulation, method, loaded);
            let (mut required, mut governs) = match (for_current, for_drop) {
                _ if !rated_ok => (None, Governs::Current),
                (Some(c), Some(d)) if d > c => (Some(d), Governs::Drop),
                (Some(c), _) => (Some(c), Governs::Current),
                _ => (None, Governs::Current),
            };
            if let (Some(r), Some(sc)) = (required, for_short)
                && sc > r
            {
                required = Some(sc);
                governs = Governs::ShortCircuit;
            }
            let stated = section;
            let iz = stated.and_then(|s| at(s).rating_with(tables));
            let mut reasons = Vec::new();
            let verdict = match (stated, required) {
                (None, _) => Verdict::NoSection,
                (Some(s), Some(r))
                    if s < tables.sections()[0]
                        && r <= tables.sections()[0]
                        && link.protected_by.is_none() =>
                {
                    Verdict::NotRated
                }
                (Some(s), Some(r)) if s + 1e-9 < r => {
                    match governs {
                        Governs::Current => reasons.push(format!(
                            "{} mm² carries {} A here, {} A needed ({}{})",
                            crate::single_line::fmt(s),
                            iz.map_or("?".to_owned(), crate::single_line::fmt),
                            crate::single_line::fmt(design),
                            stated_load.map_or_else(
                                || "no load stated".to_owned(),
                                |_| format!("{} A load", crate::single_line::fmt(load))
                            ),
                            // What set the current, when that is not the load.
                            match &protector {
                                _ if relay.is_some_and(|r| guard == Some(r))
                                    && (stated_load.is_none() || design > load) =>
                                {
                                    format!(
                                        ", {} A set on the overload relay",
                                        crate::single_line::fmt(design)
                                    )
                                }
                                Some((tag, n)) if stated_load.is_none() || *n * share > load => {
                                    let amps = crate::single_line::fmt(*n * share);
                                    if set.is_some() {
                                        format!(", {amps} A set on {tag}")
                                    } else if range_top {
                                        format!(
                                            ", {amps} A top of the setting range of {tag}, \
                                             no setting stated"
                                        )
                                    } else {
                                        format!(", {amps} A protective device {tag}")
                                    }
                                }
                                _ => String::new(),
                            }
                        )),
                        Governs::ShortCircuit => reasons.push(format!(
                            "{} mm² withstands {} A²s but the device lets through {} A²s",
                            crate::single_line::fmt(s),
                            crate::single_line::fmt((k * k * s * s).round()),
                            crate::single_line::fmt(i2t.unwrap_or(0.0).round())
                        )),
                        Governs::Drop => reasons.push(format!(
                            "{} mm² gives more than the {} % voltage drop over {} m at {} A",
                            crate::single_line::fmt(s),
                            crate::single_line::fmt(diagram.drop_limit_percent),
                            crate::single_line::fmt(link.length_m.value.unwrap_or(0.0)),
                            crate::single_line::fmt(load)
                        )),
                    }
                    Verdict::Undersized
                }
                (Some(_), _) => Verdict::Adequate,
            };
            let candidate = WireSize {
                wire: wire_id,
                load_a: load,
                load_origin: if stated_load.is_some() {
                    link.current_a.origin
                } else {
                    Origin::Assumed
                },
                protector: protector.clone(),
                design_a: design,
                method,
                insulation,
                loaded,
                ambient_c: ambient,
                grouped_circuits: circuits,
                derating,
                for_current_mm2: for_current,
                for_drop_mm2: for_drop,
                for_short_circuit_mm2: for_short,
                required_mm2: required,
                governs,
                stated_mm2: stated,
                iz_a: iz,
                verdict,
                assumed,
                reasons,
            };
            // A wire on several runs is sized for the heaviest.
            match out.by_wire.get(&wire_id) {
                Some(old) if old.design_a >= candidate.design_a => {}
                _ => {
                    out.by_wire.insert(wire_id, candidate);
                }
            }
        }
    }
    out.conductors = crate::wire_conductors::size_conductors(project, &netlist, diagram);
    out
}

/// Undersized wires as design-check problems (Check list, cable rating).
///
/// The same count, method and verdict as the wire list's "Sizing" column.
/// A verdict that rests on a guessed method, load or circuit count is a
/// warning; otherwise it is an error. The line says what was taken. Wires that an earlier
/// cable-rating problem already marks are left to that problem.
pub(crate) fn problems(cx: &crate::Context<'_>, tables: &TableSet, out: &mut Vec<crate::Problem>) {
    use crate::{Problem, ProblemKind, Severity};
    use novo_core::AnyId;
    let project = cx.project;
    let netlist = project.netlist();
    let diagram = plain(project, &netlist, tables);
    let sizes = size_from(project, &diagram, tables, &cx.grouping);
    let flagged: BTreeSet<WireId> = out
        .iter()
        .filter(|p| p.kind == ProblemKind::CableRating)
        .flat_map(|p| p.at.iter())
        .filter_map(|a| match a {
            AnyId::Wire(w) => Some(*w),
            _ => None,
        })
        .collect();
    for size in sizes.undersized() {
        if flagged.contains(&size.wire) {
            continue;
        }
        let Some(wire) = project.wire(size.wire) else {
            continue;
        };
        let (Some(stated), Some(need)) = (size.stated_mm2, size.required_mm2) else {
            continue;
        };
        let name = match wire.number.as_deref().filter(|n| !n.is_empty()) {
            Some(n) => format!("Wire {n}"),
            None => format!(
                "The wire from {} to {}",
                cx.endpoint_label(wire.from),
                cx.endpoint_label(wire.to)
            ),
        };
        let fmt = crate::single_line::fmt;
        let mut message = format!(
            "{name} is {} mm² but its run needs {} mm²: {}",
            fmt(stated),
            fmt(need),
            size.reasons.first().map_or("", String::as_str)
        );
        if size.is_estimate() {
            let mut taken = size.assumed.clone();
            let bunch = format!(
                "{} circuits counted in the duct, standby feeders included",
                size.grouped_circuits
            );
            if size.grouped_circuits > 1 {
                taken.push(&bunch);
            }
            if taken.is_empty() {
                taken.push("a load that is not stated");
            }
            message.push_str(&format!(" (estimate: {})", taken.join(", ")));
        }
        let mut problem = Problem::new(
            ProblemKind::CableRating,
            vec![AnyId::Wire(size.wire)],
            message,
        );
        // Failing with one circuit at 30 °C is certain: those are the kindest
        // conditions. A guessed method, load or count is not.
        let guessed = size.assumed.contains(&"installation method C")
            || matches!(size.load_origin, Origin::Assumed | Origin::Proposed)
            || cx.grouping.contains_key(&size.wire);
        problem.severity = if guessed {
            Severity::Warning
        } else {
            Severity::Error
        };
        out.push(problem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Insulation::{Pvc, Xlpe};
    use Loaded::{Three, Two};
    use Method::{B2, C};

    fn pick(a: f64, i: Insulation, m: Method, l: Loaded, amb: f64, n: u32) -> Option<f64> {
        smallest_for_current(&TableSet::builtin(), a, i, m, l, amb, n)
    }

    /// Textbook: 32 A, three loaded PVC conductors, method C, 30 °C: the
    /// 4 mm² column reads 32 A.
    #[test]
    fn thirty_two_amps_method_c_30c_is_four_mm2() {
        assert_eq!(pick(32.0, Pvc, C, Three, 30.0, 1), Some(4.0));
    }

    /// The same load at 40 °C (k1 = 0.87): 4 mm² gives 27.8 A, so 6 mm².
    #[test]
    fn hot_cabinet_asks_for_one_size_more() {
        assert_eq!(pick(32.0, Pvc, C, Three, 40.0, 1), Some(6.0));
    }

    /// Three bunched circuits (k2 = 0.70) at 40 °C: 6 mm² gives 25.0 A, so
    /// 10 mm² (34.7 A).
    #[test]
    fn grouping_and_heat_stack() {
        assert_eq!(pick(32.0, Pvc, C, Three, 40.0, 3), Some(10.0));
    }

    /// XLPE carries more than PVC: 32 A at 30 °C needs less copper.
    #[test]
    fn xlpe_is_smaller_than_pvc() {
        let pvc = pick(60.0, Pvc, C, Three, 30.0, 1).unwrap();
        let xlpe = pick(60.0, Xlpe, C, Three, 30.0, 1).unwrap();
        assert!(xlpe < pvc, "{xlpe} vs {pvc}");
    }

    /// Two loaded conductors carry more than three.
    #[test]
    fn two_loaded_is_smaller_than_three() {
        assert_eq!(pick(25.0, Pvc, C, Two, 30.0, 1), Some(2.5));
        assert_eq!(pick(25.0, Pvc, C, Three, 30.0, 1), Some(4.0));
    }

    /// Method B2 (conduit) carries less than C: a 20 A load needs 2.5 mm²
    /// in conduit (B2 three: 18 A at 2.5 so 4 mm²) but 2.5 on a tray.
    #[test]
    fn conduit_asks_for_more_than_open_air() {
        let c = pick(20.0, Pvc, C, Three, 30.0, 1).unwrap();
        let b2 = pick(20.0, Pvc, B2, Three, 30.0, 1).unwrap();
        assert!(b2 >= c);
    }

    #[test]
    fn a_load_no_standard_section_carries_has_no_answer() {
        assert_eq!(pick(900.0, Pvc, C, Three, 30.0, 1), None);
    }

    #[test]
    fn a_temperature_outside_the_table_has_no_answer() {
        assert_eq!(pick(10.0, Pvc, C, Three, 75.0, 1), None);
    }

    #[test]
    fn the_smallest_section_is_the_floor() {
        assert_eq!(pick(1.0, Pvc, C, Three, 30.0, 1), Some(1.5));
    }
}
