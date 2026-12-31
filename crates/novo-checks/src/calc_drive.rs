//! The cable on the output of a frequency converter, judged as a circuit of
//! its own. The breaker before the drive protects the supply side only.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{DeviceId, Netlist, SymbolId, SymbolInstance, SymbolRole};

use crate::Context;
use crate::calc::cable::Method;
use crate::calc::circuit::{
    CableData, CircuitDesign, CircuitReport, Device, Row, Status, evaluate,
};
use crate::calc::drop::Supply;
use crate::calc::network::Network;
use crate::calc::tables::TableSet;
use crate::calc::{Rule, num};
use crate::calc_checks::{
    AMBIENT_C, GROUPED_CIRCUITS, device_number, installation_method_text, protective_section,
    wire_insulation, wire_length, wire_number, wire_section,
};
use crate::calc_view::CircuitEntry;
use crate::protection::earth_fault::{line_pin, load_pins};
use crate::standards::keys;

const RATED_CURRENT_A: &str = "rated_current_a";

/// The motors only a drive can start, with the drive's tag. A motor that a fuse
/// or breaker also reaches without the drive (a bypass contactor or a soft
/// starter beside it) is not one of them.
pub(crate) fn drive_fed_motors(cx: &Context<'_>, netlist: &Netlist) -> BTreeMap<DeviceId, String> {
    let project = cx.project;
    let symbols_of = |device: DeviceId| -> Vec<&SymbolInstance> {
        cx.by_device
            .get(&device)
            .into_iter()
            .flatten()
            .copied()
            .collect()
    };
    let drives: BTreeSet<DeviceId> = project
        .symbols()
        .filter(|s| crate::calc_checks::is_frequency_converter(s))
        .filter_map(device_of)
        .collect();
    let mut fed = BTreeMap::new();
    if drives.is_empty() {
        return fed;
    }
    // The pins the drives' output wiring reaches.
    let mut reached: BTreeMap<(SymbolId, u16), String> = BTreeMap::new();
    for &drive in &drives {
        let tag = project
            .device(drive)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        for c in crate::circuit_walk::drive_output_conductors(
            project,
            netlist,
            cx.pieces(netlist),
            drive,
            &symbols_of(drive),
        ) {
            let Some(wire) = project.wire(c.wire) else {
                continue;
            };
            for pin in [wire.from, wire.to].into_iter().filter_map(|e| e.as_pin()) {
                reached.insert((pin.symbol, pin.pin), tag.clone());
                if let Some(motor) = project.symbol(pin.symbol).and_then(motor_of) {
                    fed.insert(motor, tag.clone());
                }
            }
        }
    }
    // A protective device reached at its line side stands behind a drive, and
    // its motors with it. Any other one feeds its motors without the drive.
    let mut behind = Vec::new();
    let mut beside = BTreeSet::new();
    for symbol in project
        .symbols()
        .filter(|s| crate::circuit_walk::breaks_short_circuits(s))
    {
        let Some(device) = device_of(symbol) else {
            continue;
        };
        let load: BTreeSet<u16> = load_pins(symbol).collect();
        let drive_tag = symbols_of(device).iter().find_map(|s| {
            reached
                .iter()
                .find(|((id, pin), _)| *id == s.id && !load.contains(pin) && line_pin(s, *pin))
                .map(|(_, tag)| tag.clone())
        });
        let motors = crate::circuit_walk::conductors(
            project,
            netlist,
            cx.pieces(netlist),
            device,
            &symbols_of(device),
        )
        .into_iter()
        .filter_map(|c| project.wire(c.wire))
        .flat_map(|w| [w.from, w.to])
        .filter_map(|e| project.symbol(e.as_pin()?.symbol).and_then(motor_of))
        .collect::<BTreeSet<_>>();
        match drive_tag {
            Some(tag) => behind.extend(motors.into_iter().map(|m| (m, tag.clone()))),
            None => beside.extend(motors),
        }
    }
    fed.extend(behind);
    fed.retain(|motor, _| !beside.contains(motor));
    fed
}

