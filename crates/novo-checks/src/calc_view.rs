//! The calculation sheet: the numbers behind the calculation problems.
//!
//! [`calc_checks`](crate::calc_checks) turns the engines of [`crate::calc`]
//! into problems and says nothing when an input is missing. This module
//! reads the same project properties and returns the whole answer instead:
//! per protected circuit a [`CircuitReport`] (cable rating, voltage drop,
//! breaking capacity, short circuit, disconnection and protective conductor,
//! each with its value, limit and standard clause), the smallest passing
//! section when a circuit fails, a sized starter per motor, and the panel's
//! short-circuit rating. What is missing is named, never defaulted into a
//! pass.
//!
//! The ampacity tables are planning values until the user loads their
//! licensed copy ([`TableSet::disclosure`] says which are in use).

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, DeviceId, Endpoint, Netlist, PotentialKind, Project, SymbolInstance, SymbolRole, WireId,
};

use crate::Context;
use crate::calc::Insulation;
use crate::calc::cable::Method;
use crate::calc::circuit::Status;
use crate::calc::circuit::{
    CableData, CircuitDesign, CircuitReport, Device, evaluate, smallest_passing_section,
};
use crate::calc::curves::{Characteristic, McbCurve};
use crate::calc::drop::{DEFAULT_LIMIT_PERCENT, Supply};
use crate::calc::network::Network;
use crate::calc::sccr::{self, Component, DefaultTable, Kind, Panel, SccrResult};
use crate::calc::starter::{
    Catalog, Coordination, MotorSpec, NoProposal, Proposal, Route, Scheme, SizingInput,
    size_starter,
};
use crate::calc::tables::TableSet;
use crate::calc_checks::{
    AMBIENT_C, GROUPED_CIRCUITS, VOLTAGE_DROP_PCT, breaking_ka, device_number,
    installation_method_text, number, protective_section, supply_max_ka, supply_source,
    supply_voltage, wire_insulation, wire_length, wire_number, wire_section,
};
use crate::checks::protects_against_overload;
use crate::standards::keys;

/// The project and device property keys the calculations read, for the
/// screens that edit them.
pub mod inputs {
    pub use crate::calc_checks::{
        AC3_CURRENT_A, AMBIENT_C, BREAKING_CAPACITY_KA, GROUPED_CIRCUITS, INSTALL_METHOD,
        INSTANTANEOUS_TRIP_A, LENGTH_M, LET_THROUGH_I2T, LOAD_CURRENT_A, MAX_SCPD_A, SETTING_MAX_A,
        SETTING_MIN_A, SUPPLY_MIN_SHORT_CIRCUIT_KA, SUPPLY_NETWORK_SK_MVA_MAX,
        SUPPLY_NETWORK_SK_MVA_MIN, SUPPLY_SHORT_CIRCUIT_KA, SUPPLY_TRANSFORMER_KVA,
        SUPPLY_TRANSFORMER_PK_W, SUPPLY_UK_PERCENT, SUPPLY_VOLTAGE_V, TRIP_CURVE, TRIP_FACTOR,
        VOLTAGE_DROP_PCT,
    };
}

/// The standard clause each report row rests on, by row title.
pub fn clause(title: &str) -> &'static str {
    match title {
        "Overload" => "IEC 60364-4-43 §433.1",
        "Voltage drop" => "IEC 60364-5-52 Annex G",
        "Breaking capacity" => "IEC 60364-4-43 §434.5.1",
        "Short-circuit (maximum)" | "Short-circuit (minimum)" => "IEC 60364-4-43 §434.5.2",
        "Disconnection" => "IEC 60364-4-41 §411.4.4",
        "Protective conductor" => "IEC 60364-5-54 §543.1.2",
        _ => "",
    }
}

/// One protective device with the cable behind it, judged.
#[derive(Debug, Clone)]
pub struct CircuitEntry {
    pub device: DeviceId,
    pub tag: String,
    /// The wire the figures are for (the worst of those with enough data).
    pub wire: Option<WireId>,
    pub wire_label: String,
    /// How many wires behind the device had the data to be judged.
    pub judged_wires: usize,
    /// Conductors of the circuit that could not be judged, each with why. A
    /// circuit with any of these is not passing.
    pub unchecked: Vec<String>,
    /// Inputs that are missing or assumed, named by property key.
    pub missing: Vec<String>,
    /// `None` while an essential input is missing.
    pub report: Option<CircuitReport>,
    /// The smallest listed section that passes everything, when the circuit
    /// fails. `Some(None)` when no listed section does.
    pub smallest_section_mm2: Option<Option<f64>>,
    pub section_mm2: Option<f64>,
}

