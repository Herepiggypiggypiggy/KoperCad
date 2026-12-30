//! Planning values for the calculation inputs a drawing leaves open.
//!
//! The Calculations sheet cannot size a circuit while its wire lengths, device ratings, breaking
//! capacity or trip curve are missing. A breaking capacity is never planned: it is a property of
//! the part bought, so an assumed one would pass a breaker nobody has checked. A shipped example is meant to be a complete, readable
//! calculation, so its builder asks [`plan_inputs`] for the missing values and states them on the
//! drawing. Every planned value is an ESTIMATE, never a maker's figure: the caller stores it with
//! a `<key>_basis = "estimated"` property next to it so the project says what it assumed. Values
//! the drawing already carries (its own, its part's, its routing) are never replaced.

use std::collections::BTreeSet;

use novo_core::{DeviceId, Netlist, Project, SymbolRole, Value, WireId};

use crate::calc_basis::wire_basis;
use crate::calc_checks::{
    LENGTH_M, SETTING_MAX_A, TRIP_CURVE, TRIP_FACTOR, device_number, device_text, protected_wires,
    stored_number, supply_source, wire_length, wire_section,
};
use crate::checks::{ampacity, protects_against_overload};

/// Where a planned value goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Project,
    Device(DeviceId),
    Wire(WireId),
}

/// One planned input.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub target: Target,
    pub key: &'static str,
    pub value: Value,
    /// What the value rests on, in words.
    pub why: String,
}

/// The suffix of the property that marks a value as an estimate.
pub const BASIS_SUFFIX: &str = "_basis";

/// Estimated run of a wire that is not routed, m.
pub const ESTIMATED_LENGTH_M: f64 = 6.0;
/// Estimated prospective short-circuit current of a supply that states none, kA.
pub const ESTIMATED_SUPPLY_KA: f64 = 10.0;

const DEVICE_RATINGS_A: [f64; 20] = [
    2.0, 4.0, 6.0, 10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0,
    200.0, 250.0, 315.0, 400.0, 630.0,
];

fn at_least(list: &[f64], x: f64) -> Option<f64> {
    list.iter().copied().find(|v| *v + 1e-9 >= x)
}

/// Conservative copper, PVC planning sections for the device that protects a wire (rating A,
/// mm2): large enough that a fuse's conventional tripping current stays below 1.45 x Iz.
const SECTIONS: [(f64, f64); 14] = [
    (10.0, 1.5),
    (16.0, 2.5),
    (20.0, 4.0),
    (25.0, 6.0),
    (40.0, 10.0),
    (50.0, 16.0),
    (63.0, 25.0),
    (80.0, 35.0),
    (100.0, 50.0),
    (125.0, 70.0),
    (160.0, 95.0),
    (200.0, 120.0),
    (250.0, 185.0),
    (400.0, 240.0),
];