fn device_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    match symbol.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

fn motor_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    device_of(symbol).filter(|_| symbol.symbol.0.contains("/motors/"))
}

/// The circuit of one drive's output cable.
///
/// `None` when nothing is wired to the drive's motor terminals.
#[allow(clippy::too_many_lines)]
pub(crate) fn drive_circuit(
    cx: &Context<'_>,
    netlist: &Netlist,
    network: Option<&Network>,
    drive: DeviceId,
    voltage: f64,
    drop_limit: f64,
    tables: &TableSet,
) -> Option<CircuitEntry> {
    let project = cx.project;
    let symbols: Vec<&SymbolInstance> = cx
        .by_device
        .get(&drive)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let conductors = crate::circuit_walk::drive_output_conductors(
        project,
        netlist,
        cx.pieces(netlist),
        drive,
        &symbols,
    );
    if conductors.is_empty() {
        return None;
    }
    let tag = project.device(drive)?.tag.to_string();
    let rated = device_number(project, drive, RATED_CURRENT_A).filter(|a| *a > 0.0);
    let mut entry = CircuitEntry {
        device: drive,
        tag: format!("{tag} motor output"),
        wire: None,
        wire_label: String::new(),
        judged_wires: 0,
        unchecked: Vec::new(),
        missing: Vec::new(),
        report: None,
        smallest_section_mm2: None,
        decided_by: None,
        section_mm2: None,
        design: None,
    };
    if rated.is_none() {
        entry
            .missing
            .push("output current of the drive (rated current of the device or its part)".into());
    }
    if network.is_none() {
        entry
            .missing
            .push("the supply (project electrical inputs)".into());
    }
    let Some(network) = network else {
        return Some(entry);
    };
    // Most failures, then the thinnest section, stands for the circuit.
    let mut worst: Option<(usize, f64)> = None;
    let mut no_section = false;
    let mut no_length = false;
    for conductor in &conductors {
        let Some(wire) = project.wire(conductor.wire) else {
            continue;
        };
        let name = wire
            .number
            .as_ref()
            .filter(|n| !n.is_empty())
            .map_or_else(|| "a cable wire".to_owned(), |n| format!("wire {n}"));
        let (Some(length), Some(section)) =
            (wire_length(project, wire), wire_section(project, wire))
        else {
            no_section |= wire_section(project, wire).is_none();
            no_length |= wire_length(project, wire).is_none();
            continue;
        };
        let Some(load) = conductor.load_a.or(rated) else {
            entry.unchecked.push(format!(
                "{name}: no motor current and no drive output current"
            ));
            continue;
        };
        let mut notes = Vec::new();
        if conductor.load_a.is_none() {
            notes.push(format!(
                "no motor current is stated: the drive's output current {} A is used",
                num(load)
            ));
        }
        if let Some(note) = &conductor.note {
            notes.push(note.clone());
        }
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
                notes.push("installation method is not stated: method C is assumed".to_owned());
                Method::C
            });
        let power_factor =
            wire_number(project, wire, "power_factor").filter(|pf| (0.1..=1.0).contains(pf));
        if power_factor.is_none() {
            notes.push("power factor 1 assumed for the voltage drop".to_owned());
        }
        let design = CircuitDesign {
            name: tag.clone(),
            load_current_a: load,
            power_factor: power_factor.unwrap_or(1.0),
            supply: Supply::ThreePhase,
            voltage,
            device: Device {
                id: None,
                rated_a: rated.unwrap_or(load),
                characteristic: None,
                trip: None,
                icu_ka: None,
                let_through_i2t: None,
                let_through_source: Default::default(),
            },
            overload_setting_a: None,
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
                pe_mm2: protective_section(project, wire),
            },
            drop_limit_percent: drop_limit,
            notes,
        };
        let report = judge(network, &design, rated, tables);
        let failures = report.failures().count();
        entry.judged_wires += 1;
        if worst.is_none_or(|(f, s)| failures > f || (failures == f && section < s)) {
            worst = Some((failures, section));
            entry.wire = Some(wire.id);
            entry.wire_label = name;
            entry.section_mm2 = Some(section);
            entry.smallest_section_mm2 = report.has_failure().then(|| {
                tables.sections().iter().copied().find(|&s| {
                    let mut bigger = design.clone();
                    bigger.cable.section_mm2 = s;
                    !judge(network, &bigger, rated, tables).has_failure()
                })
            });
            // The next section down that was tried, and what it fails.
            entry.decided_by = entry.smallest_section_mm2.flatten().and_then(|passing| {
                let below = tables
                    .sections()
                    .iter()
                    .copied()
                    .rfind(|&s| s < passing - 1e-9 && s >= section - 1e-9)?;
                let mut smaller = design.clone();
                smaller.cable.section_mm2 = below;
                let fails = judge(network, &smaller, rated, tables);
                Some((below, fails.failures().map(|r| r.title).collect()))
            });
            entry.design = Some(design);
            entry.report = Some(report);
        }
    }
    if entry.report.is_none() {
        if no_section {
            entry
                .missing
                .push("cross-section of the drive's output wires".into());
        }
        if no_length {
            entry
                .missing
                .push("length of the drive's output wires (the motor cable)".into());
        }
    }
    Some(entry)
}