/// A motor's starter sized from its current.
#[derive(Debug, Clone)]
pub struct StarterEntry {
    pub motor: DeviceId,
    pub tag: String,
    pub missing: Vec<String>,
    /// Defaults used for the cable route, one line each.
    pub notes: Vec<String>,
    pub result: Option<Result<Proposal, NoProposal>>,
    /// The starting method, line current, voltage dip and torque; `None` while the supply or the
    /// motor size is missing.
    pub starting: Option<crate::motor_start::StartEntry>,
}

/// The panel's short-circuit current rating.
#[derive(Debug, Clone)]
pub struct PanelEntry {
    pub result: SccrResult,
    /// Components counted.
    pub components: usize,
    /// Available at the supply, kA.
    pub available_ka: Option<f64>,
    /// The rating the project marks on the panel, kA.
    pub marked_ka: Option<f64>,
    /// Whether the calculated rating covers the available current.
    pub fit: Option<bool>,
}

/// Everything the Calculations window shows.
#[derive(Debug, Clone)]
pub struct CalcSheet {
    /// One line about the supply, `None` when it is not stated.
    pub supply: Option<String>,
    pub voltage_v: f64,
    pub drop_limit_percent: f64,
    /// Project inputs that are missing, with the property key.
    pub missing: Vec<String>,
    pub circuits: Vec<CircuitEntry>,
    pub starters: Vec<StarterEntry>,
    pub panel: PanelEntry,
    /// Which ampacity tables the numbers were read from.
    pub tables: String,
    pub planning_values: bool,
}

impl CalcSheet {
    /// Circuits that cannot be calculated yet: an essential input is missing.
    /// Issues can still list a problem for them, found with planning values.
    pub fn needing_inputs(&self) -> usize {
        self.circuits.iter().filter(|c| c.report.is_none()).count()
    }

    /// Circuits with a failing row.
    pub fn failing(&self) -> usize {
        self.circuits
            .iter()
            .filter(|c| c.report.as_ref().is_some_and(|r| r.has_failure()))
            .count()
    }
}

/// What to size starters for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarterChoice {
    pub scheme: Scheme,
    pub coordination: Coordination,
}

impl Default for StarterChoice {
    fn default() -> Self {
        StarterChoice {
            scheme: Scheme::FuseContactorRelay,
            coordination: Coordination::Type1,
        }
    }
}

/// Builds the sheet for the project.
pub fn calc_sheet(
    project: &Project,
    netlist: &Netlist,
    starters: StarterChoice,
    tables: &TableSet,
) -> CalcSheet {
    let grouping = crate::wire_size::duct_grouping(project, netlist, tables);
    calc_sheet_with(project, netlist, starters, tables, &grouping)
}

