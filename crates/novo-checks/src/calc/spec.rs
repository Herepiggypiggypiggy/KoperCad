//! A whole supply and its circuits as JSON: the input of
//! `kopercad-cli calc` and of the Python API, and the format a project's
//! circuits can be exported to for a second opinion.
//!
//! ```json
//! {
//!   "supply": { "voltage": 400,
//!               "transformer": { "kva": 630, "uk_percent": 4, "pk_w": 6500 } },
//!   "circuits": [
//!     { "name": "Q1", "load_a": 120, "phases": 3,
//!       "device": { "type": "mccb", "rated_a": 160, "icu_ka": 25,
//!                   "ir_a": 160, "tr_s": 12, "isd_x": 8, "tsd_s": 0.2, "ii_x": 12 },
//!       "cable": { "section_mm2": 70, "length_m": 40, "insulation": "XLPE",
//!                  "method": "C", "pe_mm2": 35 } },
//!     { "name": "M1", "from": "Q1", "load_a": 14, "power_factor": 0.85,
//!       "device": { "type": "mcb", "curve": "C", "rated_a": 16, "icu_ka": 10 },
//!       "cable": { "section_mm2": 2.5, "length_m": 20, "pe_mm2": 2.5 } }
//!   ]
//! }
//! ```
//!
//! `supply` has either `short_circuit_ka` (and optionally
//! `min_short_circuit_ka`) or a `transformer` (`kva`, `uk_percent`, and
//! optionally `pk_w`, `zero_ratio`, `network_sk_mva` as `[max, min]`).
//! A circuit with `"from": "<name>"` hangs off the end of that earlier
//! circuit's cable, which is how a feeder, a board and its branch
//! circuits are described. Every optional field that is left out is either
//! unknown (and the report says so) or defaulted with a line in the
//! report's assumptions (`power_factor` 1, `drop_limit_percent` 5,
//! `ambient_c` 30, `grouped_circuits` 1, `parallel` 1, `insulation` PVC,
//! `method` C).
//!
//! A single-phase circuit (`"phases": 1`) off a three-phase feeder whose
//! voltage is about √3 times its own is taken to come from a phase of that
//! feeder, with no transformer between, so the feeder's drop is added; the
//! row text says so. Give the circuit another voltage to stop it.

use std::collections::HashMap;

use serde_json::Value;

use super::Insulation;
use super::Rule;
use super::cable::Method;
use super::circuit::{CableData, CircuitDesign, CircuitReport, Device, Row, Status, evaluate};
use super::curves::{Characteristic, Electronic, McbCurve, RelayClass};
use super::drop::Supply;
use super::network::{Branch, Network, NodeId, SourceModel, Transformer};
use super::selectivity::{Backup, Basis, PairTable, Status as SelStatus, backup, selectivity};
use super::short_circuit::Trip;
use super::tables::TableSet;
use super::{num, within};

/// A parsed supply with its circuits, ready to evaluate.
#[derive(Debug, Clone)]
pub struct Plant {
    pub network: Network,
    pub circuits: Vec<PlantCircuit>,
}

/// One circuit of a [`Plant`].
#[derive(Debug, Clone)]
pub struct PlantCircuit {
    /// The node its device is connected to.
    pub at: NodeId,
    /// The node at the end of its cable.
    pub end: NodeId,
    pub design: CircuitDesign,
    /// Index of the circuit it is fed from (its upstream device), if any.
    pub parent: Option<usize>,
}

fn number(v: &Value, path: &str) -> Result<f64, String> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{path}: expected a number"))
}

fn opt_number(obj: &Value, key: &str, path: &str) -> Result<Option<f64>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => number(v, &format!("{path}.{key}")).map(Some),
    }
}

fn req_number(obj: &Value, key: &str, path: &str) -> Result<f64, String> {
    opt_number(obj, key, path)?.ok_or_else(|| format!("{path}.{key}: missing"))
}

