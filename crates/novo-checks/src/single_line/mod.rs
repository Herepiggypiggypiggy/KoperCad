//! The single-line diagram model: the power distribution of a project as a
//! tree from the supply to its loads, with the numbers on every branch.
//!
//! Nothing is drawn by hand. The tree is derived from what the schematic
//! already says:
//!
//! - The **supply** is the set of nets that define a potential (potential
//!   feeds, supply terminals). Its voltage and fault level are the project's
//!   `supply.*` inputs.
//! - A **protective or switching device** is a symbol with declared switched
//!   poles (`pass_through`): fuse, circuit breaker, disconnector, contactor,
//!   motor protection breaker. Its line side is the net nearer the supply,
//!   its load side the nets farther away. A device whose poles join one net
//!   (an overload relay drawn with bridges) sits *in line* on a run and is
//!   listed on the cable it is part of.
//! - A **load** is a motor, heater, generic consumer (`loads/load_*`), drive,
//!   soft starter, transformer or power supply. A drive, soft starter, transformer or power supply also feeds
//!   whatever is wired to its output (a motor behind a drive).
//! - A device is the child of the device whose load side shares its line-side
//!   net. A device with no such parent hangs on the supply.
//! - The **cable** between two boxes is the wires on the path between their
//!   pins in the netlist (through terminals, bridges and junctions): the
//!   cross-section, the length and the cable they belong to.
//!
//! # What is stated, calculated, proposed or assumed
//!
//! Every number carries an [`Origin`]. *Stated* is a property or cross-section
//! somebody entered. *Calculated* follows from stated inputs by a formula
//! (a motor current from its power, the sum of the currents below a device,
//! a voltage drop, a cable rating). *Proposed* is a cross-section the
//! Autopilot suggests for a wire that has none; it is not applied. *Assumed*
//! is a default the drawing does not state (power factor 1, installation
//! method C, 30 °C). Missing inputs stay missing and are named; nothing is
//! defaulted into a pass.
//!
//! The ampacity tables are planning values until the user loads their
//! licensed copy ([`TableSet::disclosure`]); the clause numbers in
//! [`crate::calc_view::clause`] are not verified against the standard text.
//!
//! The short-circuit current at each box is the stated supply fault level
//! through the cable impedance of every run on the way ([`Node::ik_ka`],
//! three-phase maximum, conductors at 20 °C); it is a ceiling where a run has
//! no data, absent past a converter, and a device whose rated breaking
//! capacity is below it fails.
//!
//! What it leaves out, and says so in [`SingleLine::notes`]: diversity (the
//! current of a distribution device is the arithmetic sum of what hangs on
//! it), the reactive part of the voltage drop when no power factor is
//! stated, impedance upstream of the first device, and single-phase
//! circuits whose only load is a symbol that is not a motor, heater, drive,
//! transformer or power supply.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use novo_core::{
    DeviceId, Endpoint, NetId, Netlist, PotentialId, PotentialKind, Project, SymbolId,
    SymbolInstance, SymbolRole, TerminalId, WireId, natural_cmp,
};

use crate::calc::Insulation;
use crate::calc::cable::{Circuit, Loaded, Method};
use crate::calc::circuit::Status;
use crate::calc::drop::{Run, Supply};
use crate::calc::motor::full_load_current;
use crate::calc::short_circuit::{Impedance, Source, cable_impedance, ik3_max};
use crate::calc::starter::{typical_cos_phi, typical_efficiency};
use crate::calc::tables::TableSet;
use crate::calc_checks::{
    AMBIENT_C, GROUPED_CIRCUITS, LOAD_CURRENT_A, TRIP_CURVE, breaking_ka, device_number,
    device_text, installation_method_text, number, supply_voltage, wire_insulation, wire_length,
    wire_number, wire_section,
};
use crate::calc_view::{self, StarterChoice};
use crate::standards::keys;
use crate::standards::netclass::{Circuit as NetCircuit, Nets};
use crate::standards::symbols::{Class, class_of};

mod collect;
mod link;
mod model;
mod route;

pub use model::*;

use collect::*;
use link::*;
use route::*;

/// A number the way the diagram prints it: no trailing zeros.
pub fn fmt(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        format!("{}", rounded.round())
    } else if (rounded * 10.0 - (rounded * 10.0).round()).abs() < 1e-9 {
        format!("{rounded:.1}")
    } else {
        format!("{rounded:.2}")
    }
}

// ---------------------------------------------------------------------------
// Public entry

/// The network the wire sizing and protection rules read: the diagram without the generic
/// consumers (`loads/load_*`), whose loads and currents the rules do not know.
pub fn single_line(
    project: &Project,
    netlist: &Netlist,
    tables: &TableSet,
    proposed: &BTreeMap<WireId, f64>,
) -> SingleLine {
    let grouping = crate::wire_size::duct_grouping(project, netlist, tables);
    single_line_with(project, netlist, tables, proposed, &grouping)
}

