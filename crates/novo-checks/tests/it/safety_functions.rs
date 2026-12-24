//! SAFE-2: safety functions bound to project devices raise Problems when
//! the achieved PL is below the required one, and say what is unbound.

use novo_checks::safety::{
    B10D_CYCLES, Basis, FUNCTIONS_KEY, PartRef, Role, SafetyFunction, encode, functions, rate,
};
use novo_checks::standards::set_info_property;
use novo_checks::{ProblemKind, check};
use novo_core::*;

fn project_with_devices() -> Document {
    let mut doc = Document::default();
    doc.transact("Devices", |tx| {
        let tag = |t: &str| DeviceTag::parse(t).unwrap();
        let s1 = tx.add_device(tag("-S1"), "Emergency stop")?;
        tx.set_property(s1, B10D_CYCLES, Some(Value::Float(1.0e6)))?;
        let k1 = tx.add_device(tag("-K1"), "Contactor")?;
        tx.set_property(k1, B10D_CYCLES, Some(Value::Float(2.0e6)))?;
        tx.add_device(tag("-K9"), "Relay without data")?;
        Ok(())
    })
    .unwrap();
    doc
}

fn store(doc: &mut Document, list: &[SafetyFunction]) {
    doc.transact("Safety functions", |tx| {
        set_info_property(tx, FUNCTIONS_KEY, encode(list))
    })
    .unwrap();
}

fn bound(f: &mut SafetyFunction, role: Role, tag: &str) {
    let block = f.blocks.iter_mut().find(|b| b.role == role).unwrap();
    block.channel1 = vec![PartRef {
        name: tag.into(),
        device: Some(tag.into()),
        basis: Basis::B10d,
        value: None,
        response_ms: None,
    }];
}

fn kinds(doc: &Document) -> Vec<ProblemKind> {
    check(doc.project()).into_iter().map(|p| p.kind).collect()
}

#[test]
fn a_project_without_functions_is_silent() {
    let doc = project_with_devices();
    assert!(!kinds(&doc).iter().any(|k| matches!(
        k,
        ProblemKind::SafetyLevelNotMet | ProblemKind::SafetyBinding
    )));
}

#[test]
fn functions_round_trip_through_the_project() {
    let mut doc = project_with_devices();
    let f = SafetyFunction::new("Guard door");
    store(&mut doc, std::slice::from_ref(&f));
    assert_eq!(functions(doc.project()), vec![f]);
    store(&mut doc, &[]);
    assert!(functions(doc.project()).is_empty());
}

#[test]
fn a_missing_device_and_missing_data_are_reported_as_binding_problems() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("E-stop");
    bound(&mut f, Role::Sensor, "-S77");
    bound(&mut f, Role::Logic, "-K9");
    bound(&mut f, Role::Actuator, "-K1");
    store(&mut doc, &[f.clone()]);
    let binding: Vec<String> = check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SafetyBinding)
        .map(|p| p.message)
        .collect();
    assert!(binding.iter().any(|m| m.contains("-S77")), "{binding:?}");
    assert!(
        binding.iter().any(|m| m.contains("no B10d or MTTFd")),
        "{binding:?}"
    );
    // Not rated while parts are unresolved, so no level problem yet.
    assert!(rate(doc.project(), &f).total.is_none());
    assert!(!kinds(&doc).contains(&ProblemKind::SafetyLevelNotMet));
}

#[test]
fn a_weak_function_fails_its_requirement_and_marks_the_bound_devices() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("E-stop");
    f.severity = "S2".into();
    f.frequency = "F2".into();
    f.avoidance = "P2".into();
    for b in &mut f.blocks {
        b.category = "B".into();
        b.dc_percent = 0.0;
        b.ccf = 0;
    }
    bound(&mut f, Role::Sensor, "-S1");
    bound(&mut f, Role::Actuator, "-K1");
    f.blocks[1].channel1 = vec![PartRef {
        name: "Relay".into(),
        device: None,
        basis: Basis::Mttfd,
        value: Some(10.0),
        response_ms: None,
    }];
    store(&mut doc, &[f.clone()]);
    let rating = rate(doc.project(), &f);
    assert_eq!(rating.met(), Some(false));
    let problems = check(doc.project());
    let p = problems
        .iter()
        .find(|p| p.kind == ProblemKind::SafetyLevelNotMet)
        .expect("level problem");
    assert!(p.message.contains("requires PL e"), "{}", p.message);
    assert_eq!(p.at.len(), 2, "both bound devices are marked");
}