/// A required number that must be greater than zero (ratings and loads).
fn req_positive(obj: &Value, key: &str, path: &str) -> Result<f64, String> {
    let v = req_number(obj, key, path)?;
    if v > 0.0 {
        Ok(v)
    } else {
        Err(format!("{path}.{key}: must be greater than zero"))
    }
}

/// The most a value may be and still be a real installation: past these the
/// number is a typing slip, not a design, and a PASS or FAIL on it would be a
/// wrong number shown as a judgement. Refused with the field and the range.
mod limits {
    pub const VOLTAGE_V: (f64, f64) = (1.0, 100_000.0);
    pub const SHORT_CIRCUIT_KA: (f64, f64) = (0.001, 1_000.0);
    pub const SECTION_MM2: (f64, f64) = (0.05, 3_000.0);
    pub const LENGTH_M: (f64, f64) = (0.001, 100_000.0);
    pub const CURRENT_A: (f64, f64) = (0.001, 1_000_000.0);
    pub const ICU_KA: (f64, f64) = (0.001, 1_000.0);
    pub const I2T: (f64, f64) = (1.0, 1.0e12);
}

fn in_range(v: f64, (lo, hi): (f64, f64), path: &str, unit: &str) -> Result<f64, String> {
    if v >= lo && v <= hi {
        Ok(v)
    } else {
        Err(format!(
            "{path}: {v} {unit} is outside the range this calculation accepts ({lo} to {hi} {unit})"
        ))
    }
}

fn opt_ranged(
    obj: &Value,
    key: &str,
    path: &str,
    range: (f64, f64),
    unit: &str,
) -> Result<Option<f64>, String> {
    opt_number(obj, key, path)?
        .map(|v| in_range(v, range, &format!("{path}.{key}"), unit))
        .transpose()
}

fn req_ranged(
    obj: &Value,
    key: &str,
    path: &str,
    range: (f64, f64),
    unit: &str,
) -> Result<f64, String> {
    let v = req_positive(obj, key, path)?;
    in_range(v, range, &format!("{path}.{key}"), unit)
}

fn opt_text<'a>(obj: &'a Value, key: &str, path: &str) -> Result<Option<&'a str>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("{path}.{key}: expected text")),
    }
}

fn supply(v: &Value) -> Result<(f64, SourceModel), String> {
    let voltage = opt_ranged(v, "voltage", "supply", limits::VOLTAGE_V, "V")?.unwrap_or(400.0);
    if let Some(t) = v.get("transformer").filter(|t| !t.is_null()) {
        let mut tr = Transformer::new(
            req_number(t, "kva", "supply.transformer")?,
            req_number(t, "uk_percent", "supply.transformer")?,
            voltage,
        );
        tr.pk_w = opt_number(t, "pk_w", "supply.transformer")?;
        if let Some(z) = opt_number(t, "zero_ratio", "supply.transformer")? {
            tr.zero_ratio = z;
        }
        if let Some(Value::Array(a)) = t.get("network_sk_mva") {
            if a.len() != 2 {
                return Err("supply.transformer.network_sk_mva: expected [max, min]".into());
            }
            tr.network_sk_mva = Some((
                number(&a[0], "supply.transformer.network_sk_mva[0]")?,
                number(&a[1], "supply.transformer.network_sk_mva[1]")?,
            ));
        }
        let src = SourceModel::from_transformer(&tr)
            .ok_or("supply.transformer: values are not a valid transformer")?;
        return Ok((voltage, src));
    }
    let max = req_ranged(
        v,
        "short_circuit_ka",
        "supply",
        limits::SHORT_CIRCUIT_KA,
        "kA",
    )?;
    let min = opt_ranged(
        v,
        "min_short_circuit_ka",
        "supply",
        limits::SHORT_CIRCUIT_KA,
        "kA",
    )?;
    let src = SourceModel::from_short_circuit(max, min, voltage)
        .ok_or("supply: short-circuit currents must be positive and min ≤ max")?;
    Ok((voltage, src))
}