/// [`single_line`] with the circuits bunched with each wire already counted.
pub(crate) fn single_line_with(
    project: &Project,
    netlist: &Netlist,
    tables: &TableSet,
    proposed: &BTreeMap<WireId, f64>,
    grouping: &BTreeMap<WireId, u32>,
) -> SingleLine {
    build(
        project,
        netlist,
        tables,
        proposed,
        BTreeSet::new(),
        grouping,
    )
}

/// The diagram as the report shows it: every circuit, generic consumers included (PW-A-065).
pub fn single_line_diagram(
    project: &Project,
    netlist: &Netlist,
    tables: &TableSet,
    proposed: &BTreeMap<WireId, f64>,
) -> SingleLine {
    let grouping = crate::wire_size::duct_grouping(project, netlist, tables);
    let consumers = collect::consumer_reach(project, netlist);
    build(project, netlist, tables, proposed, consumers, &grouping)
}

/// Builds the single-line diagram of the project.
///
/// `proposed` maps wires without a cross-section to the Autopilot's proposal
/// (empty when there is none); those numbers are used and marked
/// [`Origin::Proposed`].
fn build(
    project: &Project,
    netlist: &Netlist,
    tables: &TableSet,
    proposed: &BTreeMap<WireId, f64>,
    consumers: BTreeSet<NetId>,
    grouping: &BTreeMap<WireId, u32>,
) -> SingleLine {
    let nets = Nets::new(project, netlist);
    let sheet =
        calc_view::calc_sheet_with(project, netlist, StarterChoice::default(), tables, grouping);
    let voltage = supply_voltage(project);
    let props = &project.info().properties;
    let drop_limit_stated = number(props, crate::calc_checks::VOLTAGE_DROP_PCT)
        .filter(|l| *l > 0.0)
        .is_some();
    let drop_limit = sheet.drop_limit_percent;
    let inputs = Inputs {
        project,
        netlist,
        tables,
        proposed,
        voltage,
        grouping,
    };
    let Collected {
        items,
        inline,
        unfed,
        signals_left_out,
    } = collect(project, netlist, &nets, &consumers);

    let mut notes = vec![
        "Currents above a distribution device are the arithmetic sum of the loads below it: no diversity or simultaneity factor is applied.".to_owned(),
        "The supply is taken at the first device; the impedance upstream of it is not included in the voltage drop.".to_owned(),
    ];
    if sheet.planning_values {
        notes.push(
            "Cable ratings use the built-in ampacity tables, which are planning values until the licensed tables are loaded."
                .to_owned(),
        );
    }
    let switched = crate::switched_potentials(project, netlist);
    let parent = parents(&items, netlist, &consumers, &switched);
    let tags: Vec<String> = items.iter().map(|i| tag_of(project, i.device)).collect();
    let order = tree_order(&items, &tags, &parent);

    let supply_ik = crate::calc_checks::supply_max_ka(project);
    let supply_ik_fig = supply_figure(project, supply_ik);
    let mut nodes = vec![supply_node(project, supply_ik_fig)];
    boxes(project, &items, (&order, &tags), &sheet, &mut nodes);

    // Runs.
    let node_item: HashMap<usize, usize> = order
        .iter()
        .enumerate()
        .map(|(n, (item, _))| (n + 1, *item))
        .collect();
    let (stated_on_wire, mut runs) = find_runs(&inputs, &items, &node_item, &nodes);

    // Currents, from the leaves up.
    let mut div = Diversity::default();
    branch_currents(
        &inputs,
        &items,
        &node_item,
        &mut nodes,
        (&runs, &stated_on_wire),
        &mut div,
    );
    supply_current(project, &mut nodes, &mut div);

    let pass = link_pass(
        &inputs,
        &mut nodes,
        &mut runs,
        &inline,
        (supply_ik, drop_limit),
    );
    let unfed_tags = closing_notes(
        &mut notes,
        project,
        &nodes,
        (&unfed, &signals_left_out),
        (div, pass),
    );
    SingleLine {
        nodes,
        voltage_v: voltage,
        supply_ik_ka: supply_ik_fig,
        drop_limit_percent: drop_limit,
        drop_limit_stated,
        supply_text: sheet.supply.clone(),
        notes,
        missing: sheet.missing.clone(),
        unfed: unfed_tags,
        tables: tables.disclosure(),
        planning_values: sheet.planning_values,
    }
}

