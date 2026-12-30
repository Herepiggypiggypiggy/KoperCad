//! What the KOP-406 honest numbers lessons say about the program's own labels, the heat solver's accuracy
//! statement, its reference register and the limits the safety and EMC windows state, checked against the
//! code. The lesson text is the claim; these tests are the reviewer who reads it against the engines.

use crate::app::model_labels::{Model, ROWS};
use novo_cfd::cabinet::{ENCLOSURE_VALIDATED, accuracy_for};
use novo_cfd::{Fidelity, accuracy::flow_core_statement};

const LESSON_1: &str =
    include_str!("../../../../../assets/lessons/kop406-exact-or-estimate/lesson.toml");
const LESSON_2: &str =
    include_str!("../../../../../assets/lessons/kop406-validate-against-a-known-case/lesson.toml");
const LESSON_3: &str =
    include_str!("../../../../../assets/lessons/kop406-heat-and-cfd-limits/lesson.toml");
const LESSON_4: &str =
    include_str!("../../../../../assets/lessons/kop406-write-the-limits-down/lesson.toml");
const REFERENCES: &str = include_str!("../../../../novo-cfd/validation/references.txt");

#[test]
fn the_labels_lesson_one_quotes_are_the_labels_on_the_about_the_numbers_page() {
    assert_eq!(Model::Heat.label(), "model, not validated");
    assert_eq!(Model::Pfhd.label(), "model, not exact");
    assert_eq!(Model::WireLength.label(), "~ estimate");
    assert_eq!(Model::Standards.label(), "subset, not a certification");
    assert_eq!(Model::Ampacity.label(), "planning value");
    for said in [
        "model, not validated",
        "model, not exact",
        "planning value",
        "subset, not a certification",
        "the distance on the schematic plus the service loops",
    ] {
        assert!(LESSON_1.contains(said), "lesson 1 does not quote: {said}");
    }
    // The wire length row is the one the tilde answer paraphrases, and the heat row says what the lesson says.
    let length = ROWS.iter().find(|r| r.model == Model::WireLength).unwrap();
    assert!(
        length
            .text
            .contains("distance on the schematic plus the service loops")
    );
    assert!(Model::Heat.text().contains("not yet validated"));
    assert!(
        Model::Standards
            .text()
            .contains("A pass is not a certification")
    );
    assert!(Model::Pfhd.text().contains("closed-form estimate"));
}

#[test]
fn the_about_the_numbers_command_exists() {
    assert!(crate::app::workbench::app_runs("help.numbers"));
    assert!(
        novo_workflow::commands::COMMANDS
            .iter()
            .any(|c| c.id == "help.numbers" && c.label == "About the numbers")
    );
}

#[test]
fn the_register_lists_the_measured_cabinet_as_planned_and_nothing_flips_the_flag() {
    assert!(!std::hint::black_box(ENCLOSURE_VALIDATED));
    let row = REFERENCES
        .lines()
        .find(|l| l.starts_with("measured-cabinet |"))
        .expect("the register has a measured cabinet row");
    let cols: Vec<&str> = row.split('|').map(str::trim).collect();
    assert_eq!(cols[1], "measured");
    assert_eq!(
        cols[2], "planned",
        "lesson 2 says the measured cabinet is planned: {row}"
    );
    // No measured or licensed reference has passed, so the lessons' "not validated" is the truth.
    let passed = REFERENCES
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('|').map(str::trim).collect::<Vec<_>>())
        .filter(|c| c.len() > 2 && (c[1] == "measured" || c[1] == "licensed") && c[2] == "passed")
        .count();
    assert_eq!(passed, 0);
    // The kinds that never count are the ones lesson 2 names: the program's own 2D engine, a hand calculation.
    for kind in ["model_vs_model", "standard", "third_party_model"] {
        assert!(REFERENCES.contains(&format!("| {kind} |")), "{kind}");
    }
    assert!(LESSON_2.contains("planned, not done"));
}

#[test]
fn the_benchmark_lesson_two_quotes_is_the_flow_core_statement() {
    let core = flow_core_statement();
    assert!(core.headline.contains("within 1% in heat transfer"));
    assert!(core.headline.contains("not yet validated for radiation"));
    let nusselt: Vec<_> = core
        .benchmarks
        .iter()
        .filter(|b| b.name.contains("Nusselt"))
        .collect();
    assert!(nusselt.len() >= 4);
    assert!(nusselt.iter().all(|b| b.error < 0.01), "{nusselt:?}");
    for said in ["within 1 percent in heat transfer", "heated-cavity"] {
        assert!(LESSON_2.contains(said), "lesson 2 does not quote: {said}");
    }
}