fn device(v: &Value, path: &str) -> Result<Device, String> {
    let rated = req_ranged(v, "rated_a", path, limits::CURRENT_A, "A")?;
    let kind = opt_text(v, "type", path)?
        .unwrap_or("none")
        .to_ascii_lowercase();
    let mut d = Device {
        id: opt_text(v, "id", path)?.map(str::to_owned),
        rated_a: rated,
        icu_ka: opt_ranged(v, "icu_ka", path, limits::ICU_KA, "kA")?,
        let_through_i2t: opt_ranged(v, "let_through_i2t", path, limits::I2T, "A²s")?,
        ..Device::default()
    };
    match kind.as_str() {
        "mcb" => {
            let letter = opt_text(v, "curve", path)?.ok_or(format!("{path}.curve: missing"))?;
            let trip = Trip::parse(letter).ok_or(format!("{path}.curve: B, C or D"))?;
            d.trip = Some(trip);
            d.characteristic =
                McbCurve::from_trip(trip).map(|curve| Characteristic::Mcb { curve, in_a: rated });
        }
        "fuse_gg" | "gg" => d.characteristic = Some(Characteristic::FuseGg { in_a: rated }),
        "relay" => {
            let class = opt_text(v, "class", path)?.ok_or(format!("{path}.class: missing"))?;
            d.characteristic = Some(Characteristic::Relay {
                class: RelayClass::parse(class)
                    .ok_or(format!("{path}.class: 10A, 10, 20 or 30"))?,
                ir_a: rated,
            });
        }
        "mccb" | "acb" => {
            d.characteristic = Some(Characteristic::Electronic(Electronic {
                in_a: rated,
                ir_a: req_positive(v, "ir_a", path)?,
                tr_s: req_number(v, "tr_s", path)?,
                isd_x: req_number(v, "isd_x", path)?,
                tsd_s: req_number(v, "tsd_s", path)?,
                ii_x: req_number(v, "ii_x", path)?,
            }));
        }
        "none" => {
            if let Some(f) = opt_number(v, "trip_factor", path)? {
                d.trip = Some(Trip::Factor(f));
            }
        }
        other => return Err(format!("{path}.type: unknown device type '{other}'")),
    }
    Ok(d)
}

fn cable(v: &Value, path: &str, label: &str, notes: &mut Vec<String>) -> Result<CableData, String> {
    let insulation = match opt_text(v, "insulation", path)? {
        None => {
            notes.push(format!("{label}: cable insulation not given, PVC assumed"));
            Insulation::Pvc
        }
        Some(t) => match t.to_ascii_uppercase().as_str() {
            "PVC" => Insulation::Pvc,
            "XLPE" | "EPR" => Insulation::Xlpe,
            _ => return Err(format!("{path}.insulation: PVC or XLPE")),
        },
    };
    let method = match opt_text(v, "method", path)? {
        None => {
            notes.push(format!("{label}: installation method not given, C assumed"));
            Method::C
        }
        Some(t) => Method::parse(t).ok_or(format!("{path}.method: B1, B2 or C"))?,
    };
    let ambient_c = match opt_number(v, "ambient_c", path)? {
        Some(a) => a,
        None => {
            notes.push(format!(
                "{path}: ambient temperature not given, 30 °C assumed"
            ));
            30.0
        }
    };
    let whole = |key: &str, default: u32, notes: &mut Vec<String>| -> Result<u32, String> {
        match opt_number(v, key, path)? {
            Some(n) if n >= 1.0 && n.fract() == 0.0 => Ok(n as u32),
            Some(_) => Err(format!("{path}.{key}: expected a whole number ≥ 1")),
            None => {
                if key == "grouped_circuits" {
                    notes.push(format!("{label}: grouping not given, this circuit alone"));
                }
                Ok(default)
            }
        }
    };
    Ok(CableData {
        section_mm2: req_ranged(v, "section_mm2", path, limits::SECTION_MM2, "mm²")?,
        insulation,
        method,
        ambient_c,
        grouped_circuits: whole("grouped_circuits", 1, notes)?,
        length_m: req_ranged(v, "length_m", path, limits::LENGTH_M, "m")?,
        parallel: whole("parallel", 1, notes)?,
        pe_mm2: opt_ranged(v, "pe_mm2", path, limits::SECTION_MM2, "mm²")?,
    })
}