/// Which device hangs on which: the neighbour closest to the supply that carries the net.
fn parents(
    items: &[Item],
    netlist: &Netlist,
    consumers: &BTreeSet<NetId>,
    switched: &std::collections::HashSet<PotentialId>,
) -> Vec<Option<usize>> {
    let by_load: Vec<(usize, &Item)> = items.iter().enumerate().collect();
    let mut parent: Vec<Option<usize>> = vec![None; items.len()];
    for (i, item) in &by_load {
        let mut best: Option<(u32, usize)> = None;
        for net in item.line.keys() {
            for (j, other) in &by_load {
                if j == i || !other.load.contains_key(net) {
                    continue;
                }
                let key = (other.line_dist, usize::MAX - *j);
                if best.is_none_or(|(d, jj)| key > (d, jj)) {
                    best = Some(key);
                }
            }
        }
        parent[*i] = best.map(|(_, inv)| usize::MAX - inv);
        // The same potential on two nets is the same conductor, drawn with potential symbols
        // instead of a wire: a board's breakers hang on their RCD this way (PW-A-065).
        // The same holds behind a main switch, for every circuit.
        let behind_switch = item.line.keys().any(|n| {
            netlist
                .net(*n)
                .potentials
                .iter()
                .any(|p| switched.contains(p))
        });
        if parent[*i].is_none()
            && (behind_switch || item.line.keys().any(|n| consumers.contains(n)))
        {
            parent[*i] = by_potential(items, netlist, *i);
        }
    }
    // No loops: a device that is its own ancestor hangs on the supply.
    for i in 0..items.len() {
        let mut at = parent[i];
        let mut steps = 0;
        while let Some(p) = at {
            if p == i || steps > items.len() {
                parent[i] = None;
                break;
            }
            at = parent[p];
            steps += 1;
        }
    }
    parent
}

/// The device whose output carries a potential that `items[i]` is fed with, when that device is
/// not fed with it itself.
fn by_potential(items: &[Item], netlist: &Netlist, i: usize) -> Option<usize> {
    let on = |nets: &BTreeMap<NetId, Vec<Endpoint>>| -> BTreeSet<PotentialId> {
        nets.keys()
            .flat_map(|n| netlist.net(*n).potentials.iter().copied())
            .collect()
    };
    let wanted = on(&items[i].line);
    items.iter().enumerate().position(|(j, other)| {
        j != i
            && on(&other.load)
                .intersection(&wanted)
                .any(|p| !on(&other.line).contains(p))
    })
}

/// Depth first from the supply, siblings by tag: (item, parent node) in node order.
fn tree_order(items: &[Item], tags: &[String], parent: &[Option<usize>]) -> Vec<(usize, usize)> {
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (i, p) in parent.iter().enumerate() {
        match p {
            Some(p) => kids[*p].push(i),
            None => roots.push(i),
        }
    }
    let sort = |v: &mut Vec<usize>| v.sort_by(|a, b| natural_cmp(&tags[*a], &tags[*b]));
    sort(&mut roots);
    for k in &mut kids {
        sort(k);
    }
    let mut order: Vec<(usize, usize)> = Vec::new(); // (item, parent node)
    {
        fn walk(
            item: usize,
            parent_node: usize,
            kids: &[Vec<usize>],
            order: &mut Vec<(usize, usize)>,
            next: &mut usize,
        ) {
            let id = *next;
            *next += 1;
            order.push((item, parent_node));
            for &k in &kids[item] {
                walk(k, id, kids, order, next);
            }
        }
        let mut next = 1;
        for &r in &roots {
            walk(r, 0, &kids, &mut order, &mut next);
        }
    }
    order
}

/// The supply's short-circuit current as a figure.
fn supply_figure(project: &Project, supply_ik: Option<f64>) -> Figure {
    let props = &project.info().properties;
    match supply_ik {
        Some(ik) => {
            let stated = number(props, crate::calc_checks::SUPPLY_SHORT_CIRCUIT_KA).is_some();
            Figure::new(
                ik,
                if stated {
                    Origin::Stated
                } else {
                    Origin::Calculated
                },
            )
        }
        None => Figure::MISSING,
    }
}

/// The box of the supply, node 0.
fn supply_node(project: &Project, supply_ik_fig: Figure) -> Node {
    Node {
        id: 0,
        kind: Kind::Supply,
        device: None,
        tag: if project.info().name.is_empty() {
            "Supply".to_owned()
        } else {
            format!("Supply {}", project.info().name)
        },
        description: String::new(),
        parent: None,
        children: Vec::new(),
        rated_a: Figure::MISSING,
        characteristic: None,
        breaking_ka: Figure::MISSING,
        power_kw: Figure::MISSING,
        current_a: Figure::MISSING,
        current_basis: String::new(),
        loads_without_current: 0,
        link: None,
        verdict: None,
        diversity: None,
        ik_ka: supply_ik_fig,
        ik_exact: true,
        icu_status: Status::Pass,
        depth: 0,
    }
}