#[test]
fn a_strong_function_meets_a_modest_requirement() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("Guard");
    f.severity = "S1".into();
    f.frequency = "F1".into();
    f.avoidance = "P1".into();
    bound(&mut f, Role::Sensor, "-S1");
    bound(&mut f, Role::Actuator, "-K1");
    for b in &mut f.blocks {
        b.category = "3".into();
        b.dc_percent = 99.0;
        b.ccf = 70;
    }
    f.blocks[1].channel1 = vec![PartRef {
        name: "Relay".into(),
        device: None,
        basis: Basis::Mttfd,
        value: Some(100.0),
        response_ms: None,
    }];
    store(&mut doc, &[f.clone()]);
    assert_eq!(rate(doc.project(), &f).met(), Some(true));
    assert!(!kinds(&doc).contains(&ProblemKind::SafetyLevelNotMet));
}

#[test]
fn an_own_value_not_typed_yet_is_unrated_not_the_best_class() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("Guard");
    bound(&mut f, Role::Sensor, "-S1");
    bound(&mut f, Role::Actuator, "-K1");
    // Chosen "own value" on a part whose device does have data: still unrated.
    f.blocks[0].channel1[0].value = Some(0.0);
    f.blocks[1].channel1 = vec![PartRef {
        name: "Relay".into(),
        device: None,
        basis: Basis::Mttfd,
        value: Some(100.0),
        response_ms: None,
    }];
    store(&mut doc, &[f.clone()]);
    let rating = rate(doc.project(), &f);
    assert!(rating.total.is_none());
    let messages: Vec<String> = check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SafetyBinding)
        .map(|p| p.message)
        .collect();
    assert!(
        messages.iter().any(|m| m.contains("not entered yet")),
        "{messages:?}"
    );
}

#[test]
fn a_tag_on_two_devices_says_so() {
    let mut doc = project_with_devices();
    doc.transact("Duplicate", |tx| {
        tx.add_device(DeviceTag::parse("-S1").unwrap(), "Second S1")?;
        Ok(())
    })
    .unwrap();
    let mut f = SafetyFunction::new("Guard");
    bound(&mut f, Role::Sensor, "-S1");
    store(&mut doc, &[f]);
    let messages: Vec<String> = check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SafetyBinding)
        .map(|p| p.message)
        .collect();
    assert!(
        messages.iter().any(|m| m.contains("matches 2 devices")),
        "{messages:?}"
    );
}

#[test]
fn out_of_range_duty_is_unrated_not_infinitely_reliable() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("Guard");
    f.cycle_s = 0.0;
    bound(&mut f, Role::Sensor, "-S1");
    store(&mut doc, &[f.clone()]);
    assert!(rate(doc.project(), &f).total.is_none());
    assert!(
        check(doc.project())
            .iter()
            .any(|p| p.kind == ProblemKind::SafetyBinding && p.message.contains("out of range"))
    );
}

#[test]
fn unreadable_stored_text_is_reported_and_undo_restores_the_functions() {
    let mut doc = project_with_devices();
    let f = SafetyFunction::new("Guard");
    store(&mut doc, std::slice::from_ref(&f));
    doc.transact("Break", |tx| {
        set_info_property(tx, FUNCTIONS_KEY, Some(Value::Text("{not json".into())))
    })
    .unwrap();
    assert!(novo_checks::safety::unreadable(doc.project()));
    assert!(
        check(doc.project())
            .iter()
            .any(|p| p.message.contains("cannot be read"))
    );
    doc.undo().unwrap();
    assert!(!novo_checks::safety::unreadable(doc.project()));
    assert_eq!(functions(doc.project()), vec![f]);
}

#[test]
fn a_label_the_method_does_not_know_is_not_rated_and_is_a_problem() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("Odd labels");
    f.severity = "S9".into();
    f.blocks[1].category = "9".into();
    store(&mut doc, std::slice::from_ref(&f));
    let rating = rate(doc.project(), &f);
    assert!(rating.total.is_none(), "nothing is rated");
    assert_eq!(rating.met(), None);
    let messages: Vec<String> = check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SafetyBinding)
        .map(|p| p.message)
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("severity \"S9\"") && m.contains("not rated")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("category") && m.contains("\"9\"")),
        "{messages:?}"
    );
}

#[test]
fn a_function_with_no_blocks_says_so() {
    let mut doc = project_with_devices();
    let mut f = SafetyFunction::new("Empty");
    f.blocks.clear();
    store(&mut doc, std::slice::from_ref(&f));
    let messages: Vec<String> = check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SafetyBinding)
        .map(|p| p.message)
        .collect();
    assert!(
        messages.iter().any(|m| m.contains("no blocks")),
        "{messages:?}"
    );
}

// ---- IEC 62061 route and stop side (lane D) ----

fn messages(doc: &Document, kind: ProblemKind) -> Vec<String> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == kind)
        .map(|p| p.message)
        .collect()
}

fn bound_function() -> SafetyFunction {
    let mut f = SafetyFunction::new("E-stop");
    bound(&mut f, Role::Sensor, "-S1");
    bound(&mut f, Role::Logic, "-K1");
    bound(&mut f, Role::Actuator, "-K1");
    f.stop_category = Some(0);
    f
}