#[test]
fn a_cabinet_result_is_labelled_not_validated_with_the_limits_lessons_two_and_three_quote() {
    for f in [Fidelity::Coarse, Fidelity::Medium, Fidelity::Fine] {
        let a = accuracy_for(f);
        assert!(!a.validated, "{f:?}");
        assert!(a.limits[0].starts_with("Enclosure temperatures are not yet validated"));
        assert!(a.limits[0].contains("No measured cabinet exists yet."));
        // Lesson 3: housing 4 to 5 % above the 2D engine, flat with the grid, film read 30 mm out.
        let all = a.limits.join("\n");
        assert!(all.contains("housing rise 4 to 5 % above it, flat with the grid"));
        assert!(all.contains("4 to 5 % above the 2D estimate from 1500 to 20000 cells"));
        assert!(all.contains("The film reads the air 30 mm from the device surface"));
        // Lesson 3: the mean air rise of the sealed box is 10 to 18 % below the 2D engine; air stratifies.
        assert!(all.contains("mean air rise is 10 to 18 % below it"));
        assert!(all.contains("the air stratifies"));
        // Lesson 3: a result carries the uncertainty of the loss data and boundary conditions.
        assert!(
            all.contains("uncertainty of the loss data and boundary conditions"),
            "{all}"
        );
    }
    for said in [
        "4 to 5 percent above",
        "10 to 18 percent lower",
        "30 mm",
        "loss data and the boundary conditions",
    ] {
        assert!(LESSON_3.contains(said), "lesson 3 does not quote: {said}");
    }
}

#[test]
fn the_safety_and_emc_limits_lesson_four_sends_the_learner_to_are_stated() {
    assert!(novo_safety::DISCLAIMER.starts_with("Calculation aid only, not a certification."));
    assert!(novo_safety::SIL_DISCLAIMER.contains("not SISTEMA"));
    use novo_emc::report::{Level, NOT_CHECKED};
    assert!(NOT_CHECKED.iter().any(|n| {
        n.contains("Compliance with any standard. Compliance is shown by measurement on the finished machine.")
    }));
    let labels: Vec<&str> = [Level::Fact, Level::Index, Level::Estimate]
        .iter()
        .map(|l| l.label())
        .collect();
    assert_eq!(labels, ["Rule", "Index", "Estimate"]);
    // The commands the lesson names open those windows.
    for id in [
        "check.safety",
        "check.emc",
        "revision.issue",
        "help.numbers",
    ] {
        assert!(crate::app::workbench::app_runs(id), "{id}");
    }
    assert_eq!(
        novo_emc::picture::DESIGN_AID,
        "Design aid, not a test result."
    );
    assert!(include_str!("../emc/mod.rs").contains("Not checked"));
    for said in [
        "Design aid, not a test result",
        "Not checked",
        "calculation aid",
    ] {
        assert!(LESSON_4.contains(said), "lesson 4 does not quote: {said}");
    }
}

#[test]
fn the_heat_panel_words_lessons_two_and_three_quote_are_on_the_panel() {
    use crate::app::heat::shell::Source;
    // Lesson 3: the four words that say where a shell value came from.
    assert_eq!(Source::Assumed.word(), "assumed");
    assert_eq!(Source::Catalogue.word(), "catalogue");
    assert_eq!(Source::Typed.word(), "typed by you");
    assert_eq!(Source::Measured.word(), "measured");
    for said in [
        "assumed",
        "catalogue",
        "typed by you",
        "measured",
        "today's default",
    ] {
        assert!(LESSON_3.contains(said), "lesson 3 does not quote: {said}");
    }
    let shell = include_str!("../heat/shell.rs");
    assert!(shell.contains("with no setting is today's default for the enclosure (assumed)"));
    // Lesson 2: the verdict line is Preliminary while a run goes, the tag says Model estimate, and a finished
    // run adds the heat balance line.
    let view = include_str!("../view3d/heat_view.rs");
    assert!(view.contains("\"Preliminary: \""));
    assert!(view.contains("\"Model estimate\""));
    assert!(view.contains("Model estimate, not a measurement: limits come from the parts data."));
    assert!(
        view.contains(
            "How far heat in and heat out of the cabinet are apart at the end of the run"
        )
    );
    let heat = include_str!("../heat/mod.rs");
    assert!(heat.contains("Heat balance {:.1} % off"));
    for said in ["Preliminary", "Model estimate", "Heat balance"] {
        assert!(LESSON_2.contains(said), "lesson 2 does not quote: {said}");
    }
    // Lesson 3, the accuracy-statement step: the "?" of the Heat pane says one of these two things,
    // and the limits and the missing or assumed values come after a run.
    assert!(view.contains("Checked against benchmarks."));
    assert!(view.contains("Not validated: treat it as a model, not a measurement."));
    assert!(view.contains("Missing or assumed:"));
    assert!(view.contains("statement and its limits appear here after a run."));
    for said in ["Not validated", "Checked against benchmarks"] {
        assert!(LESSON_3.contains(said), "lesson 3 does not quote: {said}");
    }
}