/// The boxes, with the facts that need no neighbour, and their place in the tree.
fn boxes(
    project: &Project,
    items: &[Item],
    (order, tags): (&[(usize, usize)], &[String]),
    sheet: &calc_view::CalcSheet,
    nodes: &mut Vec<Node>,
) {
    let verdicts: HashMap<DeviceId, &calc_view::CircuitEntry> =
        sheet.circuits.iter().map(|c| (c.device, c)).collect();
    for (item_index, parent_node) in order {
        let item = &items[*item_index];
        let device = project.device(item.device);
        let id = nodes.len();
        let rated = crate::calc_checks::rating_a(project, item.device)
            .or_else(|| device_number(project, item.device, crate::calc_checks::SETTING_MAX_A))
            .or_else(|| device_number(project, item.device, keys::FLC_A))
            .or_else(|| {
                (item.kind == Kind::Contactor)
                    .then(|| device_number(project, item.device, crate::calc_checks::AC3_CURRENT_A))
                    .flatten()
            })
            .filter(|a| *a > 0.0);
        let power = device_number(project, item.device, "power_kw").filter(|p| *p > 0.0);
        let curve = device_text(project, item.device, TRIP_CURVE);
        let characteristic = match (curve, item.kind) {
            (Some(c), _) => Some((c, Origin::Stated)),
            (None, Kind::Fuse | Kind::FuseSwitch) => Some(("gG".to_owned(), Origin::Assumed)),
            _ => None,
        };
        let verdict = verdicts.get(&item.device).and_then(|entry| {
            let report = entry.report.as_ref()?;
            let fold = |skip_breaking: bool| {
                let mut status = Status::Pass;
                for row in report
                    .rows
                    .iter()
                    .filter(|r| !(skip_breaking && r.title == "Breaking capacity"))
                {
                    status = match (status, row.status) {
                        (Status::Fail, _) | (_, Status::Fail) => Status::Fail,
                        (Status::Warning, _) | (_, Status::Warning) => Status::Warning,
                        (Status::Unknown, _) | (_, Status::Unknown) => Status::Unknown,
                        _ => Status::Pass,
                    };
                }
                status
            };
            Some(Verdict {
                status: fold(false),
                status_without_breaking: fold(true),
                failing: report.failures().map(|r| r.title.to_owned()).collect(),
                breaking_row_failed: report
                    .rows
                    .iter()
                    .any(|r| r.title == "Breaking capacity" && r.status == Status::Fail),
                ik_max_ka: report.at_device.as_ref().map(|f| f.ik3_max_a / 1000.0),
                missing: entry.missing.clone(),
            })
        });
        nodes.push(Node {
            id,
            kind: item.kind,
            device: Some(item.device),
            tag: tags[*item_index].clone(),
            description: device.map(|d| d.description.clone()).unwrap_or_default(),
            parent: Some(*parent_node),
            children: Vec::new(),
            rated_a: rated.map_or(Figure::MISSING, Figure::stated),
            characteristic,
            breaking_ka: breaking_ka(project, item.device).map_or(Figure::MISSING, Figure::stated),
            power_kw: power.map_or(Figure::MISSING, Figure::stated),
            current_a: Figure::MISSING,
            current_basis: String::new(),
            loads_without_current: 0,
            link: None,
            verdict: if item.kind.is_protective() || item.kind == Kind::OverloadRelay {
                verdict
            } else {
                None
            },
            diversity: None,
            ik_ka: Figure::MISSING,
            ik_exact: false,
            icu_status: Status::Pass,
            depth: 0,
        });
    }
    for id in 1..nodes.len() {
        let p = nodes[id].parent.unwrap_or(0);
        nodes[id].depth = nodes[p].depth + 1;
        nodes[p].children.push(id);
    }
}

/// The run of every box: the best route from its parent, the wire currents stated on it.
fn find_runs(
    inputs: &Inputs,
    items: &[Item],
    node_item: &HashMap<usize, usize>,
    nodes: &[Node],
) -> (HashMap<usize, f64>, Runs) {
    let feeds = crate::feeding::Feeds::new(inputs.project, inputs.netlist);
    let (project, netlist) = (inputs.project, inputs.netlist);
    let mut stated_on_wire: HashMap<usize, f64> = HashMap::new();
    let mut runs: HashMap<usize, (Route, NetId, usize, RunFacts)> = HashMap::new();
    for id in 1..nodes.len() {
        let item = &items[node_item[&id]];
        let parent_id = nodes[id].parent.unwrap_or(0);
        let mut best: Option<(Route, NetId, f64)> = None;
        for (net, to) in &item.line {
            let from: Vec<Endpoint> = if parent_id == 0 {
                source_endpoints(project, netlist, *net)
            } else {
                let parent_item = &items[node_item[&parent_id]];
                match parent_item.load.get(net) {
                    Some(ends) => ends.clone(),
                    // Fed through a potential symbol: the run starts at it. A parent joined
                    // by another net already gives the run.
                    None if !item.line.keys().any(|n| parent_item.load.contains_key(n)) => {
                        source_endpoints(project, netlist, *net)
                    }
                    None => continue,
                }
            };
            let r = route(project, netlist, *net, &from, to);
            let rank: f64 = r.wires.len() as f64
                + r.wires
                    .iter()
                    .filter_map(|w| project.wire(*w))
                    .map(|w| 1.0 / (1.0 + wire_section(project, w).unwrap_or(0.0)))
                    .sum::<f64>();
            if best.as_ref().is_none_or(|(_, _, old)| rank > *old) {
                best = Some((r, *net, rank));
            }
        }
        let poles = item.line.len();
        if let Some((r, net, _)) = best {
            for w in &r.wires {
                if let Some(wire) = project.wire(*w)
                    && let Some(i) = wire_number(project, wire, LOAD_CURRENT_A).filter(|a| *a > 0.0)
                {
                    stated_on_wire
                        .entry(id)
                        .and_modify(|old| *old = old.max(i))
                        .or_insert(i);
                }
            }
            let lines = r
                .wires
                .iter()
                // The wire nearest the box says most about its circuit.
                .rev()
                .filter_map(|w| project.wire(*w))
                .find_map(|w| feeds.lines(w));
            let facts = run_facts(inputs, net, lines.unwrap_or(poles));
            runs.insert(id, (r, net, poles, facts));
        }
    }
    (stated_on_wire, runs)
}