#[test]
fn the_sil_route_rates_and_reports_against_the_required_sil() {
    let mut doc = project_with_devices();
    let mut f = bound_function();
    f.route = "sil".into();
    f.required_sil = Some(3);
    store(&mut doc, &[f.clone()]);
    let r = rate(doc.project(), &f);
    assert!(r.sil_route);
    let total = r.sil_total.as_ref().expect("rated");
    assert!(total.pfh > 0.0);
    assert_eq!(r.met(), Some(total.sil >= r.required_sil));
    // Category 3 blocks with 90 percent DC: one block per role, each rated.
    assert!(r.sil_blocks.iter().all(|b| b.is_some()));
    // Requiring SIL 3 of one-channel-per-role data is not met by every part
    // list, so the message names the route and says estimate when it fails.
    for m in messages(&doc, ProblemKind::SafetyLevelNotMet) {
        assert!(m.contains("IEC 62061") && m.contains("estimate"), "{m}");
    }
}

#[test]
fn a_tougher_required_sil_cannot_be_easier_to_meet() {
    let mut doc = project_with_devices();
    let mut f = bound_function();
    f.route = "sil".into();
    f.required_sil = Some(0);
    store(&mut doc, &[f.clone()]);
    assert_eq!(rate(doc.project(), &f).met(), Some(true));
    f.required_sil = Some(3);
    f.blocks[1].category = "B".into();
    f.blocks[1].dc_percent = 0.0;
    store(&mut doc, &[f.clone()]);
    assert_eq!(rate(doc.project(), &f).met(), Some(false));
    assert!(
        messages(&doc, ProblemKind::SafetyLevelNotMet)
            .iter()
            .any(|m| m.contains("requires SIL 3"))
    );
}

#[test]
fn stop_side_problems_are_raised_for_emergency_stops() {
    let mut doc = project_with_devices();
    let mut f = bound_function();
    f.stop_category = Some(2);
    f.reset = "auto".into();
    f.latching = false;
    store(&mut doc, &[f]);
    let m = messages(&doc, ProblemKind::SafetyBinding).join("|");
    assert!(m.contains("never 2"), "{m}");
    assert!(m.contains("reset by hand"), "{m}");
    assert!(m.contains("latching"), "{m}");
}

#[test]
fn a_correct_emergency_stop_raises_no_stop_problem_and_other_functions_none() {
    let mut doc = project_with_devices();
    let f = bound_function();
    let mut g = SafetyFunction::new("Other");
    g.kind = "other".into();
    g.stop_category = None;
    store(&mut doc, &[f, g]);
    let m = messages(&doc, ProblemKind::SafetyBinding).join("|");
    assert!(!m.contains("stop category"), "{m}");
    assert!(!m.contains("reset"), "{m}");
}

#[test]
fn old_stored_functions_without_the_new_fields_still_read() {
    let mut doc = project_with_devices();
    let json = r#"[{"name":"Old","severity":"S2","frequency":"F1","avoidance":"P1","days":220.0,"hours":16.0,"cycle_s":600.0,"blocks":[]}]"#;
    doc.transact("old", |tx| {
        set_info_property(tx, FUNCTIONS_KEY, Some(Value::Text(json.into())))
    })
    .unwrap();
    let list = functions(doc.project());
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].route, "pl");
    assert_eq!(list[0].kind, "other");
    assert!(list[0].latching);
}

#[test]
fn a_bound_part_says_when_to_replace_it_and_a_category_2_block_its_test_interval() {
    let mut doc = project_with_devices();
    // Duty: 220 days x 16 h at one cycle per 600 s = 21,120 operations a year.
    // -S1 has B10d 1e6: wear-out 47 y, replaced at the 20 y mission.
    let mut f = SafetyFunction::new("Guard door");
    f.days = 220.0;
    f.hours = 16.0;
    f.cycle_s = 600.0;
    bound(&mut f, Role::Sensor, "-S1");
    f.blocks
        .iter_mut()
        .find(|b| b.role == Role::Sensor)
        .unwrap()
        .category = "2".into();
    store(&mut doc, std::slice::from_ref(&f));
    let r = rate(doc.project(), &functions(doc.project())[0]);
    let sensor = r.blocks.iter().find(|b| b.role == Role::Sensor).unwrap();
    assert!(
        sensor
            .wear_out
            .iter()
            .any(|w| w.contains("replace at 20 y")),
        "{:?}",
        sensor.wear_out
    );
    // 6 demands an hour: a test at least every 6 s.
    let t = sensor
        .test_interval_s
        .expect("category 2 has a test interval");
    assert!((t - 6.0).abs() < 1e-6, "{t}");
    // Other categories have none.
    let others = r.blocks.iter().filter(|b| b.role != Role::Sensor);
    assert!(others.into_iter().all(|b| b.test_interval_s.is_none()));
}