pub(crate) fn calc_sheet_with(
    project: &Project,
    netlist: &Netlist,
    starters: StarterChoice,
    tables: &TableSet,
    grouping: &std::collections::BTreeMap<WireId, u32>,
) -> CalcSheet {
    let mut cx = Context::new(project);
    cx.grouping.clone_from(grouping);
    let props = &project.info().properties;
    let voltage = supply_voltage(project);
    let drop_limit = number(props, VOLTAGE_DROP_PCT)
        .filter(|l| *l > 0.0)
        .unwrap_or(DEFAULT_LIMIT_PERCENT);
    let source = supply_source(project);
    let network = source.clone().map(|s| Network::new(voltage, s));
    let mut missing = Vec::new();
    if network.is_none() {
        missing.push(
            "the supply's short-circuit current (kA), or the transformer's kVA and uk %".to_owned(),
        );
    }
    let supply = source.as_ref().and_then(|_| {
        let max = supply_max_ka(project)?;
        Some(format!(
            "{} V, {:.1} kA maximum prospective short-circuit current",
            crate::calc::num(voltage),
            max
        ))
    });

    let mut circuits = Vec::new();
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        circuits.push(circuit_entry(
            &cx,
            netlist,
            network.as_ref(),
            device,
            voltage,
            drop_limit,
            tables,
        ));
    }
    // The motors behind a drive, and the tag of the drive.
    let mut driven: BTreeMap<DeviceId, String> = BTreeMap::new();
    for symbol in project
        .symbols()
        .filter(|s| crate::calc_checks::is_frequency_converter(s))
    {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        if let Some(found) = crate::calc_drive::drive_circuit(
            &cx,
            netlist,
            network.as_ref(),
            device,
            voltage,
            drop_limit,
            tables,
        ) {
            let tag = project.device(device).map(|d| d.tag.to_string());
            for motor in found.motors {
                driven.insert(motor, tag.clone().unwrap_or_default());
            }
            circuits.push(found.entry);
        }
    }
    circuits.sort_by(|a, b| a.tag.cmp(&b.tag));
    pass_backed_up(project, netlist, &mut circuits);

    let study = source
        .is_some()
        .then(|| crate::protection::model::Study::read(project, netlist));
    let starters = motor_starters(
        &cx,
        study.as_ref(),
        network.as_ref(),
        voltage,
        starters,
        tables,
        &driven,
    );
    let panel = panel_entry(&cx, netlist);

    CalcSheet {
        supply,
        voltage_v: voltage,
        drop_limit_percent: drop_limit,
        missing,
        circuits,
        starters,
        panel,
        tables: tables.disclosure(),
        planning_values: !tables.fully_licensed(),
    }
}

/// A breaker too small on its own passes where the maker's back-up table covers it.
fn pass_backed_up(project: &Project, netlist: &Netlist, circuits: &mut [CircuitEntry]) {
    let mut covered = None;
    for entry in circuits {
        let Some(row) = entry.report.as_mut().and_then(|r| {
            r.rows
                .iter_mut()
                .find(|r| r.title == "Breaking capacity" && r.status == Status::Fail)
        }) else {
            continue;
        };
        let covered =
            covered.get_or_insert_with(|| crate::calc_checks::backed_up(project, netlist));
        if let Some(by) = covered.get(&entry.device) {
            row.status = Status::Pass;
            row.text = format!("{}; backed up by {by} (maker's table)", row.text);
        }
    }
}

/// The wires behind a device as a reader finds them on the drawing: `wire 47 or 48 behind
/// the device` (B7-41).
fn wires_behind(project: &Project, wires: &BTreeSet<WireId>) -> String {
    let numbers: BTreeSet<&str> = wires
        .iter()
        .filter_map(|w| project.wire(*w)?.number.as_deref())
        .filter(|n| !n.is_empty())
        .collect();
    let mut numbers: Vec<&str> = numbers.into_iter().collect();
    numbers.sort_by_key(|n| (n.parse::<u64>().unwrap_or(u64::MAX), *n));
    let more = numbers.len().saturating_sub(6);
    numbers.truncate(6);
    let list = match numbers.split_last() {
        None => return "a wire of this circuit".to_owned(),
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) if more == 0 => format!("{} or {last}", rest.join(", ")),
        Some(_) => format!("{} or {more} more", numbers.join(", ")),
    };
    format!("wire {list} of this circuit")
}

/// `wire 18 or 19`, or `a cable wire` where they carry no number.
fn wires_named(project: &Project, wires: &BTreeSet<WireId>) -> String {
    wires_behind(project, wires).replace(" of this circuit", "")
}

fn lands_on_motor(project: &Project, wire: &novo_core::Wire) -> bool {
    [wire.from, wire.to].iter().any(|end| {
        end.as_pin()
            .and_then(|p| project.symbol(p.symbol))
            .is_some_and(|s| s.symbol.0.contains("/motors/"))
    })
}

fn is_fuse(project: &Project, device: DeviceId, cx: &Context<'_>) -> bool {
    cx.by_device.get(&device).is_some_and(|symbols| {
        symbols.iter().any(|s| {
            let key = s.symbol.0.as_str();
            key.contains("/protection/")
                && key
                    .rsplit('/')
                    .next()
                    .is_some_and(|n| n.starts_with("fuse"))
        })
    }) && project.device(device).is_some()
}

