//! What the safety lessons (`safety-*`) tell the learner about the Safety functions window, checked
//! against the engines. Sources the lessons rest on: ISO 13850:2006 4.1.4 and 4.1.6, IEC 60204-1:2018
//! 9.2.2 and 9.2.3.4, ISO 13849-1:2016 Annex A (see `handoff/norms/` summaries).

use novo_checks::safety::{SafetyFunction, rate};
use novo_safety::stop_findings;

fn function(severity: &str, frequency: &str, avoidance: &str) -> SafetyFunction {
    let mut f = SafetyFunction::new("Safety function 2");
    f.severity = severity.into();
    f.frequency = frequency.into();
    f.avoidance = avoidance.into();
    f
}

fn findings(f: &SafetyFunction) -> Vec<String> {
    stop_findings(&f.stop_facts())
}

/// `safety-estop-stop-categories` and `safety-reset-in-the-window`: a new function starts as a latching,
/// manually reset emergency stop with no category, and each rule the lessons break has its own line.
#[test]
fn the_stop_lessons_start_from_a_new_function_and_see_each_rule_object() {
    let mut f = SafetyFunction::new("Safety function 2");
    assert_eq!(f.kind, "estop");
    assert_eq!(f.reset, "manual");
    assert!(f.latching && !f.restart_on_reset && f.stop_category.is_none());
    // Nothing is said about the category yet: the window asks for it.
    assert!(findings(&f)[0].contains("no stop category is stated"));
    f.stop_category = Some(2);
    assert_eq!(
        findings(&f),
        ["an emergency stop works as stop category 0 or 1, never 2"]
    );
    f.stop_category = Some(1);
    assert_eq!(
        findings(&f),
        ["stop category 1 needs the stop delay or standstill monitoring time stated"]
    );
    f.stop_category = Some(0);
    assert!(findings(&f).is_empty());
    f.reset = "auto".into();
    assert_eq!(
        findings(&f),
        ["an emergency stop is reset by hand, not automatically"]
    );
    f.reset = "manual".into();
    f.restart_on_reset = true;
    assert_eq!(
        findings(&f),
        ["resetting must not restart the machine by itself; a separate start command is needed"]
    );
    f.restart_on_reset = false;
    f.latching = false;
    assert!(findings(&f)[0].contains("stays in the stopped state until it is reset by hand"));
}

/// `safety-risk-to-required-level`: the levels the lesson names for each step, ISO 13849-1 Annex A.
#[test]
fn the_risk_lesson_names_the_levels_of_the_risk_graph() {
    let level = |f: &SafetyFunction| f.required().to_string();
    // The new function: S2 F1 P1.
    let new = SafetyFunction::new("Safety function 2");
    assert_eq!(
        (
            new.severity.as_str(),
            new.frequency.as_str(),
            new.avoidance.as_str()
        ),
        ("S2", "F1", "P1")
    );
    assert_eq!(level(&new), "PL c");
    let p = project_with(&new);
    assert!(
        rate(&p, &new).required.to_string() == "PL c",
        "the window writes Required PL c"
    );
    assert_eq!(level(&function("S2", "F1", "P2")), "PL d");
    assert_eq!(level(&function("S2", "F2", "P2")), "PL e");
    assert_eq!(level(&function("S1", "F2", "P2")), "PL c");
    assert_eq!(level(&function("S1", "F2", "P1")), "PL b");
}

fn project_with(_f: &SafetyFunction) -> novo_core::Project {
    novo_core::Project::new("Claims")
}