/// Parses the JSON described in the module documentation.
pub fn parse(root: &Value) -> Result<Plant, String> {
    let (voltage, source) = supply(root.get("supply").ok_or("supply: missing")?)?;
    let mut network = Network::new(voltage, source);
    let Some(Value::Array(list)) = root.get("circuits") else {
        return Err("circuits: expected a list".into());
    };
    let mut ends: HashMap<String, (NodeId, usize)> = HashMap::new();
    let mut circuits = Vec::new();
    for (i, c) in list.iter().enumerate() {
        let path = format!("circuits[{i}]");
        let name = opt_text(c, "name", &path)?
            .ok_or(format!("{path}.name: missing"))?
            .to_owned();
        if ends.contains_key(&name) {
            return Err(format!("{path}.name: '{name}' is used twice"));
        }
        let (at, parent) = match opt_text(c, "from", &path)? {
            None => (network.root(), None),
            Some(from) => {
                let (node, index) = *ends
                    .get(from)
                    .ok_or(format!("{path}.from: '{from}' is not an earlier circuit"))?;
                (node, Some(index))
            }
        };
        let mut notes = Vec::new();
        let phases = opt_number(c, "phases", &path)?.unwrap_or(3.0);
        let supply_kind = match phases as u32 {
            3 => Supply::ThreePhase,
            1 | 2 => Supply::TwoWire,
            _ => return Err(format!("{path}.phases: 1 or 3")),
        };
        let power_factor = match opt_number(c, "power_factor", &path)? {
            Some(p) => p,
            None => {
                notes.push(format!(
                    "{name}: power factor not given, 1 assumed for the voltage drop"
                ));
                1.0
            }
        };
        let drop_limit = match opt_number(c, "drop_limit_percent", &path)? {
            Some(p) => p,
            None => {
                notes.push(format!("{name}: voltage drop limit not given, 5 % assumed"));
                5.0
            }
        };
        let dev = device(
            c.get("device").ok_or(format!("{path}.device: missing"))?,
            &format!("{path}.device"),
        )?;
        let cab = cable(
            c.get("cable").ok_or(format!("{path}.cable: missing"))?,
            &format!("{path}.cable"),
            &name,
            &mut notes,
        )?;
        let design = CircuitDesign {
            name: name.clone(),
            load_current_a: req_ranged(c, "load_a", &path, limits::CURRENT_A, "A")?,
            power_factor,
            supply: supply_kind,
            voltage: opt_ranged(c, "voltage", &path, limits::VOLTAGE_V, "V")?.unwrap_or(
                match supply_kind {
                    Supply::ThreePhase => voltage,
                    Supply::TwoWire => voltage / 3.0_f64.sqrt(),
                },
            ),
            device: dev,
            overload_setting_a: opt_number(c, "overload_setting_a", &path)?,
            cable: cab,
            drop_limit_percent: drop_limit,
            notes,
        };
        let branch = Branch::cable(
            design.cable.section_mm2,
            design.cable.length_m,
            design.cable.parallel,
            design.cable.insulation,
            design.cable.pe_mm2,
        )
        .ok_or(format!("{path}.cable: section and length must be positive"))?;
        let end = network.add_node(at, &name, branch);
        ends.insert(name, (end, circuits.len()));
        circuits.push(PlantCircuit {
            at,
            end,
            design,
            parent,
        });
    }
    Ok(Plant { network, circuits })
}