fn is_overload_relay(device: DeviceId, cx: &Context<'_>) -> bool {
    cx.by_device.get(&device).is_some_and(|symbols| {
        symbols.iter().any(|s| {
            let name = s.symbol.0.rsplit('/').next().unwrap_or_default();
            name.starts_with("overload_relay")
        })
    })
}

fn circuit_entry(
    cx: &Context<'_>,
    netlist: &Netlist,
    network: Option<&Network>,
    device: DeviceId,
    voltage: f64,
    drop_limit: f64,
    tables: &TableSet,
) -> CircuitEntry {
    let project = cx.project;
    let tag = project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let mut missing = Vec::new();
    let rated = device_number(project, device, "rated_current_a").filter(|a| *a > 0.0);
    if rated.is_none() {
        missing.push("rated current of the device or its part".to_owned());
    }
    if network.is_none() {
        missing.push("the supply (project electrical inputs)".to_owned());
    }
    let mut entry = CircuitEntry {
        device,
        tag: tag.clone(),
        wire: None,
        wire_label: String::new(),
        judged_wires: 0,
        unchecked: Vec::new(),
        missing: Vec::new(),
        report: None,
        smallest_section_mm2: None,
        section_mm2: None,
    };
    let symbols: Vec<&SymbolInstance> = cx
        .by_device
        .get(&device)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let conductors =
        crate::circuit_walk::conductors(project, netlist, cx.pieces(netlist), device, &symbols);
    let wires: BTreeSet<WireId> = conductors.iter().map(|c| c.wire).collect();
    let any_section = wires
        .iter()
        .filter_map(|w| project.wire(*w))
        .any(|w| wire_section(project, w).is_some());
    let any_length = wires
        .iter()
        .filter_map(|w| project.wire(*w))
        .any(|w| wire_length(project, w).is_some());
    if wires.is_empty() {
        missing.push("a wire on the load side of the device".to_owned());
    } else {
        if !any_section {
            missing.push(format!(
                "cross-section of {}",
                wires_behind(project, &wires)
            ));
        }
        if !any_length {
            missing.push(format!("length of {}", wires_behind(project, &wires)));
        }
    }
    let (Some(rated), Some(network)) = (rated, network) else {
        entry.missing = missing;
        return entry;
    };

    let (trip, trip_assumed) = crate::calc_checks::device_trip(project, device);
    let characteristic = if is_fuse(project, device, cx) {
        Some(Characteristic::FuseGg { in_a: rated })
    } else {
        trip.and_then(McbCurve::from_trip)
            .map(|curve| Characteristic::Mcb { curve, in_a: rated })
    };
    let relay = is_overload_relay(device, cx);
    let icu = breaking_ka(project, device);
    if icu.is_none() && !relay {
        missing.push("breaking capacity (kA) of the device or its part".to_owned());
    }
    if characteristic.is_none() && trip.is_none() && !relay {
        missing.push("trip curve (B, C or D) of the device".to_owned());
    }
    let let_through = crate::calc_checks::device_let_through(project, device);
    let device_data = Device {
        id: None,
        rated_a: rated,
        characteristic,
        trip,
        icu_ka: icu,
        let_through_i2t: let_through.map(|(e, _)| e),
        let_through_source: let_through.map(|(_, s)| s).unwrap_or_default(),
    };

    // The wire with the most failures, then the thinnest, stands for the
    // circuit.
    let mut best: Option<(usize, f64, CircuitEntry)> = None;
    let mut judged = 0usize;
    let mut load_missing = false;
    let mut method_missing = false;
    let feeds = crate::feeding::Feeds::new(project, netlist);
    // The cables out to the loads: a cable core, or a wire that lands on a
    // motor. Without their lengths a drop or a smallest fault current worked
    // out on the panel wiring says nothing about the circuit.
    let unmeasured: BTreeSet<WireId> = conductors
        .iter()
        .filter_map(|c| project.wire(c.wire))
        .filter(|w| project.core_of_wire(w.id).is_some() || lands_on_motor(project, w))
        .filter(|w| wire_length(project, w).is_none())
        .filter(|w| {
            !netlist
                .net_of_wire(w)
                .and_then(|n| netlist.net(n).potential())
                .and_then(|p| project.potential(p))
                .is_some_and(|p| {
                    matches!(
                        p.kind,
                        PotentialKind::Neutral
                            | PotentialKind::ProtectiveEarth
                            | PotentialKind::Pen
                    )
                })
        })
        .map(|w| w.id)
        .collect();
    for conductor in &conductors {
        let Some(wire) = project.wire(conductor.wire) else {
            continue;
        };
        let potential = netlist
            .net_of_wire(wire)
            .and_then(|n| netlist.net(n).potential())
            .and_then(|p| project.potential(p));
        // Neutral, earth and other non-load potentials carry no load of
        // their own here (as in calc_checks): they are not judged.
        if potential.is_some_and(|p| {
            p.voltage.is_some_and(|v| v > 0.0)
                && !matches!(
                    p.kind,
                    PotentialKind::Line | PotentialKind::DcPositive | PotentialKind::Signal
                )
        }) {
            continue;
        }
        let (Some(length), Some(section)) =
            (wire_length(project, wire), wire_section(project, wire))
        else {
            let what = match (wire_section(project, wire), wire_length(project, wire)) {
                (None, None) => "no cross-section and no length",
                (None, _) => "no cross-section",
                _ => "no length",
            };
            entry.unchecked.push(format!("{}: {what}", wire_name(wire)));
            continue;
        };
        judged += 1;
        if conductor.relay_unset {
            entry.unchecked.push(format!(
                "{}: the overload relay on the way has no setting (Rated current)",
                wire_name(wire)
            ));
        }
        let mut notes = Vec::new();
        let (supply_kind, line_voltage) = match potential {
            Some(p) if p.voltage.is_some_and(|v| v > 0.0) => {
                let v = p.voltage.unwrap_or(voltage);
                if p.kind == PotentialKind::Line {
                    crate::feeding::line_drop_basis(&feeds, wire, v)
                } else {
                    (Supply::TwoWire, v)
                }
            }
            _ => {
                notes.push(format!(
                    "the net of the wire has no voltage: the supply's {} V, three-phase is assumed",
                    crate::calc::num(voltage)
                ));
                (Supply::ThreePhase, voltage)
            }
        };
        if trip_assumed {
            notes.push(format!(
                "motor protection breaker: it trips magnetically at {} x its setting (an estimate, a planning factor); add the property “trip factor” from the data sheet to replace it",
                crate::calc::num(crate::calc_checks::MOTOR_PROTECTOR_MAGNETIC_FACTOR)
            ));
        }
        // The circuit's own breaker, set below its rating.
        let set = crate::calc_checks::stated_setting_a(
            project,
            device,
            conductor.load_a.map(|a| a / conductor.share),
        );
        let load_a = conductor.load_a.unwrap_or_else(|| {
            load_missing = true;
            let most = set.unwrap_or(rated) * conductor.share;
            notes.push(format!(
                "load_current_a is not stated on the wire: the device rating {} A is used as the load, the most the device allows",
                crate::calc::num(most)
            ));
            most
        });
        if let Some(a) = set {
            notes.push(format!(
                "{tag} set to {} A: taken as its rating for the cable",
                crate::calc::num(a)
            ));
        }
        if let Some(note) = &conductor.note {
            notes.push(note.clone());
        }
        // What the device lets this conductor carry: an overload relay on the
        // way, and only the phase share of the line current in a star-delta.
        let overload_setting_a = {
            let device_limit = rated * conductor.share;
            let own = set.map(|s| (s * conductor.share).min(device_limit));
            conductor
                .relay_setting_a
                .map(|r| r.min(own.unwrap_or(device_limit)))
                .or(own)
                // A relay with no setting is taken to be set to the load.
                .or(conductor.relay_unset.then_some(load_a.min(device_limit)))
                .or((conductor.share < 1.0).then_some(device_limit))
        };
        let method = installation_method_text(project, wire)
            .or_else(|| {
                match project
                    .info()
                    .properties
                    .get(keys::DEFAULT_INSTALLATION_METHOD)
                {
                    Some(novo_core::Value::Text(t)) => Some(t.clone()),
                    _ => None,
                }
            })
            .as_deref()
            .and_then(Method::parse)
            .unwrap_or_else(|| {
                method_missing = true;
                notes.push(
                    "installation method is not stated: method C (clipped or on a tray) is assumed"
                        .to_owned(),
                );
                Method::C
            });
        let power_factor =
            wire_number(project, wire, "power_factor").filter(|pf| (0.1..=1.0).contains(pf));
        if power_factor.is_none() {
            notes.push("power factor 1 assumed for the voltage drop: exact for resistive loads; for inductive loads the real drop is larger on thick cables and smaller on thin ones (the reactive part is left out)".to_owned());
        }
        if number(&project.info().properties, VOLTAGE_DROP_PCT).is_none() {
            notes.push(format!(
                "voltage drop limit not stated: {DEFAULT_LIMIT_PERCENT} % assumed"
            ));
        }
        notes.push(
            "feeder impedance upstream of the device is not included: the supply is taken at the device"
                .to_owned(),
        );
        let pe = protective_section(project, wire);
        let design = CircuitDesign {
            name: tag.clone(),
            load_current_a: load_a,
            power_factor: power_factor.unwrap_or(1.0),
            supply: supply_kind,
            voltage: line_voltage,
            device: device_data.clone(),
            overload_setting_a,
            cable: CableData {
                section_mm2: section,
                insulation: wire_insulation(project, wire),
                method,
                ambient_c: wire_number(project, wire, AMBIENT_C).unwrap_or(30.0),
                grouped_circuits: wire_number(project, wire, GROUPED_CIRCUITS)
                    .or_else(|| cx.grouping.get(&wire.id).map(|n| f64::from(*n)))
                    .filter(|n| *n >= 1.0)
                    .map_or(1, |n| n as u32),
                length_m: length,
                parallel: 1,
                pe_mm2: pe,
            },
            drop_limit_percent: drop_limit,
            notes,
        };
        let mut report = evaluate(network, network.root(), &design, tables);
        if relay {
            // Only overload and voltage drop are questions for a relay.
            report.rows.retain(|r| {
                !matches!(
                    r.title,
                    "Breaking capacity"
                        | "Disconnection"
                        | "Short-circuit (maximum)"
                        | "Short-circuit (minimum)"
                )
            });
            report.assumptions.push(
                "an overload relay is no short-circuit or earth-fault protection: the fuse or breaker before it is judged for that".to_owned(),
            );
        }
        // A current the part cannot be set to is not a protection setting:
        // the overload check cannot pass on it.
        let unsettable = crate::checks::outside_setting_range(project, device);
        let section_would_help = report.has_failure();
        if let Some((stated, min, max)) = unsettable {
            for r in report.rows.iter_mut().filter(|r| r.title == "Overload") {
                r.status = crate::calc::circuit::Status::Fail;
                r.text = format!(
                    "the stated {} A is outside the {} to {} A this part can be set to: choose a part whose range holds it",
                    crate::calc::num(stated),
                    crate::calc::num(min),
                    crate::calc::num(max)
                );
            }
        }
        let failures = report.failures().count();
        if report
            .rows
            .iter()
            .any(|r| r.title == "Overload" && r.status == crate::calc::circuit::Status::Unknown)
        {
            entry.unchecked.push(format!(
                "{}: no rating for {} mm²",
                wire_name(wire),
                crate::calc::num(section)
            ));
        }
        // A thicker cable does not put a current inside the part's range.
        let smallest = section_would_help
            .then(|| smallest_passing_section(network, network.root(), &design, tables))
            .map(|r| r.map(|(s, _)| s));
        let candidate = CircuitEntry {
            wire: Some(wire.id),
            wire_label: wire_name(wire),
            report: Some(report),
            smallest_section_mm2: smallest,
            section_mm2: Some(section),
            ..entry.clone()
        };
        let better = best
            .as_ref()
            .is_none_or(|(f, s, _)| failures > *f || (failures == *f && section < *s));
        if better {
            best = Some((failures, section, candidate));
        }
    }
    if !unmeasured.is_empty() {
        let text = format!(
            "not checked, length missing: {}",
            wires_named(project, &unmeasured)
        );
        missing.push(format!(
            "length of {} to the load",
            wires_named(project, &unmeasured)
        ));
        if let Some(report) = best.as_mut().and_then(|(_, _, e)| e.report.as_mut()) {
            for row in &mut report.rows {
                // A failure on the wires that are measured stays a failure.
                if matches!(row.title, "Voltage drop" | "Short-circuit (minimum)")
                    && row.status != Status::Fail
                {
                    row.status = Status::Unknown;
                    row.value = None;
                    row.text.clone_from(&text);
                }
            }
        }
    }
    if load_missing {
        missing.push("load current on the wire (the device rating is used instead)".to_owned());
    }
    if method_missing {
        missing.push("installation method on the wire (method C is assumed)".to_owned());
    }
    // Wires of one potential share a number: one line says it (B7-713, PC2-178).
    let mut unchecked = std::mem::take(&mut entry.unchecked);
    let mut seen = std::collections::HashSet::new();
    unchecked.retain(|line| seen.insert(line.clone()));
    let mut out = best.map_or(entry, |(_, _, e)| e);
    out.judged_wires = judged;
    out.unchecked = unchecked;
    out.missing = missing;
    out
}