/// What the diversity factors did.
#[derive(Default)]
struct Diversity {
    applied: Vec<(String, f64)>,
    unused: Vec<String>,
    invalid: Vec<String>,
}

/// Currents, from the leaves up: stated on the wire, the load's own, or the sum of what hangs below.
fn branch_currents(
    inputs: &Inputs,
    items: &[Item],
    node_item: &HashMap<usize, usize>,
    nodes: &mut [Node],
    (runs, stated_on_wire): (&Runs, &HashMap<usize, f64>),
    div: &mut Diversity,
) {
    let (project, voltage) = (inputs.project, inputs.voltage);
    let mut order_up: Vec<usize> = (1..nodes.len()).collect();
    order_up.sort_by_key(|n| std::cmp::Reverse(nodes[*n].depth));
    for &id in &order_up {
        let item = &items[node_item[&id]];
        let facts_voltage = runs
            .get(&id)
            .and_then(|r| r.3.voltage.value)
            .unwrap_or(voltage);
        let three_phase = runs.get(&id).is_none_or(|r| r.3.three_phase);
        let kids: Vec<usize> = nodes[id].children.clone();
        let raw_factor = device_number(project, item.device, DIVERSITY_FACTOR);
        let factor = match diversity(raw_factor) {
            Ok(f) => f,
            Err(()) => {
                div.invalid.push(format!(
                    "the factor at {} is {}",
                    nodes[id].tag,
                    raw_factor.map_or_else(|| "not a number".to_owned(), fmt)
                ));
                None
            }
        };
        let (own, basis): (Figure, String) = if let Some(a) = stated_on_wire.get(&id) {
            (
                Figure::stated(*a),
                "load_current_a stated on the wire".to_owned(),
            )
        } else if item.kind.is_load()
            && let Some(a) = nodes[id].rated_a.value
        {
            (Figure::stated(a), "rated current of the load".to_owned())
        } else if item.kind.is_load()
            && let Some(p) = nodes[id].power_kw.value
        {
            let current = if item.kind == Kind::Motor && three_phase {
                full_load_current(p, facts_voltage, typical_efficiency(p), typical_cos_phi(p))
            } else if item.kind == Kind::Motor {
                // One phase: the same typical efficiency and power factor.
                let (eta, cos) = (typical_efficiency(p), typical_cos_phi(p));
                (facts_voltage > 0.0 && eta > 0.0 && cos > 0.0)
                    .then_some(p * 1000.0 / (facts_voltage * eta * cos))
            } else if three_phase {
                Some(p * 1000.0 / (3.0_f64.sqrt() * facts_voltage))
            } else {
                Some(p * 1000.0 / facts_voltage)
            };
            match current {
                Some(a) if item.kind == Kind::Motor => (
                    Figure::calculated(a),
                    format!(
                        "calculated from {} kW with typical efficiency and power factor (replace with the nameplate current)",
                        fmt(p)
                    ),
                ),
                Some(a) => (
                    Figure::calculated(a),
                    format!("calculated from {} kW at power factor 1", fmt(p)),
                ),
                None => (Figure::MISSING, String::new()),
            }
        } else {
            (Figure::MISSING, String::new())
        };
        if !own.is_missing() {
            if factor.is_some() {
                div.unused.push(nodes[id].tag.clone());
            }
            nodes[id].current_a = own;
            nodes[id].current_basis = basis;
            nodes[id].loads_without_current = 0;
            continue;
        }
        // The sum of what hangs below.
        let mut sum = 0.0;
        let mut counted = 0;
        let mut without = 0;
        // Behind a transformer or power supply the branches carry another
        // voltage: their power is carried to the input side, never their
        // amperes added.
        let converter = matches!(item.kind, Kind::Transformer | Kind::PowerSupply);
        let phases = |three: bool| if three { 3.0_f64.sqrt() } else { 1.0 };
        for k in &kids {
            let below = if converter {
                let out = runs.get(k).map(|r| &r.3);
                match (nodes[*k].current_a.value, out) {
                    (Some(a), Some(f))
                        if matches!(f.voltage.origin, Origin::Stated | Origin::Calculated)
                            && f.voltage.value.is_some_and(|v| v > 0.0)
                            && facts_voltage > 0.0 =>
                    {
                        let v_out = f.voltage.value.unwrap_or(0.0);
                        Some(
                            a * v_out * phases(f.three_phase)
                                / (facts_voltage * phases(three_phase)),
                        )
                    }
                    _ => None,
                }
            } else {
                nodes[*k].current_a.value
            };
            match below {
                Some(a) => {
                    sum += a;
                    counted += 1;
                }
                None => {
                    without += nodes[*k].loads_without_current.max(1);
                }
            }
            if nodes[*k].current_a.value.is_some() {
                without += nodes[*k].loads_without_current;
            }
        }
        if counted > 0 {
            if let Some(f) = factor {
                sum *= f;
                nodes[id].diversity = Some(f);
                div.applied.push((nodes[id].tag.clone(), f));
            }
            nodes[id].current_a = Figure::calculated(sum);
            nodes[id].current_basis = format!(
                "{} {} branch{} below{}{}",
                if converter {
                    "output power of"
                } else {
                    "sum of"
                },
                counted,
                if counted == 1 { "" } else { "es" },
                if converter {
                    " carried to the input voltage, no losses"
                } else {
                    ""
                },
                match factor {
                    Some(f) => format!(" × {} diversity", fmt(f)),
                    None => ", no diversity".to_owned(),
                },
            );
        } else if item.kind.is_load() {
            nodes[id].loads_without_current = 1;
        } else {
            nodes[id].loads_without_current = without;
        }
        if counted == 0 && factor.is_some() {
            div.unused.push(nodes[id].tag.clone());
        }
        if counted > 0 {
            nodes[id].loads_without_current = without;
        }
    }
}