/// Whether a drop in percent above a circuit is a drop of its own voltage:
/// the same nominal voltage, or a single-phase circuit taken from the phases
/// of a three-phase feeder (230 V off 400 V, no transformer between; the same
/// line current gives the same percentage of the phase voltage).
fn same_system(up: &CircuitDesign, here: &CircuitDesign) -> bool {
    near_voltage(up.voltage, here.voltage) || from_a_phase(up, here)
}

fn near_voltage(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.1 * b
}

/// The single-phase-off-three-phase route of [`same_system`] (the model
/// assumption the row text names; giving the circuit another voltage stops it).
fn from_a_phase(up: &CircuitDesign, here: &CircuitDesign) -> bool {
    up.supply == Supply::ThreePhase
        && here.supply == Supply::TwoWire
        && near_voltage(up.voltage / 3.0_f64.sqrt(), here.voltage)
}

/// A circuit fed from another one sees the drop of every cable above it
/// too: its *Voltage drop* row shows the sum along the chain (percent of
/// each cable's own nominal voltage, a close sum when the voltage is the
/// same all the way) and is judged against its own limit.
fn accumulate_voltage_drop(plant: &Plant, reports: &mut [CircuitReport]) {
    let own: Vec<Option<f64>> = reports
        .iter()
        .map(|r| {
            r.rows
                .iter()
                .find(|r| r.rule == Rule::VoltageDrop)
                .and_then(|r| r.value)
        })
        .collect();
    for (i, c) in plant.circuits.iter().enumerate() {
        let mut upstream = 0.0;
        let mut names = Vec::new();
        let (mut at, mut steps) = (c.parent, 0);
        // The step count stops a loop of circuits fed from each other.
        let mut stopped = false;
        let mut via_phase = false;
        while let Some(p) = at.filter(|_| steps < plant.circuits.len()) {
            // A drop in percent of another voltage level (a transformer between
            // the two) says nothing about this circuit's voltage: stop there.
            if !same_system(&plant.circuits[p].design, &c.design) {
                stopped = true;
                break;
            }
            via_phase |= !near_voltage(plant.circuits[p].design.voltage, c.design.voltage)
                && from_a_phase(&plant.circuits[p].design, &c.design);
            if let Some(v) = own[p] {
                upstream += v;
                names.push(plant.circuits[p].design.name.clone());
            }
            at = plant.circuits[p].parent;
            steps += 1;
        }
        let (Some(own_drop), true) = (own[i], upstream > 0.0) else {
            continue;
        };
        let total = own_drop + upstream;
        let limit = c.design.drop_limit_percent;
        let Some(row) = reports[i]
            .rows
            .iter_mut()
            .find(|r| r.rule == Rule::VoltageDrop)
        else {
            continue;
        };
        if row.status != Status::Fail && !within(total, limit) {
            row.status = Status::Fail;
        }
        row.value = Some(total);
        row.text = format!(
            "{} % in total (sum of the percentages): {} % in this cable plus {} % above it ({}), limit {} %{}{}",
            num(total),
            num(own_drop),
            num(upstream),
            names.join(", "),
            num(limit),
            if stopped {
                "; the drop above a change of voltage is not added"
            } else {
                ""
            },
            if via_phase {
                "; the single-phase circuit is taken from a phase of the three-phase feeder (no transformer between)"
            } else {
                ""
            }
        );
    }
}

