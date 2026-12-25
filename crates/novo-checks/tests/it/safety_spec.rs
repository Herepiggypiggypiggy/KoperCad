//! Safety requirements specification of a function against its design.

use novo_checks::safety::{
    B10D_CYCLES, Basis, FUNCTIONS_KEY, PartRef, RESPONSE_MS, Role, SafetyFunction, encode,
    functions, rate,
};
use novo_checks::safety_spec::{Spec, Weight, findings};
use novo_checks::standards::set_info_property;
use novo_checks::{ProblemKind, check};
use novo_core::*;

fn doc() -> Document {
    let mut doc = Document::default();
    doc.transact("Devices", |tx| {
        let tag = |t: &str| DeviceTag::parse(t).unwrap();
        for (t, n) in [
            ("-S1", "Emergency stop"),
            ("-K1", "Contactor"),
            ("-K2", "Relay"),
        ] {
            let d = tx.add_device(tag(t), n)?;
            tx.set_property(d, B10D_CYCLES, Some(Value::Float(2.0e6)))?;
            tx.set_property(d, RESPONSE_MS, Some(Value::Float(10.0)))?;
        }
        Ok(())
    })
    .unwrap();
    doc
}

fn bind(f: &mut SafetyFunction, role: Role, tag: &str) {
    let b = f.blocks.iter_mut().find(|b| b.role == role).unwrap();
    b.channel1 = vec![PartRef {
        name: tag.into(),
        device: Some(tag.into()),
        basis: Basis::B10d,
        value: None,
        response_ms: None,
    }];
}

fn complete_spec() -> Spec {
    Spec {
        hazard: "Entanglement at the conveyor".into(),
        trigger: "Emergency stop pressed".into(),
        inputs: vec!["-S1".into()],
        outputs: vec!["-K1".into()],
        reaction: "All motors lose power".into(),
        fault_reaction: "Output stays off".into(),
        required_pl: "c".into(),
        required_sil: None,
        stop_category: Some(0),
        response_ms: Some(100.0),
        stop_time_s: Some(5.0),
        reset: "manual".into(),
        restart_on_reset: false,
        modes: vec!["automatic".into(), "setup".into()],
        ..Spec::default()
    }
}

fn function() -> SafetyFunction {
    let mut f = SafetyFunction::new("E-stop");
    bind(&mut f, Role::Sensor, "-S1");
    bind(&mut f, Role::Logic, "-K2");
    bind(&mut f, Role::Actuator, "-K1");
    f.stop_category = Some(0);
    f.spec = Some(complete_spec());
    f
}

fn texts(d: &Document, f: &SafetyFunction) -> Vec<String> {
    findings(d.project(), f, &rate(d.project(), f))
        .unwrap()
        .into_iter()
        .map(|x| x.text)
        .collect()
}

#[test]
fn a_function_without_a_spec_is_not_judged() {
    let d = doc();
    let mut f = function();
    f.spec = None;
    assert!(findings(d.project(), &f, &rate(d.project(), &f)).is_none());
}

#[test]
fn an_agreeing_spec_has_no_findings() {
    let d = doc();
    let f = function();
    assert_eq!(texts(&d, &f), Vec::<String>::new());
}

#[test]
fn an_empty_spec_lists_what_is_missing() {
    let d = doc();
    let mut f = function();
    f.spec = Some(Spec::default());
    let t = texts(&d, &f).join("|");
    for want in [
        "hazard",
        "trigger",
        "no input",
        "no output",
        "reaction is not",
        "no operating mode",
        "required PL",
        "stop category is not stated",
        "reset is not",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
}

#[test]
fn stop_category_and_reset_must_agree_with_the_design() {
    let d = doc();
    let mut f = function();
    f.stop_category = Some(1);
    f.stop_delay_s = Some(10.0);
    f.reset = "auto".into();
    let t = texts(&d, &f).join("|");
    assert!(
        t.contains("spec says stop category 0, the function is set to 1"),
        "{t}"
    );
    assert!(t.contains("longer than"), "{t}");
    assert!(t.contains("spec says manual reset"), "{t}");
}

#[test]
fn restart_on_reset_is_a_conflict() {
    let d = doc();
    let mut f = function();
    f.restart_on_reset = true;
    assert!(
        texts(&d, &f)
            .iter()
            .any(|t| t.contains("restarts the machine on reset"))
    );
    let mut f = function();
    f.kind = "estop".into();
    f.spec.as_mut().unwrap().restart_on_reset = true;
    assert!(texts(&d, &f).iter().any(|t| t.contains("must not restart")));
}

#[test]
fn inputs_and_outputs_follow_the_bound_blocks() {
    let d = doc();
    let mut f = function();
    f.spec.as_mut().unwrap().inputs = vec!["-S1".into(), "-S9".into()];
    f.spec.as_mut().unwrap().outputs = vec!["-K2".into()];
    let t = texts(&d, &f).join("|");
    assert!(t.contains("input -S9 is not a device"), "{t}");
    assert!(
        t.contains("output -K2 is in the spec but not in a actuator") || t.contains("output -K2"),
        "{t}"
    );
    assert!(
        t.contains("-k1 is bound in a actuator block but not listed as output"),
        "{t}"
    );
    // Plain names are not compared with devices.
    f.spec.as_mut().unwrap().inputs = vec!["Door switch".into()];
    assert!(!texts(&d, &f).join("|").contains("input"));
}

#[test]
fn the_level_is_compared_with_the_rating_and_the_risk_graph() {
    let d = doc();
    let mut f = function();
    f.severity = "S2".into();
    f.frequency = "F2".into();
    f.avoidance = "P2".into();
    // Risk graph needs e; the spec asks for c.
    assert!(
        texts(&d, &f)
            .iter()
            .any(|t| t.contains("lower than the PL e"))
    );
    // A spec above what the weak design achieves.
    for b in &mut f.blocks {
        b.category = "B".into();
        b.dc_percent = 0.0;
        b.ccf = 0;
    }
    f.spec.as_mut().unwrap().required_pl = "e".into();
    assert!(
        texts(&d, &f)
            .iter()
            .any(|t| t.contains("but the spec requires PL e"))
    );
}

#[test]
fn spec_findings_reach_the_problems_list_and_round_trip() {
    let mut d = doc();
    let mut f = function();
    f.spec.as_mut().unwrap().trigger.clear();
    d.transact("Safety functions", |tx| {
        set_info_property(tx, FUNCTIONS_KEY, encode(std::slice::from_ref(&f)))
    })
    .unwrap();
    assert_eq!(functions(d.project()), vec![f]);
    let found: Vec<_> = check(d.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::SafetyBinding && p.message.contains("specification"))
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        findings(
            d.project(),
            &functions(d.project())[0],
            &rate(d.project(), &functions(d.project())[0])
        )
        .unwrap()
        .iter()
        .all(|x| x.weight == Weight::Missing)
    );
}

#[test]
fn a_function_stored_without_a_spec_keeps_its_old_form() {
    let mut f = SafetyFunction::new("x");
    f.spec = None;
    let json = serde_json::to_string(&f).unwrap();
    assert!(!json.contains("spec"));
    let back: SafetyFunction = serde_json::from_str(&json).unwrap();
    assert!(back.spec.is_none());
}