/// The supply carries the sum of its branches.
fn supply_current(project: &Project, nodes: &mut [Node], div: &mut Diversity) {
    let props = &project.info().properties;
    {
        let mut sum = 0.0;
        let mut counted = 0;
        let mut without = 0;
        for k in nodes[0].children.clone() {
            match nodes[k].current_a.value {
                Some(a) => {
                    sum += a;
                    counted += 1;
                    without += nodes[k].loads_without_current;
                }
                None => without += nodes[k].loads_without_current.max(1),
            }
        }
        let raw_supply = number(props, SUPPLY_DIVERSITY_FACTOR);
        let supply_factor = match diversity(raw_supply) {
            Ok(f) => f,
            Err(()) => {
                div.invalid.push(format!(
                    "the factor at the supply is {}",
                    raw_supply.map_or_else(|| "not a number".to_owned(), fmt)
                ));
                None
            }
        };
        if counted > 0 {
            let basis = match supply_factor {
                Some(f) => {
                    sum *= f;
                    nodes[0].diversity = Some(f);
                    div.applied.push(("the supply".to_owned(), f));
                    format!("sum of the branches × {} diversity", fmt(f))
                }
                None => "sum of the branches, no diversity".to_owned(),
            };
            nodes[0].current_a = Figure::calculated(sum);
            nodes[0].current_basis = basis;
        } else if supply_factor.is_some() {
            div.unused.push("the supply".to_owned());
        }
        nodes[0].loads_without_current = without;
    }
}

/// What the top-down pass over the links counted for the notes.
struct LinkPass {
    phase_voltage_used: bool,
    restarted: Vec<String>,
    ik_through_converter: bool,
    breaking_judged_along_run: bool,
}

