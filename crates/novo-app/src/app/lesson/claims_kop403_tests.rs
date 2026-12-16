//! What the KOP-403 lessons (Co-design) quote, checked against the engines: the defaults of a new
//! safety function, the required level the risk graph gives, the common-cause line of 65 and the
//! score to beta steps. The norm values come from the reading notes in handoff/norms/.

use novo_checks::safety::SafetyFunction;
use novo_safety::{PerformanceLevel, beta_from_score};

#[test]
fn a_new_function_starts_as_an_emergency_stop_with_a_manual_latching_reset() {
    let f = SafetyFunction::new("Safety function 1");
    assert_eq!(f.kind, "estop");
    assert_eq!(f.reset, "manual");
    assert!(f.latching);
    assert!(!f.restart_on_reset);
    assert_eq!(f.stop_category, None, "the category step opens unticked");
    assert_eq!(f.avoidance, "P1", "the avoidance step opens unticked");
}

#[test]
fn scarcely_avoidable_serious_harm_seldom_exposed_requires_level_d() {
    let mut f = SafetyFunction::new("x");
    assert_eq!(f.required(), PerformanceLevel::C);
    f.avoidance = "P2".into();
    assert_eq!(f.severity, "S2");
    assert_eq!(f.frequency, "F1");
    assert_eq!(f.required(), PerformanceLevel::D);
}

#[test]
fn every_block_starts_at_the_common_cause_line_of_65() {
    let f = SafetyFunction::new("x");
    assert_eq!(f.blocks.len(), 3);
    assert!(f.blocks.iter().all(|b| b.ccf == 65));
}

#[test]
fn the_measures_the_common_cause_lesson_adds_up_as_it_says() {
    // ISO 13849-1:2016 annex F points, own summary in handoff/norms/iso-13849-1-2016-reading.md.
    let (separation, diversity, protection, well_tried, fmea, training, emc, other) =
        (15, 20, 15, 5, 5, 5, 25, 10);
    assert_eq!(separation + diversity + well_tried + fmea, 45);
    assert_eq!(separation + emc + protection + fmea + training, 65);
    assert_eq!(diversity + well_tried + training + other, 40);
    assert_eq!(
        separation + diversity + protection + well_tried + fmea + training + emc + other,
        100
    );
}

#[test]
fn the_score_to_beta_steps_are_the_ones_the_lesson_quotes() {
    assert_eq!(beta_from_score(34), 0.10);
    assert_eq!(beta_from_score(50), 0.05);
    assert_eq!(beta_from_score(65), 0.02);
    assert_eq!(beta_from_score(85), 0.01);
}

#[test]
fn a_high_level_drive_stop_without_two_channels_or_feedback_gets_the_findings_the_lesson_names() {
    use novo_safety::safestop::{DriveSafetyFacts, check_safe_stop};
    let facts = |two_channels, feedback_wired| DriveSafetyFacts {
        two_channels,
        feedback_wired,
        sto_response_ms: Some(20.0),
        enable_only: false,
        claims_category: 0,
        gravity_load: false,
        brake_on_safety: true,
        high_integrity: true,
        sls_limit: None,
        setup_speed: None,
    };
    assert!(check_safe_stop(&facts(true, true)).is_empty());
    let none_separate = check_safe_stop(&facts(false, true));
    assert_eq!(none_separate.len(), 1);
    assert!(none_separate[0].contains("both STO channels wired separately"));
    let no_feedback = check_safe_stop(&facts(true, false));
    assert_eq!(no_feedback.len(), 1);
    assert!(no_feedback[0].contains("STO feedback"));
}