/// Evaluates every circuit of a parsed plant. Circuits fed from another
/// circuit also get a *Selectivity* row against the device upstream, and a
/// breaking-capacity failure is re-judged as back-up protection when
/// `pairs` (maker tables) proves the pair.
pub fn evaluate_all(
    plant: &Plant,
    tables: &TableSet,
    pairs: Option<&PairTable>,
) -> Vec<CircuitReport> {
    let mut reports: Vec<CircuitReport> = plant
        .circuits
        .iter()
        .map(|c| evaluate(&plant.network, c.at, &c.design, tables))
        .collect();
    accumulate_voltage_drop(plant, &mut reports);
    if let Some(table) = pairs {
        let ids: Vec<&str> = plant
            .circuits
            .iter()
            .filter_map(|c| c.design.device.id.as_deref())
            .collect();
        let unmatched = table.unmatched_names(&ids);
        if !unmatched.is_empty() {
            let note = format!(
                "maker table {}: {} not a device id of this plant, so those records were not used (the table names devices by their id)",
                table.source,
                unmatched.join(", ")
            );
            for r in &mut reports {
                r.assumptions.push(note.clone());
            }
        }
    }
    for (i, c) in plant.circuits.iter().enumerate() {
        let Some(parent) = c.parent else { continue };
        let up = &plant.circuits[parent].design.device;
        let down = &c.design.device;
        let Some(ik) = reports[i].at_device.as_ref().map(|f| f.ik3_max_a) else {
            continue;
        };
        let (up_id, down_id) = (
            up.id.as_deref().unwrap_or(""),
            down.id.as_deref().unwrap_or(""),
        );

        // Back-up for a device that cannot break the current alone.
        let backed = backup(pairs, up_id, down_id, down.icu_ka, ik);
        if let Some(row) = reports[i]
            .rows
            .iter_mut()
            .find(|r| r.title == "Breaking capacity" && r.status == Status::Fail)
        {
            match backed {
                Backup::Covered { limit_ka } => {
                    row.status = Status::Pass;
                    row.text = format!(
                        "{}; backed up by {} up to {} kA (maker table)",
                        row.text, plant.circuits[parent].design.name, limit_ka
                    );
                }
                Backup::NotCovered { limit_ka } => {
                    row.text = match limit_ka {
                        Some(l) => format!(
                            "{}; the table allows back-up by {} only up to {} kA",
                            row.text, plant.circuits[parent].design.name, l
                        ),
                        None => format!(
                            "{}; no back-up proven (no maker table for this pair)",
                            row.text
                        ),
                    };
                }
                Backup::NotNeeded | Backup::Unknown => {}
            }
        }

        // Selectivity with the device above.
        let s = selectivity(
            pairs,
            up_id,
            down_id,
            down.icu_ka,
            up.characteristic.as_ref(),
            down.characteristic.as_ref(),
            ik,
        );
        let basis = match s.basis {
            Basis::MakerTable => "maker table",
            Basis::GenericBands => "guaranteed bands of the standards, conservative",
        };
        reports[i].rows.push(Row {
            rule: Rule::BreakingCapacity,
            title: "Selectivity",
            status: match s.status {
                SelStatus::Total => Status::Pass,
                SelStatus::Partial | SelStatus::None => Status::Warning,
                SelStatus::Unknown => Status::Unknown,
            },
            value: s.limit_a.map(|l| l / 1000.0),
            limit: Some(ik / 1000.0),
            unit: "kA",
            text: format!(
                "against {}: {} ({basis})",
                plant.circuits[parent].design.name, s.text
            ),
        });
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ratings_and_loads_must_be_positive() {
        let mut v = sample();
        v["circuits"][0]["load_a"] = json!(0);
        assert!(parse(&v).unwrap_err().contains("greater than zero"));
    }

    #[test]
    fn values_that_are_not_physics_are_refused_with_their_field() {
        let cases: [(&str, &str, Value); 9] = [
            ("supply", "voltage", json!(1.0e12)),
            ("supply", "voltage", json!(0)),
            ("supply", "voltage", json!(-230)),
            ("circuit.cable", "section_mm2", json!(1.0e308)),
            ("circuit.cable", "section_mm2", json!(1.0e-300)),
            ("circuit.cable", "length_m", json!(1.0e308)),
            ("circuit.cable", "length_m", json!(1.0e-300)),
            ("circuit.device", "icu_ka", json!(-5)),
            ("circuit.device", "rated_a", json!(1.0e-300)),
        ];
        for (place, key, value) in cases {
            let mut v = json!({
                "supply": { "voltage": 400, "short_circuit_ka": 10 },
                "circuits": [{ "name": "Q1", "load_a": 10, "device": { "type": "none", "rated_a": 16 },
                  "cable": { "section_mm2": 2.5, "length_m": 20 } }]
            });
            match place {
                "supply" => v["supply"][key] = value.clone(),
                "circuit.cable" => v["circuits"][0]["cable"][key] = value.clone(),
                _ => v["circuits"][0]["device"][key] = value.clone(),
            }
            let err = parse(&v).unwrap_err();
            assert!(err.contains(key), "{place}.{key} = {value}: {err}");
            assert!(err.contains("range"), "{place}.{key} = {value}: {err}");
        }
        // Real values still go through.
        let ok = json!({
            "supply": { "voltage": 400, "short_circuit_ka": 10 },
            "circuits": [{ "name": "Q1", "load_a": 10, "device": { "type": "none", "rated_a": 16, "icu_ka": 6 },
              "cable": { "section_mm2": 2.5, "length_m": 20 } }]
        });
        assert!(parse(&ok).is_ok());
    }

    fn sample() -> Value {
        json!({
            "supply": { "voltage": 400, "transformer": { "kva": 630, "uk_percent": 4, "pk_w": 6500 } },
            "circuits": [
                { "name": "Q1", "load_a": 120, "phases": 3,
                  "device": { "type": "mccb", "rated_a": 160, "icu_ka": 36,
                              "ir_a": 160, "tr_s": 12, "isd_x": 8, "tsd_s": 0.2, "ii_x": 12 },
                  "cable": { "section_mm2": 70, "length_m": 40, "insulation": "XLPE", "method": "C", "pe_mm2": 35 } },
                { "name": "M1", "from": "Q1", "load_a": 14, "power_factor": 0.85,
                  "device": { "type": "mcb", "curve": "C", "rated_a": 16, "icu_ka": 10 },
                  "cable": { "section_mm2": 2.5, "length_m": 20, "pe_mm2": 2.5 } }
            ]
        })
    }

    #[test]
    fn a_pair_table_naming_no_device_id_is_said_not_ignored() {
        let plant = parse(&sample()).unwrap();
        let table = PairTable::from_csv("pairs.csv", "backup,Q1,M1,25\n").unwrap();
        let reports = evaluate_all(&plant, &TableSet::builtin(), Some(&table));
        assert!(
            reports[0]
                .assumptions
                .iter()
                .any(|a| a.contains("pairs.csv")
                    && a.contains("M1, Q1")
                    && a.contains("device id")),
            "{:?}",
            reports[0].assumptions
        );
    }

    #[test]
    fn a_branch_circuit_carries_the_drop_of_its_feeder() {
        let plant = parse(&sample()).unwrap();
        let reports = evaluate_all(&plant, &TableSet::builtin(), None);
        let drop = |i: usize| {
            reports[i]
                .rows
                .iter()
                .find(|r| r.rule == Rule::VoltageDrop)
                .unwrap()
                .clone()
        };
        let alone = |i: usize| {
            let mut one = plant.clone();
            one.circuits[i].parent = None;
            let r = evaluate_all(&one, &TableSet::builtin(), None);
            r[i].rows
                .iter()
                .find(|r| r.rule == Rule::VoltageDrop)
                .unwrap()
                .value
                .unwrap()
        };
        let (q1, m1) = (drop(0), drop(1));
        assert_eq!(
            q1.value.unwrap(),
            alone(0),
            "the feeder has nothing above it"
        );
        assert!((m1.value.unwrap() - (alone(1) + alone(0))).abs() < 1e-9);
        assert!(m1.text.contains("above it (Q1)"), "{}", m1.text);
    }

    #[test]
    fn a_drop_above_a_voltage_change_is_not_added() {
        let mut v = sample();
        // A 24 V circuit fed through a transformer from the 400 V feeder.
        v["circuits"][1]["voltage"] = json!(24);
        let plant = parse(&v).unwrap();
        let reports = evaluate_all(&plant, &TableSet::builtin(), None);
        let row = reports[1]
            .rows
            .iter()
            .find(|r| r.rule == Rule::VoltageDrop)
            .unwrap();
        assert!(!row.text.contains("above it"), "{}", row.text);
    }

    #[test]
    fn a_single_phase_branch_off_a_three_phase_feeder_gets_the_feeder_drop() {
        let mut v = sample();
        // 230 V between a phase and neutral, taken from the 400 V feeder.
        v["circuits"][1]["phases"] = json!(1);
        let plant = parse(&v).unwrap();
        assert_eq!(plant.circuits[1].design.supply, Supply::TwoWire);
        let reports = evaluate_all(&plant, &TableSet::builtin(), None);
        let row = reports[1]
            .rows
            .iter()
            .find(|r| r.rule == Rule::VoltageDrop)
            .unwrap();
        assert!(row.text.contains("above it (Q1)"), "{}", row.text);
        assert!(
            row.text
                .contains("taken from a phase of the three-phase feeder (no transformer between)"),
            "{}",
            row.text
        );
    }

    #[test]
    fn a_feeder_and_its_branch_circuit() {
        let plant = parse(&sample()).unwrap();
        assert_eq!(plant.circuits.len(), 2);
        let reports = evaluate_all(&plant, &TableSet::builtin(), None);
        let q1 = &reports[0];
        let m1 = &reports[1];
        // The branch sees less short-circuit current than the feeder start.
        assert!(
            m1.at_device.as_ref().unwrap().ik3_max_a < q1.at_device.as_ref().unwrap().ik3_max_a
        );
        // The 10 kA miniature breaker sits behind 40 m of 70 mm²: still below 10 kA?
        let bc = m1
            .rows
            .iter()
            .find(|r| r.title == "Breaking capacity")
            .unwrap();
        assert!(matches!(bc.status, Status::Pass | Status::Fail));
        // Assumptions from the defaults are carried into the report.
        assert!(m1.assumptions.iter().any(|a| a.contains("ambient")));
        // M1 hangs off Q1, so it is judged for selectivity against it.
        assert!(m1.rows.iter().any(|r| r.title == "Selectivity"));
        assert!(!q1.rows.iter().any(|r| r.title == "Selectivity"));
        assert!(q1.assumptions.iter().any(|a| a.contains("KT")));
    }

    #[test]
    fn errors_name_the_field() {
        let mut bad = sample();
        bad["circuits"][1]["from"] = json!("nowhere");
        assert!(parse(&bad).unwrap_err().contains("circuits[1].from"));
        let mut bad = sample();
        bad["circuits"][0]["device"]["type"] = json!("magic");
        assert!(parse(&bad).unwrap_err().contains("device.type"));
        let mut bad = sample();
        bad["circuits"][0]["cable"]["length_m"] = json!("long");
        assert!(parse(&bad).unwrap_err().contains("length_m"));
        let mut bad = sample();
        bad["circuits"][1]["name"] = json!("Q1");
        assert!(parse(&bad).unwrap_err().contains("used twice"));
        assert!(parse(&json!({})).unwrap_err().contains("supply"));
    }

    #[test]
    fn a_stated_supply_current_works_too() {
        let v = json!({
            "supply": { "short_circuit_ka": 10, "min_short_circuit_ka": 6 },
            "circuits": [ { "name": "A", "load_a": 10,
                "device": { "type": "mcb", "curve": "B", "rated_a": 10, "icu_ka": 6 },
                "cable": { "section_mm2": 1.5, "length_m": 10 } } ]
        });
        let plant = parse(&v).unwrap();
        let r = &evaluate_all(&plant, &TableSet::builtin(), None)[0];
        // No protective conductor given: the disconnection row is unknown, not a pass.
        let d = r.rows.iter().find(|x| x.title == "Disconnection").unwrap();
        assert_eq!(d.status, Status::Unknown);
    }
}