fn wire_name(wire: &novo_core::Wire) -> String {
    wire.number
        .as_deref()
        .filter(|n| !n.is_empty())
        .map_or_else(|| "unnumbered wire".to_owned(), |n| format!("wire {n}"))
}

fn motor_starters(
    cx: &Context<'_>,
    study: Option<&crate::protection::model::Study>,
    network: Option<&Network>,
    voltage: f64,
    choice: StarterChoice,
    tables: &TableSet,
    driven: &BTreeMap<DeviceId, String>,
) -> Vec<StarterEntry> {
    let project = cx.project;
    let catalog = Catalog::generic();
    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    let mut out = Vec::new();
    for symbol in project
        .symbols()
        .filter(|s| s.symbol.0.contains("/motors/"))
    {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !seen.insert(device) {
            continue;
        }
        let tag = project
            .device(device)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        // A drive starts its motor: a fuse, contactor and overload relay
        // have no place behind it.
        if let Some(drive) = driven.get(&device) {
            out.push(StarterEntry {
                motor: device,
                tag,
                missing: Vec::new(),
                notes: vec![format!(
                    "fed by the drive {drive}: no starter is proposed (the starting methods compare what would apply without it); its cable is judged under Circuits"
                )],
                result: None,
                // The comparison of methods stays: it is how one sees what the
                // drive saves over starting the motor without it.
                starting: crate::motor_start::motor_start(cx, study, device),
            });
            continue;
        }
        let mut missing = Vec::new();
        let mut notes = Vec::new();
        let current = crate::calc_checks::rating_a(project, device)
            .or_else(|| device_number(project, device, keys::FLC_A))
            .filter(|a| *a > 0.0);
        let power = device_number(project, device, "power_kw").filter(|p| *p > 0.0);
        if current.is_none() && power.is_none() {
            missing.push("rated current (nameplate) or power of the motor".to_owned());
        }
        // The longest stated wire to the motor stands for the route.
        let mut route_wire = None;
        for s in cx.by_device.get(&device).into_iter().flatten() {
            for index in 0..s.pins.len() {
                let Ok(index) = u16::try_from(index) else {
                    break;
                };
                for w in project.wires_at(Endpoint::pin(s.id, index)) {
                    let Some(wire) = project.wire(w) else {
                        continue;
                    };
                    if let Some(l) = wire_length(project, wire)
                        && route_wire
                            .as_ref()
                            .is_none_or(|(len, _): &(f64, WireId)| l > *len)
                    {
                        route_wire = Some((l, wire.id));
                    }
                }
            }
        }
        if route_wire.is_none() {
            missing.push("length of a wire to the motor".to_owned());
        }
        if network.is_none() {
            missing.push("supply (project electrical inputs)".to_owned());
        }
        let result = match (network, route_wire) {
            (Some(network), Some((length, wire))) if missing.is_empty() => {
                let motor = MotorSpec {
                    power_kw: power.unwrap_or(0.0),
                    voltage,
                    rated_current_a: current,
                    efficiency: None,
                    cos_phi: None,
                    start_time_s: None,
                };
                let wire = project.wire(wire);
                let method = wire
                    .and_then(|w| installation_method_text(project, w))
                    .or_else(|| {
                        match project
                            .info()
                            .properties
                            .get(keys::DEFAULT_INSTALLATION_METHOD)
                        {
                            Some(novo_core::Value::Text(t)) => Some(t.clone()),
                            _ => None,
                        }
                    })
                    .as_deref()
                    .and_then(Method::parse);
                if method.is_none() {
                    notes.push("installation method not stated: method C assumed".to_owned());
                }
                let ambient = wire.and_then(|w| wire_number(project, w, AMBIENT_C));
                if ambient.is_none() {
                    notes.push("ambient temperature not stated: 30 \u{b0}C assumed".to_owned());
                }
                let grouped = wire
                    .and_then(|w| wire_number(project, w, GROUPED_CIRCUITS))
                    .filter(|n| *n >= 1.0);
                if grouped.is_none() {
                    notes.push("grouped circuits not stated: 1 assumed".to_owned());
                }
                let route = Route {
                    length_m: length,
                    insulation: wire
                        .map(|w| wire_insulation(project, w))
                        .unwrap_or(Insulation::Pvc),
                    method: method.unwrap_or(Method::C),
                    ambient_c: ambient.unwrap_or(30.0),
                    grouped_circuits: grouped.map_or(1, |n| n as u32),
                };
                Some(size_starter(&SizingInput {
                    motor: &motor,
                    scheme: choice.scheme,
                    coordination: choice.coordination,
                    network,
                    at: network.root(),
                    catalog: &catalog,
                    tables,
                    pairs: None,
                    route,
                    name: &tag,
                }))
            }
            _ => None,
        };
        out.push(StarterEntry {
            motor: device,
            tag,
            missing,
            notes,
            result,
            starting: crate::motor_start::motor_start(cx, study, device),
        });
    }
    out.sort_by(|a, b| a.tag.cmp(&b.tag));
    out
}

