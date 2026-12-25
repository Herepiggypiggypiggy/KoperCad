//! Calculation-complete examples (walk row AC-12).
//!
//! The Calculations sheet and its learn gate need wire lengths, device ratings, breaking capacity
//! and a trip curve. A shipped example is meant to open with a complete sheet, so every example
//! build ends with [`complete`]: it fills what the drawing leaves open with planning values from
//! `novo_checks::calc_plan`. Each such value is an ESTIMATE and says so in a `<key>_basis`
//! property (`estimated`) beside it; values the drawing or its routing already carries are left
//! alone. The Aluminium capstone lesson keeps its own copy of the project with these inputs
//! stripped, so its Calculations gate still starts open.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_plan::{BASIS_SUFFIX, Target, plan_inputs};
use std::collections::BTreeMap;

use novo_checks::sections_for_rating;
use novo_checks::wire_size::size_wires;
use novo_core::WireId;
use novo_core::{ChangeSet, Document, Value, Wire};

/// The building kit's two boards stay as the board generator writes them. With planning values
/// their 2.5 mm² protective conductors fail the adiabatic check, which takes 0.1 s for a breaker
/// with no let-through energy stated; that needs maker data, not a planning value.
pub const BOARD_KIT: [&str; 2] = [
    "Apartment board, one phase (example)",
    "House board with charger and heat pump, three phases (example)",
];

/// Fills the open calculation inputs of the project with estimated planning values. Runs the plan
/// a few times, because a rating planned in one pass sizes the wires of the next.
pub fn complete(doc: &mut Document) -> Result<(), String> {
    complete_tracked(doc).map(|_| ())
}

/// [`complete`], returning what it changed, for a caller that records changes for saving.
pub fn complete_tracked(doc: &mut Document) -> Result<ChangeSet, String> {
    if BOARD_KIT.contains(&doc.project().info().name.as_str()) {
        return Ok(ChangeSet::default());
    }
    let mut changes = complete_with(doc, true)?;
    changes.merge(&size_to_count(doc)?);
    Ok(changes)
}

/// Raises every drawn section that the wire sizing calls too small once the
/// circuits sharing its duct are counted: the examples and generated
/// projects are sized by the same function that checks them. Only for
/// projects KoperCAD has just drawn, never for a person's own wires.
fn size_to_count(doc: &mut Document) -> Result<ChangeSet, String> {
    let mut changes = ChangeSet::default();
    if doc.project().info().name == crate::gallery::emc_demo::EMC_EXAMPLE_NAME {
        return Ok(changes);
    }
    // A larger wire can move a run's verdict, so look again.
    for _ in 0..4 {
        let raise: Vec<(WireId, f64)> = {
            let project = doc.project();
            let netlist = project.netlist();
            let mut raise: BTreeMap<WireId, f64> =
                size_wires(project, &netlist, &TableSet::builtin())
                    .undersized()
                    .filter_map(|s| Some((s.wire, s.required_mm2?)))
                    .collect();
            for (wire, mm2) in sections_for_rating(project, &netlist) {
                let have = raise.entry(wire).or_insert(mm2);
                *have = have.max(mm2);
            }
            raise.into_iter().collect()
        };
        if raise.is_empty() {
            break;
        }
        let ((), more) = doc
            .transact("Wire sizes for the circuits in each duct", |tx| {
                for (wire, mm2) in &raise {
                    tx.update::<Wire>(*wire, |w| w.cross_section_mm2 = Some(*mm2))?;
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        changes.merge(&more);
    }
    Ok(changes)
}

fn complete_with(doc: &mut Document, ratings: bool) -> Result<ChangeSet, String> {
    // The EMC example keeps its device ratings: the EMC field model reads them as wire currents
    // and the ALU-311 lesson quotes the resulting numbers.
    let emc = doc.project().info().name == crate::gallery::emc_demo::EMC_EXAMPLE_NAME;
    let ratings = ratings && !emc;
    let mut changes = ChangeSet::default();
    for _ in 0..6 {
        let plan = {
            let project = doc.project();
            plan_inputs(project, &project.netlist(), ratings)
        };
        if plan.is_empty() {
            break;
        }
        let ((), more) = doc
            .transact("Planning values for the calculations", |tx| {
                for p in &plan {
                    let basis = format!("{}{BASIS_SUFFIX}", p.key);
                    let estimated = Some(Value::Text("estimated".to_owned()));
                    match p.target {
                        Target::Project => tx.set_info(|info| {
                            info.properties.insert(p.key.into(), p.value.clone());
                            info.properties.insert(basis.clone(), "estimated".into());
                        })?,
                        Target::Device(id) => {
                            tx.set_property(id, p.key, Some(p.value.clone()))?;
                            tx.set_property(id, &basis, estimated)?;
                        }
                        Target::Wire(id) if p.key == "cross_section_mm2" => {
                            if let Value::Float(mm2) = p.value {
                                tx.update::<Wire>(id, |w| w.cross_section_mm2 = Some(mm2))?;
                                tx.set_property(id, &basis, estimated)?;
                            }
                        }
                        Target::Wire(id) => {
                            tx.set_property(id, p.key, Some(p.value.clone()))?;
                            tx.set_property(id, &basis, estimated)?;
                        }
                    }
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        changes.merge(&more);
    }
    Ok(changes)
}

/// Takes the planning values back out: every property marked `<key>_basis = estimated` (and a wire
/// section marked the same way) is removed together with its mark, so the project is as the
/// example's own drawing left it. A capstone or self-check graded by the Calculations gate starts
/// from this copy and the learner supplies the numbers.
pub fn strip(doc: &mut Document) -> Result<(), String> {
    use novo_core::{Device, DeviceId, WireId};
    let estimated = |props: &novo_core::Properties| -> Vec<String> {
        props
            .iter()
            .filter(|(k, v)| {
                k.ends_with(BASIS_SUFFIX) && matches!(v, Value::Text(t) if t == "estimated")
            })
            .map(|(k, _)| k[..k.len() - BASIS_SUFFIX.len()].to_owned())
            .collect()
    };
    let project = doc.project();
    let devices: Vec<(DeviceId, Vec<String>)> = project
        .devices()
        .map(|d: &Device| (d.id, estimated(&d.properties)))
        .filter(|(_, k)| !k.is_empty())
        .collect();
    let wires: Vec<(WireId, Vec<String>)> = project
        .wires()
        .map(|w| (w.id, estimated(&w.properties)))
        .filter(|(_, k)| !k.is_empty())
        .collect();
    let info = estimated(&project.info().properties);
    doc.transact("Remove the planning values", |tx| {
        for (id, keys) in &devices {
            for key in keys {
                tx.set_property(*id, key, None)?;
                tx.set_property(*id, format!("{key}{BASIS_SUFFIX}"), None)?;
            }
        }
        for (id, keys) in &wires {
            for key in keys {
                if key == "cross_section_mm2" {
                    tx.update::<Wire>(*id, |w| w.cross_section_mm2 = None)?;
                } else {
                    tx.set_property(*id, key, None)?;
                }
                tx.set_property(*id, format!("{key}{BASIS_SUFFIX}"), None)?;
            }
        }
        if !info.is_empty() {
            tx.set_info(|i| {
                for key in &info {
                    i.properties.remove(key);
                    i.properties.remove(&format!("{key}{BASIS_SUFFIX}"));
                }
            })?;
        }
        Ok(())
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}
