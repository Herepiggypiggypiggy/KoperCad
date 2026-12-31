//! The engine gates a capstone or self-check is graded by
//! (`novo_learn::grade::GATES`), measured on the open project with the same
//! engines the shipped examples are held to. Heat is an estimate, as
//! everywhere in the program.

use std::collections::BTreeMap;

use novo_core::Project;

/// Measures the wanted gates. A gate that cannot be measured (no panel for
/// the cabinet and heat gates, no safety function, no supply for the
/// calculations) is not met.
pub(in crate::app) fn measure(project: &Project, wanted: &[String]) -> BTreeMap<String, bool> {
    wanted
        .iter()
        .map(|gate| {
            let met = match gate.as_str() {
                "checks" => checks(project),
                "safety" => safety(project),
                "cabinet" => cabinet(project).is_some_and(|(_, ok)| ok),
                "heat" => heat(project),
                "calcs" => calcs(project),
                _ => false,
            };
            (gate.clone(), met)
        })
        .collect()
}

/// The project has something drawn and the design checks report no error and
/// no warning. A blank page has nothing to check, so it does not pass.
fn checks(project: &Project) -> bool {
    project.symbols().next().is_some()
        && novo_checks::check(project)
            .iter()
            .all(|p| p.severity == novo_checks::Severity::Info)
}

/// At least one safety function, and every one has an input and an output
/// block and reaches its required level.
fn safety(project: &Project) -> bool {
    let functions = novo_checks::safety::functions(project);
    !functions.is_empty()
        && functions.iter().all(|f| {
            novo_checks::safety::missing_parts(f).is_empty()
                && novo_checks::safety::rate(project, f).met() == Some(true)
        })
}

/// The first structure with a mounting plate, and whether its cabinet gate
/// is done (fits, nothing overlaps, ducts and entries sized).
fn cabinet(project: &Project) -> Option<(novo_core::StructureId, bool)> {
    let id = project.structures().find(|s| s.plate.is_some())?.id;
    // This runs as the learner works: the smaller boxes are tried only for a cabinet small enough
    // to answer at once, else the plain "too empty" finding stays.
    let rules = novo_examples::gates::cabinet::Rules {
        search_limit: 40,
        ..Default::default()
    };
    let cell = novo_examples::gates::cabinet::cell_with(project, id, &rules);
    Some((id, cell.status == novo_examples::gates::Status::Done))
}

/// Every device with a temperature limit stays inside it in the steady
/// estimate, and at least one device has a limit.
fn heat(project: &Project) -> bool {
    use novo_thermal::bridge::{BridgeOptions, scenario_from_project};
    use novo_thermal::{Options, simulate_steady_with};
    let Some((id, _)) = cabinet(project) else {
        return false;
    };
    let Ok(bridge) = scenario_from_project(project, id, &BridgeOptions::default()) else {
        return false;
    };
    let Ok(result) = simulate_steady_with(
        &bridge.scenario,
        Options {
            bands: false,
            advice: false,
        },
    ) else {
        return false;
    };
    let margins: Vec<f64> = result.devices.iter().filter_map(|d| d.margin_k).collect();
    !margins.is_empty() && margins.iter().all(|m| *m >= 0.0)
}

/// The calculations sheet has a supply and circuits, none lacks an input,
/// every conductor was judged, none fails and every protective device's
/// breaking capacity is judged. A row that only a data sheet figure could
/// decide (let-through energy) may stay unknown.
fn calcs(project: &Project) -> bool {
    use novo_checks::calc::tables::TableSet;
    use novo_checks::calc_view::{StarterChoice, calc_sheet};
    let sheet = calc_sheet(
        project,
        &project.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    sheet.supply.is_some()
        && !sheet.circuits.is_empty()
        && sheet.needing_inputs() == 0
        && sheet.circuits.iter().all(|c| c.unchecked.is_empty())
        && sheet.failing() == 0
        && sheet.circuits.iter().all(breaking_capacity_judged)
}

/// Whether the circuit has a report and its breaking capacity is not left unknown.
fn breaking_capacity_judged(circuit: &novo_checks::calc_view::CircuitEntry) -> bool {
    use novo_checks::calc::Rule;
    use novo_checks::calc::circuit::Status;
    circuit.report.as_ref().is_some_and(|r| {
        r.rows
            .iter()
            .all(|row| row.rule != Rule::BreakingCapacity || row.status != Status::Unknown)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_project_does_not_pass_the_checks_gate() {
        let met = measure(&Project::new("blank"), &["checks".to_owned()]);
        assert_eq!(met.get("checks"), Some(&false));
    }

    #[test]
    fn a_breaking_capacity_left_unknown_is_not_judged() {
        let mut doc = novo_core::Document::new(Project::new("example"));
        novo_examples::gallery::build_example(&mut doc).expect("builds");
        let project = doc.project();
        let sheet = novo_checks::calc_view::calc_sheet(
            project,
            &project.netlist(),
            Default::default(),
            &novo_checks::calc::tables::TableSet::builtin(),
        );
        // A breaker in the example has its figures but no breaking capacity entered. Which tag
        // that is depends on what the sheet judges (an overload relay has no such row), so it is
        // found by its row.
        use novo_checks::calc::Rule;
        use novo_checks::calc::circuit::Status;
        let unknown = sheet.circuits.iter().find(|c| {
            c.report.as_ref().is_some_and(|r| {
                r.rows
                    .iter()
                    .any(|row| row.rule == Rule::BreakingCapacity && row.status == Status::Unknown)
            })
        });
        let unknown = unknown.expect("the example has a breaker with no breaking capacity");
        assert!(!breaking_capacity_judged(unknown));
    }
}