/// Links, top down, so the cumulative drop and the protector are known.
fn link_pass(
    inputs: &Inputs,
    nodes: &mut [Node],
    runs: &mut Runs,
    inline: &HashMap<SymbolId, (DeviceId, Kind)>,
    (supply_ik, drop_limit): (Option<f64>, f64),
) -> LinkPass {
    let (project, voltage) = (inputs.project, inputs.voltage);
    let mut phase_voltage_used = false;
    let mut order_down: Vec<usize> = (1..nodes.len()).collect();
    order_down.sort_by_key(|n| nodes[*n].depth);
    let mut protector_above: HashMap<usize, Option<(String, f64)>> = HashMap::new();
    let mut restarted: Vec<String> = Vec::new();
    protector_above.insert(0, None);
    // The cable impedance from the supply to each box, and whether every run
    // on the way is complete. `None` past a converter or without a source.
    let source = supply_ik.and_then(|ik| Source::from_ik(ik, voltage));
    let mut ik_state: HashMap<usize, Option<(Impedance, bool)>> = HashMap::new();
    ik_state.insert(0, source.map(|_| (Impedance::default(), true)));
    let mut ik_through_converter = false;
    let mut breaking_judged_along_run = false;
    for &id in &order_down {
        let parent_id = nodes[id].parent.unwrap_or(0);
        let above = protector_above.get(&parent_id).cloned().flatten();
        let own = if nodes[id].kind.is_protective() {
            nodes[id]
                .rated_a
                .value
                .map(|a| (nodes[id].tag.clone(), a))
                .or(above.clone())
        } else {
            above.clone()
        };
        protector_above.insert(id, own);
        let parent_is_converter =
            matches!(nodes[parent_id].kind, Kind::Transformer | Kind::PowerSupply);
        if parent_is_converter && nodes[parent_id].ik_ka.value.is_some() {
            ik_through_converter = true;
        }
        let parent_ik = if parent_is_converter {
            None
        } else {
            ik_state.get(&parent_id).copied().flatten()
        };
        let Some((route, _net, poles, facts)) = runs.remove(&id) else {
            // No run to add the impedance of: what is below can only be a ceiling.
            ik_state.insert(id, parent_ik.map(|(z, _)| (z, false)));
            continue;
        };
        phase_voltage_used |= facts.phase_to_neutral;
        let inline_tags: Vec<String> = route
            .via
            .iter()
            .filter_map(|s| inline.get(s))
            .map(|(d, k)| format!("{} {}", tag_of(project, *d), k.label().to_lowercase()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut link = build_link(
            inputs,
            RunInput {
                route,
                current: nodes[id].current_a,
                facts,
                poles,
                protector: above,
                inline: inline_tags,
            },
        );
        let mut above_link = nodes[parent_id].link.as_ref();
        let mut up = nodes[parent_id].parent;
        while above_link.is_none()
            && let Some(u) = up
        {
            above_link = nodes[u].link.as_ref();
            up = nodes[u].parent;
        }
        // The drop is counted again from the output of a transformer or
        // power supply: percentages of two voltages are not added.
        let from_converter = matches!(nodes[parent_id].kind, Kind::Transformer | Kind::PowerSupply);
        if from_converter {
            above_link = None;
            if let Some(d) = nodes[parent_id].device {
                restarted.push(tag_of(project, d));
            }
        }
        let parent_total = above_link
            .and_then(|l| l.drop_total_percent.value)
            .unwrap_or(0.0);
        link.total_complete = link.complete && above_link.is_none_or(|l| l.total_complete);
        link.drop_total_percent = match link.drop_percent.value {
            Some(d) => Figure::calculated(parent_total + d),
            None if parent_total > 0.0 => Figure::calculated(parent_total),
            None => Figure::MISSING,
        };
        if link.drop_pf_assumed
            || above_link.is_some_and(|l| l.drop_total_percent.origin == Origin::Assumed)
        {
            link.drop_total_percent.origin = Origin::Assumed;
        }
        if let Some(total) = link.drop_total_percent.value
            && total > drop_limit
        {
            link.status = Status::Fail;
            link.fail_codes.push("ΔU > limit");
            link.reasons.push(format!(
                "voltage drop {} % from {} is above the limit {} %",
                fmt(total),
                if from_converter {
                    "the converter output"
                } else {
                    "the supply"
                },
                fmt(drop_limit)
            ));
        }
        let state = match (source, parent_ik) {
            (Some(_), Some((mut z, mut exact))) if link.three_phase => {
                exact &= link.complete && link.traced;
                for seg in &link.segments {
                    match (seg.section_mm2.value, seg.length_m.value) {
                        (Some(sec), Some(len)) => match cable_impedance(sec, len, 20.0) {
                            Some(c) => z = z + c,
                            None => exact = false,
                        },
                        _ => exact = false,
                    }
                }
                Some((z, exact))
            }
            _ => None,
        };
        ik_state.insert(id, state);
        if let (Some(src), Some((z, exact))) = (source, state) {
            let ik = ik3_max(&src, &[z]) / 1000.0;
            nodes[id].ik_ka = Figure::calculated(ik);
            nodes[id].ik_exact = exact;
            if let Some(v) = nodes[id].verdict.as_mut()
                && v.breaking_row_failed
            {
                v.status = v.status_without_breaking;
                v.failing.retain(|t| t != "Breaking capacity");
                breaking_judged_along_run = true;
            }
            if let Some(icu) = nodes[id].breaking_ka.value
                && nodes[id].kind.is_protective()
                && ik > icu
            {
                nodes[id].icu_status = if exact { Status::Fail } else { Status::Warning };
            }
        }
        nodes[id].link = Some(link);
    }
    LinkPass {
        phase_voltage_used,
        restarted,
        ik_through_converter,
        breaking_judged_along_run,
    }
}

/// The notes under the diagram. Returns the tags of the devices with no supply.
fn closing_notes(
    notes: &mut Vec<String>,
    project: &Project,
    nodes: &[Node],
    (unfed, signals_left_out): (&BTreeSet<DeviceId>, &BTreeSet<DeviceId>),
    (div, pass): (Diversity, LinkPass),
) -> Vec<String> {
    let Diversity {
        applied: diversity_applied,
        unused: diversity_unused,
        invalid: diversity_invalid,
    } = div;
    let LinkPass {
        phase_voltage_used,
        mut restarted,
        ik_through_converter,
        breaking_judged_along_run,
    } = pass;
    let mut unfed_tags: Vec<String> = unfed
        .iter()
        .map(|d| tag_of(project, *d))
        .filter(|t| !t.is_empty())
        .collect();
    unfed_tags.sort_by(|a, b| natural_cmp(a, b));
    let mut left_out: Vec<String> = signals_left_out
        .iter()
        .map(|d| tag_of(project, *d))
        .filter(|t| !t.is_empty())
        .collect();
    left_out.sort_by(|a, b| natural_cmp(a, b));
    if !left_out.is_empty() {
        let shown = left_out.len().min(4);
        notes.push(format!(
            "Not drawn, lamps and sounders on control circuits (no mains voltage stated on their net): {}{}.",
            left_out[..shown].join(", "),
            if left_out.len() > shown {
                format!(" and {} more", left_out.len() - shown)
            } else {
                String::new()
            }
        ));
    }
    if nodes.iter().skip(1).any(|n| n.kind.is_signal()) {
        notes.push(
            "Lamps and sounders are drawn from their stated power or current; contactor and relay coils on the same feeder are not counted in its current."
                .to_owned(),
        );
    }
    if phase_voltage_used {
        notes.push(
            "A load on one line conductor is taken phase to neutral, the line voltage (stated, or the project's) divided by √3 (400 V gives 231 V); a load between two lines keeps the line voltage."
                .to_owned(),
        );
    }
    if !unfed_tags.is_empty() {
        notes.push(format!(
            "Not on the diagram, no supply reaches their power poles: {}.",
            unfed_tags.join(", ")
        ));
    }
    if !diversity_applied.is_empty() {
        notes[0] = format!(
            "Currents above a distribution device are the arithmetic sum of the loads below it, times the diversity factor of its own level where one is stated ({}); factors on several levels multiply, and everywhere else no diversity or simultaneity factor is applied.",
            diversity_applied
                .iter()
                .map(|(tag, f)| format!("{tag} {}", fmt(*f)))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if !diversity_unused.is_empty() {
        notes.push(format!(
            "A diversity factor is stated but not used at {}: its current is stated or nothing with a current hangs below it.",
            diversity_unused.join(", ")
        ));
    }
    if !diversity_invalid.is_empty() {
        notes.push(format!(
            "Ignored, no factor applied: {}; a diversity factor must be a number from 0.1 to 1.",
            diversity_invalid.join(", ")
        ));
    }
    restarted.sort_by(|a, b| natural_cmp(a, b));
    restarted.dedup();
    if !restarted.is_empty() {
        notes.push(format!(
            "ΔU Σ is counted again from the output of {}: percentages of two voltages are not added.",
            restarted.join(", ")
        ));
    }
    if breaking_judged_along_run {
        notes.push(
            "Icu is checked against Ik along the run, which the cable impedance lowers; the Calculations window compares with the supply fault level alone, so it can fail a device that passes here."
                .to_owned(),
        );
    }
    if ik_through_converter {
        notes.push(
            "Short-circuit current is not carried through a transformer or power supply: boxes behind one show no Ik."
                .to_owned(),
        );
    }
    if nodes.iter().skip(1).any(|n| n.ik_ka.value.is_some()) {
        notes.push(
            "Ik is the three-phase maximum (IEC 60909-0, low-voltage simplification): the stated supply fault level through the cable impedance of each run, conductors at 20 °C; motor contribution and busbar impedance are left out, so the real maximum can be higher."
                .to_owned(),
        );
    }
    if nodes
        .iter()
        .skip(1)
        .any(|n| n.ik_ka.value.is_some() && !n.ik_exact)
    {
        notes.push(
            "Ik is a ceiling (shown as ≤) where a run above has no length or cross-section: its cable impedance is left out."
                .to_owned(),
        );
    }
    let links = || nodes.iter().filter_map(|n| n.link.as_ref());
    let mut assumed: Vec<&'static str> = links()
        .flat_map(|l| l.iz_defaults.iter().copied())
        .collect();
    assumed.sort_unstable();
    assumed.dedup();
    if !assumed.is_empty() {
        notes.push(
            "Iz assumes installation method C, 30 °C and one circuit where the wire does not state them (marked ?)."
                .to_owned(),
        );
    }
    if links().any(|l| l.drop_pf_assumed) {
        notes.push(
            "ΔU is calculated at power factor 1 where none is stated (marked ?); inductive loads drop more."
                .to_owned(),
        );
    }
    unfed_tags
}

/// The runs found for the boxes: route, net, poles and facts.
type Runs = HashMap<usize, (Route, NetId, usize, RunFacts)>;

/// The pins and wire ends that define the potentials of a net.
fn source_endpoints(project: &Project, netlist: &Netlist, net: NetId) -> Vec<Endpoint> {
    use novo_core::AnyId;
    let net = netlist.net(net);
    let mut out: Vec<Endpoint> = Vec::new();
    for source in &net.sources {
        match source.by {
            AnyId::Symbol(s) => {
                out.extend(
                    net.endpoints
                        .iter()
                        .copied()
                        .filter(|e| matches!(e, Endpoint::Pin { symbol, .. } if *symbol == s)),
                );
            }
            AnyId::Wire(w) => {
                if let Some(wire) = project.wire(w) {
                    out.extend([wire.from, wire.to]);
                }
            }
            AnyId::Terminal(t) => {
                out.extend(net.endpoints.iter().copied().filter(|e| {
                    matches!(e, Endpoint::Pin { symbol, pin }
                        if project.symbol(*symbol).and_then(|s| s.terminal_of_pin(*pin)) == Some(t))
                }));
            }
            _ => {}
        }
    }
    out.retain(|e| net.endpoints.contains(e));
    out.sort();
    out.dedup();
    out
}