/// The inputs the calculations lack and a planning value can supply, for the project as drawn.
/// Run it again after applying: a rating planned in one pass sizes the wires in the next.
///
/// `ratings` false leaves `rated_current_a` alone: the EMC field model reads it as the current a
/// wire carries, so a project whose EMC numbers are quoted (the EMC example) must keep its own.
pub fn plan_inputs(project: &Project, netlist: &Netlist, ratings: bool) -> Vec<Planned> {
    let mut out = Vec::new();
    if supply_source(project).is_none() {
        out.push(Planned {
            target: Target::Project,
            key: "supply.short_circuit_ka",
            value: Value::Float(ESTIMATED_SUPPLY_KA),
            why: "no supply is stated: planning value for a stiff low-voltage supply".to_owned(),
        });
    }
    let basis = wire_basis(project, netlist);
    // Largest rated protective device whose protected wires include the wire, A.
    let mut largest: std::collections::BTreeMap<WireId, f64> = Default::default();
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        let wires: BTreeSet<WireId> = project
            .symbols()
            .filter(|s| matches!(s.role, SymbolRole::Device { device: d, .. } if d == device))
            .flat_map(|s| protected_wires(project, netlist, s))
            .collect();
        let name = symbol.symbol.0.rsplit('/').next().unwrap_or_default();
        let is_fuse = name.starts_with("fuse");
        let is_motor_protector = name.starts_with("motor_protection_breaker");
        // An overload relay does not clear short circuits: no breaking capacity or curve for it.
        let is_relay = name.starts_with("overload_relay");
        let mut rated = stored_number(project, device, "rated_current_a").filter(|a| *a > 0.0);
        if rated.is_none() && ratings {
            // What the device really carries: a stated load or a motor behind it. Other rated
            // devices on the net (an incoming breaker) only say what the wires can see.
            let own = wires
                .iter()
                .filter_map(|w| basis.get(w))
                .flat_map(|b| {
                    let motors = b.neighbours.iter().filter(|n| n.what.starts_with("motor"));
                    motors.map(|n| n.amps).chain(b.load_a)
                })
                .fold(0.0_f64, f64::max);
            let load = if own > 0.0 {
                own
            } else {
                wires
                    .iter()
                    .filter_map(|w| basis.get(w))
                    .flat_map(|b| b.neighbours.iter().map(|n| n.amps))
                    .fold(0.0_f64, f64::max)
            };
            // A motor protector or relay is set to the motor current; a fuse or breaker carries
            // 1.25 times the load.
            let factor = if is_motor_protector { 1.0 } else { 1.25 };
            // Nothing states a load behind the device (a template's placeholder feeder): a 16 A
            // device, the common size for a small motor or control feeder.
            let (load, why) = if load > 0.0 {
                (
                    load,
                    format!("{load:.1} A load behind it, standard size with margin"),
                )
            } else {
                let control = wires
                    .iter()
                    .filter_map(|w| basis.get(w))
                    .all(|b| b.circuit == crate::calc_basis::Circuit::Control);
                if control {
                    (
                        4.0 / factor,
                        "no load is stated behind it: planning default of 4 A for a control feeder"
                            .to_owned(),
                    )
                } else {
                    (
                        16.0 / factor,
                        "no load is stated behind it: planning default of 16 A".to_owned(),
                    )
                }
            };
            // A drawing that already states thin wires behind the device caps the rating at what
            // they carry, as long as that still covers the load.
            // Control wires tapped off the feeder do not size the device.
            let thinnest = wires
                .iter()
                .filter(|w| {
                    basis
                        .get(w)
                        .is_none_or(|b| b.circuit != crate::calc_basis::Circuit::Control)
                })
                .filter_map(|w| project.wire(*w))
                .filter_map(|w| wire_section(project, w))
                .reduce(f64::min);
            let cap = thinnest.and_then(ampacity).and_then(|iz| {
                DEVICE_RATINGS_A
                    .iter()
                    .copied()
                    .filter(|a| *a <= iz + 1e-9)
                    .reduce(f64::max)
            });
            let pick = at_least(&DEVICE_RATINGS_A, load * factor).map(|a| match cap {
                Some(c) if own <= c + 1e-9 => a.min(c),
                _ => a,
            });
            // A motor protector is rated at the top of its setting range, not at the next standard
            // size above it: it cannot be set higher. The wires behind it are still sized on the
            // unclamped pick, so a part that is too small never makes a wire thinner; the starter
            // check says when the motor does not fit the range.
            let range_top = is_motor_protector
                .then(|| device_number(project, device, SETTING_MAX_A))
                .flatten()
                .filter(|m| *m > 0.0);
            let for_wires = pick;
            let (pick, why) = match (pick, range_top) {
                (Some(a), Some(top)) if a > top + 1e-9 => (
                    Some(top),
                    format!(
                        "{why}; the part sets up to {top:.1} A only, so its rating is taken as that top of its range (estimate)"
                    ),
                ),
                (pick, _) => (pick, why),
            };
            if let Some(a) = pick {
                out.push(Planned {
                    target: Target::Device(device),
                    key: "rated_current_a",
                    value: Value::Float(a),
                    why,
                });
                rated = for_wires.or(Some(a));
            }
        }
        if let Some(a) = rated {
            for w in &wires {
                let e = largest.entry(*w).or_insert(0.0);
                *e = e.max(a);
            }
        }
        let stated_curve = device_text(project, device, TRIP_CURVE).is_some()
            || device_number(project, device, TRIP_FACTOR).is_some();
        if !is_fuse && !is_relay && !stated_curve {
            if is_motor_protector {
                out.push(Planned {
                    target: Target::Device(device),
                    key: TRIP_FACTOR,
                    value: Value::Float(crate::calc_checks::MOTOR_PROTECTOR_MAGNETIC_FACTOR),
                    why: "magnetic trip of a motor protector, about 13 times its setting"
                        .to_owned(),
                });
            } else {
                out.push(Planned {
                    target: Target::Device(device),
                    key: TRIP_CURVE,
                    value: Value::Text("C".to_owned()),
                    why: "curve C, the usual choice for motor and mixed loads".to_owned(),
                });
            }
        }
        for wire in wires.iter().filter_map(|w| project.wire(*w)) {
            if wire_length(project, wire).is_none() {
                out.push(Planned {
                    target: Target::Wire(wire.id),
                    key: LENGTH_M,
                    value: Value::Float(ESTIMATED_LENGTH_M),
                    why: "not routed: planning run inside the panel".to_owned(),
                });
            }
        }
    }
    // A wire is sized last, once every rating, length and supply is known: the section is the one
    // the project's own wire sizing says the wire needs (current, voltage drop, short circuit).
    if out.is_empty() {
        let sizes = crate::wire_size::size_wires(
            project,
            netlist,
            &crate::calc::tables::TableSet::builtin(),
        );
        for wire in project.wires() {
            let Some(rating) = largest.get(&wire.id).copied() else {
                continue;
            };
            // A section planned in an earlier pass is raised when the sizing now asks for more
            // (its own derating moves as the neighbours get sections); a stated one never is.
            let planned_before = wire
                .properties
                .get(&format!("cross_section_mm2{BASIS_SUFFIX}"))
                .is_some_and(|v| matches!(v, Value::Text(t) if t == "estimated"));
            let have = wire_section(project, wire);
            if have.is_some() && !planned_before {
                continue;
            }
            let for_device = SECTIONS
                .iter()
                .find(|(r, _)| *r + 1e-9 >= rating)
                .map(|(_, mm2)| *mm2);
            // Drawn for the air the wire will see, which may be warmer than
            // the 30 °C the wire list judges an unstated wire at.
            let (ambient, _) = crate::wire_size::proposal_ambient_c(project, wire);
            let needed = sizes.get(wire.id).and_then(|s| {
                let warm = crate::wire_size::smallest_for_current(
                    &crate::calc::tables::TableSet::builtin(),
                    s.design_a,
                    s.insulation,
                    s.method,
                    s.loaded,
                    ambient,
                    s.grouped_circuits,
                );
                s.required_mm2.map(|r| warm.map_or(r, |w| w.max(r)))
            });
            let Some(mm2) = [for_device, needed].into_iter().flatten().reduce(f64::max) else {
                continue;
            };
            if have.is_none_or(|h| mm2 > h + 1e-9) {
                out.push(Planned {
                    target: Target::Wire(wire.id),
                    key: "cross_section_mm2",
                    value: Value::Float(mm2),
                    why: format!(
                        "planning section for the {rating:.0} A device that protects it, or more \
                         where the wire sizing asks for it"
                    ),
                });
            }
        }
    }
    out
}