/// The two rows a drive output can be judged on, and what is left open.
fn judge(
    network: &Network,
    design: &CircuitDesign,
    rated: Option<f64>,
    tables: &TableSet,
) -> CircuitReport {
    let mut report = evaluate(network, network.root(), design, tables);
    report.rows.retain(|r| r.title == "Voltage drop");
    let ib = design.load_current_a;
    let row = |status, limit: Option<f64>, text: String| Row {
        rule: Rule::CableRating,
        title: "Cable current",
        status,
        value: Some(ib),
        limit,
        unit: "A",
        text,
    };
    let fits = |a: f64, b: f64| a <= b * (1.0 + 1e-9);
    let current = match (report.iz_a, rated) {
        (None, _) => row(
            Status::Unknown,
            None,
            "no table value for this section and installation".to_owned(),
        ),
        (Some(iz), _) if !fits(ib, iz) => row(
            Status::Fail,
            Some(iz),
            format!(
                "the motor draws {} A, the cable carries {} A (planning value)",
                num(ib),
                num(iz)
            ),
        ),
        (Some(iz), Some(out)) if !fits(ib, out) => row(
            Status::Fail,
            Some(iz),
            format!(
                "the motor draws {} A, more than the {} A the drive gives",
                num(ib),
                num(out)
            ),
        ),
        (Some(iz), Some(out)) if fits(out, iz) => row(
            Status::Pass,
            Some(iz),
            format!(
                "Ib {} A and the drive's output current {} A are within Iz {} A",
                num(ib),
                num(out),
                num(iz)
            ),
        ),
        (Some(iz), _) => row(
            Status::Unknown,
            Some(iz),
            format!(
                "the cable carries the motor's {} A, but it is protected only if the motor protection set in the drive is at most {} A: check that setting",
                num(ib),
                num(iz)
            ),
        ),
    };
    report.rows.insert(0, current);
    report.at_device = None;
    report.at_load = None;
    report.assumptions = design.notes.clone();
    report.assumptions.extend(
        [
            "the breaker before the drive protects the drive's supply side, not this cable",
            "voltage drop worked out at the rated frequency: at a lower speed the drive gives less voltage and the same drop is a larger share (estimate)",
            "cable capacitance, the longest screened cable and the need for an output filter are not judged: take them from the drive maker's data sheet",
            "short circuit and earth fault on the output are cleared by the drive itself and are not judged here",
        ]
        .map(str::to_owned),
    );
    report
}