/// The kind of power component a protective or switching symbol is.
fn sccr_kind(key: &str) -> Option<Kind> {
    let name = key.rsplit('/').next().unwrap_or_default();
    if key.contains("/protection/") {
        if name.starts_with("fuse") {
            Some(Kind::FuseHolder)
        } else if name.starts_with("overload_relay") {
            Some(Kind::OverloadRelay)
        } else if name.starts_with("motor_protection_breaker")
            || name.starts_with("motor_circuit_protector")
        {
            Some(Kind::MotorController)
        } else if name.starts_with("mcb") || name.starts_with("rcbo") {
            Some(Kind::CircuitBreaker)
        } else {
            None
        }
    } else if key.contains("/contactors/") && name.starts_with("main") {
        Some(Kind::MotorController)
    } else if key.contains("/switches/") && !name.starts_with("changeover") {
        Some(Kind::Switch)
    } else {
        None
    }
}

fn panel_entry(cx: &Context<'_>, netlist: &Netlist) -> PanelEntry {
    let project = cx.project;
    let nets = crate::standards::netclass::Nets::new(project, netlist);
    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    let mut feeder = Vec::new();
    for symbol in project.symbols() {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        let Some(kind) = sccr_kind(symbol.symbol.0.as_str()) else {
            continue;
        };
        // Only the power circuit counts, as in the Standards check: a control
        // fuse or a contactor on a control net is not part of the panel rating.
        let on_power = nets
            .live_nets_of(symbol)
            .iter()
            .any(|n| nets.circuit(*n) == crate::standards::netclass::Circuit::Power);
        if !on_power || !seen.insert(device) {
            continue;
        }
        let tag = project
            .device(device)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        // The marked rating, else a protective device's interrupting
        // rating: the order the Standards check and the Protection window use.
        let protector = matches!(kind, Kind::FuseHolder | Kind::CircuitBreaker)
            || (kind == Kind::MotorController && symbol.symbol.0.contains("/protection/"));
        let rating = device_number(project, device, keys::SCCR_KA)
            .or_else(|| protector.then(|| breaking_ka(project, device)).flatten());
        feeder.push(Component::new(&tag, kind, rating));
    }
    let components = feeder.len();
    let panel = Panel {
        feeder,
        branches: Vec::new(),
    };
    let result = sccr::panel_sccr(&panel, &DefaultTable::builtin());
    let available_ka = supply_max_ka(project);
    let fit = available_ka.and_then(|a| sccr::check_available(&result, a));
    PanelEntry {
        result,
        components,
        available_ka,
        marked_ka: number(&project.info().properties, keys::PANEL_SCCR_KA),
        fit,
    }
}

/// Marks to jump to for an entry: the device and its wire.
pub fn marks(entry: &CircuitEntry) -> Vec<AnyId> {
    let mut at = vec![AnyId::Device(entry.device)];
    at.extend(entry.wire.map(AnyId::Wire));
    at
}
