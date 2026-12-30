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
use novo_checks::wire_size::{Verdict, size_wires_for_drawing};
use novo_core::WireId;
use novo_core::{Cable, CableCore, CableId, ChangeSet, Document, Value, Wire};
use novo_emc::project::NOT_A_WIRE_CURRENT;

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
    // A design review project carries faults on purpose. Sizing it again (the app completes a
    // project as it opens it) would put the thinned cable back.
    if doc
        .project()
        .info()
        .properties
        .contains_key(crate::defects::PLANTED_PROPERTY)
        || BOARD_KIT.contains(&doc.project().info().name.as_str())
    {
        return Ok(ChangeSet::default());
    }
    // In the EMC example the field model reads rated currents as wire currents. A planning rating
    // is for the Calculations sheet only, so it is marked to stay out of the field.
    let emc = doc.project().info().name == crate::gallery::emc_demo::EMC_EXAMPLE_NAME;
    let mut changes = ChangeSet::default();
    for _ in 0..6 {
        let plan = {
            let project = doc.project();
            plan_inputs(project, &project.netlist(), true)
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
                            if emc && p.key == "rated_current_a" {
                                tx.set_property(id, NOT_A_WIRE_CURRENT, Some(Value::Bool(true)))?;
                            }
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
    changes.merge(&size_to_count(doc)?);
    changes.merge(&fit_blocks(doc)?);
    Ok(changes)
}

/// A section raised above can outgrow the block it lands on, so the terminals
/// are matched to their wires once more.
fn fit_blocks(doc: &mut Document) -> Result<ChangeSet, String> {
    let (_, changes) = doc
        .transact("Use larger terminal blocks", novo_checks::use_larger_blocks)
        .map_err(|e| e.to_string())?;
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
            let tables = TableSet::builtin();
            let sizes = size_wires_for_drawing(project, &netlist, &tables);
            let mut raise: BTreeMap<WireId, f64> = sizes
                .undersized()
                .filter_map(|s| Some((s.wire, s.required_mm2?)))
                .collect();
            // Protective and neutral conductors follow their raised phases.
            for c in sizes.conductors.values() {
                if c.verdict == Verdict::Undersized {
                    let next = tables.sections().iter().find(|s| **s >= c.required_mm2);
                    raise.insert(c.wire, next.copied().unwrap_or(c.required_mm2));
                }
            }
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
    changes.merge(&size_cores(doc)?);
    // Thicker wires fill the ducts further.
    let ((), more) = doc
        .transact(
            "Ducts for the wire sizes",
            crate::build::deepen_overfull_ducts,
        )
        .map_err(|e| e.to_string())?;
    changes.merge(&more);
    Ok(changes)
}

/// Brings the cores of a cable up to the wires that were raised in it, and its
/// protective core with them (IEC 60364-5-54 Table 54.2).
fn size_cores(doc: &mut Document) -> Result<ChangeSet, String> {
    let mut cables: Vec<(CableId, Vec<(usize, f64)>)> = Vec::new();
    for cable in doc.project().cables() {
        let carried = cable
            .cores
            .iter()
            .filter_map(|c| c.wire.and_then(|w| doc.project().wire(w)))
            .filter_map(|w| w.cross_section_mm2)
            .fold(0.0_f64, f64::max);
        let thin = |c: &CableCore, need: f64| c.cross_section_mm2.is_some_and(|s| s + 1e-9 < need);
        let phase = cable
            .cores
            .iter()
            .filter(|c| !c.shield && !is_protective_core(&c.name))
            .filter_map(|c| c.cross_section_mm2)
            .fold(carried, f64::max);
        if !cable
            .cores
            .iter()
            .any(|c| c.wire.is_some() && thin(c, carried))
        {
            continue;
        }
        let pe = match phase {
            s if s <= 16.0 => s,
            s if s <= 35.0 => 16.0,
            s => s / 2.0,
        };
        let raise = cable
            .cores
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.shield)
            .map(|(i, c)| {
                (
                    i,
                    c,
                    if is_protective_core(&c.name) {
                        pe
                    } else {
                        phase
                    },
                )
            })
            .filter(|(_, c, need)| thin(c, *need))
            .map(|(i, _, need)| (i, need))
            .collect();
        cables.push((cable.id, raise));
    }
    if cables.is_empty() {
        return Ok(ChangeSet::default());
    }
    let ((), changes) = doc
        .transact("Cable cores for the wire sizes", |tx| {
            for (id, raise) in &cables {
                tx.update::<Cable>(*id, |c| {
                    for (i, mm2) in raise {
                        c.cores[*i].cross_section_mm2 = Some(*mm2);
                    }
                })?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    Ok(changes)
}

fn is_protective_core(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_uppercase().as_str(),
        "PE" | "GNYE" | "GN/YE" | "GNGE" | "GN-YE" | "GNYL"
    )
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
                if key == "rated_current_a" {
                    tx.set_property(*id, NOT_A_WIRE_CURRENT, None)?;
                }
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
