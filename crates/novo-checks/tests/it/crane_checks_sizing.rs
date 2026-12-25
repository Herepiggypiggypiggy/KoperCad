//! Group D against the synthetic reference cases (`crane-reference-cases.json`) and their edge cases.

use novo_checks::crane::*;
use serde_json::Value;

const CASES: &str = include_str!("../data/crane-reference-cases.json");

fn case(id: &str) -> Value {
    let all: Value = serde_json::from_str(CASES).unwrap();
    all["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap_or_else(|| panic!("case {id}"))
        .clone()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn range(v: &Value) -> (f64, f64) {
    (f(&v[0]), f(&v[1]))
}

fn motor(tag: &str, unit: &str, role: Role, fast: f64, slow: Option<f64>) -> Motor {
    Motor {
        tag: tag.into(),
        unit: unit.into(),
        role,
        fast_a: Some(fast),
        slow_a: slow,
        rpm: Some(1400.0),
        ed_percent: Some(40.0),
        symbol_type: "M-TYPE-1".into(),
        nameplate_type: "M-TYPE-1".into(),
    }
}

fn breaker(tag: &str, unit: &str, rated: f64, range: (f64, f64), setting: f64) -> Breaker {
    Breaker {
        tag: tag.into(),
        rated_a: rated,
        range_a: Some(range),
        setting_a: Some(setting),
        shows_setting: true,
        protects: Protects::Unit(unit.into()),
        upstream: None,
    }
}

fn contactor(tag: &str, unit: &str, function: ContactorFunction, ac3: f64) -> Contactor {
    Contactor {
        tag: tag.into(),
        unit: unit.into(),
        function,
        ac3_a: ac3,
    }
}

fn run_d(model: &Model) -> Vec<Finding> {
    run(model, &Settings::default())
}

fn ids(findings: &[Finding]) -> Vec<(&'static str, Severity)> {
    findings.iter().map(|f| (f.check, f.severity)).collect()
}

fn t1() -> Model {
    let c = case("T1");
    let b = &c["output"]["breaker"];
    let n = c["input"]["motor_count"].as_u64().unwrap();
    let ac3 = f(&c["output"]["contactor_ac3_a"]);
    Model {
        motors: (1..=n)
            .map(|i| {
                motor(
                    &format!("-M{i}"),
                    "bridge",
                    Role::Bridge,
                    f(&c["input"]["fast_a"]),
                    Some(f(&c["input"]["slow_a"])),
                )
            })
            .collect(),
        breakers: vec![breaker(
            "-Q1",
            "bridge",
            f(&b["rated_a"]),
            range(&b["range_a"]),
            f(&c["output"]["setting_a"]),
        )],
        contactors: vec![
            contactor("-K1", "bridge", ContactorFunction::Direction, ac3),
            contactor("-K2", "bridge", ContactorFunction::Direction, ac3),
            contactor("-K3", "bridge", ContactorFunction::Slow, ac3),
            contactor("-K4", "bridge", ContactorFunction::Fast, ac3),
        ],
        ..Model::default()
    }
}

fn h1() -> Model {
    let c = case("H1");
    let b = &c["output"]["breaker"];
    Model {
        motors: vec![motor(
            "-M1",
            "hoist",
            Role::Hoist,
            f(&c["input"]["fast_a"]),
            Some(f(&c["input"]["slow_a"])),
        )],
        breakers: vec![breaker(
            "-Q1",
            "hoist",
            f(&b["rated_a"]),
            range(&b["range_a"]),
            f(&c["output"]["setting_a"]),
        )],
        contactors: vec![
            contactor("-K1", "hoist", ContactorFunction::Large, 25.0),
            contactor("-K2", "hoist", ContactorFunction::Large, 25.0),
            contactor("-K3", "hoist", ContactorFunction::Large, 25.0),
            contactor("-K4", "hoist", ContactorFunction::Small, 12.0),
        ],
        ..Model::default()
    }
}

fn drive_case(id: &str, role: Role, line_ac3: f64) -> Model {
    let c = case(id);
    let b = &c["output"]["feed_breaker"];
    let n = c["input"]["motor_count"].as_u64().unwrap();
    Model {
        motors: (1..=n)
            .map(|i| {
                motor(
                    &format!("-M{i}"),
                    "u",
                    role,
                    f(&c["input"]["rated_a"]),
                    None,
                )
            })
            .collect(),
        inverters: vec![Inverter {
            tag: "-T1".into(),
            unit: "u".into(),
            output_a: f(&c["input"]["drive_output_a"]),
            input_a: f(&c["input"]["drive_input_a"]),
        }],
        breakers: vec![breaker(
            "-Q1",
            "u",
            f(&b["rated_a"]),
            range(&b["range_a"]),
            f(&c["output"]["feed_setting_a"]),
        )],
        contactors: vec![contactor("-K1", "u", ContactorFunction::Line, line_ac3)],
        ..Model::default()
    }
}

#[test]
fn reference_cases_have_no_findings() {
    for (name, model) in [
        ("T1", t1()),
        ("H1", h1()),
        ("D1", drive_case("D1", Role::Bridge, 40.0)),
        ("S1", drive_case("S1", Role::Crab, 12.0)),
    ] {
        let findings = run_d(&model);
        assert!(findings.is_empty(), "{name}: {findings:#?}");
    }
}

#[test]
fn external_device_breakers_follow_e1() {
    let c = case("E1");
    for row in c["cases"].as_array().unwrap() {
        let amps = f(&row["current_a"]);
        let b = &row["breaker"];
        let model = Model {
            breakers: vec![Breaker {
                tag: "-Q9".into(),
                rated_a: f(&b["rated_a"]),
                range_a: Some(range(&b["range_a"])),
                setting_a: Some(amps),
                shows_setting: true,
                protects: Protects::Load(amps),
                upstream: None,
            }],
            ..Model::default()
        };
        assert!(run_d(&model).is_empty(), "{} kW", row["kw"]);
    }
}

#[test]
fn transformer_primary_follows_e2() {
    let c = case("E2");
    let p = &c["output"]["primary_breaker"];
    let mut model = Model {
        transformers: vec![ControlTransformer {
            tag: "-T9".into(),
            rated_va: f(&c["calc"]["transformer_min_va"]),
            primary_rated_a: f(&c["calc"]["primary_a"]),
            coils: vec![],
        }],
        breakers: vec![Breaker {
            tag: "-Q8".into(),
            rated_a: f(&p["rated_a"]),
            range_a: Some(range(&p["range_a"])),
            setting_a: Some(f(&c["calc"]["primary_setting_a"])),
            shows_setting: true,
            protects: Protects::Transformer("-T9".into()),
            upstream: None,
        }],
        ..Model::default()
    };
    assert!(run_d(&model).is_empty());
    model.breakers[0].setting_a = Some(14.0);
    assert_eq!(ids(&run_d(&model)), [("D08", Severity::Warning)]);
    model.breakers.clear();
    assert_eq!(ids(&run_d(&model)), [("D08", Severity::Warning)]);
}

#[test]
fn setting_bands_are_warning_then_error() {
    // T1 protects 2 x 2.6 A = 5.2 A.
    let mut m = t1();
    let try_setting = |m: &mut Model, a: f64| {
        m.breakers[0].setting_a = Some(a);
        ids(&run_d(m))
    };
    assert!(try_setting(&mut m, 5.2 * 0.95).is_empty());
    assert!(try_setting(&mut m, 5.2 * 1.10).is_empty());
    assert_eq!(try_setting(&mut m, 5.2 * 1.2), [("D01", Severity::Warning)]);
    assert_eq!(try_setting(&mut m, 5.2 * 0.9), [("D01", Severity::Warning)]);
    // 1.3 x 5.2 A = 6.76 A is also above the range top (6.3 A): D02 as well.
    assert_eq!(
        try_setting(&mut m, 5.2 * 1.3),
        [("D01", Severity::Error), ("D02", Severity::Error)]
    );
    // An adjustable breaker whose range allows it: only the ratio is wrong.
    m.breakers[0].range_a = Some((3.97, 8.0));
    assert_eq!(try_setting(&mut m, 5.2 * 1.3), [("D01", Severity::Error)]);
    m.breakers[0].range_a = Some((3.97, 6.3));
    // Below the range bottom.
    assert_eq!(
        try_setting(&mut m, 3.0),
        [("D01", Severity::Error), ("D02", Severity::Error)]
    );
}

#[test]
fn unknown_motor_current_is_reported_never_guessed() {
    let mut m = t1();
    m.motors[1].fast_a = None;
    m.motors[1].slow_a = None;
    let f = run_d(&m);
    assert!(f.iter().all(|x| x.severity == Severity::Info), "{f:#?}");
    assert!(f.iter().any(|x| x.check == "D01"));
    assert!(f.iter().any(|x| x.check == "D05"));
}

#[test]
fn contactor_rating_checks_split_error_and_rule_table() {
    let mut m = t1();
    // 9 A carries the 5.2 A it switches (no D05) but is below the 12 A minimum of the table.
    m.contactors[0].ac3_a = 9.0;
    assert_eq!(ids(&run_d(&m)), [("D06", Severity::Warning)]);
    // 4 A cannot carry 5.2 A.
    m.contactors[0].ac3_a = 4.0;
    assert_eq!(
        ids(&run_d(&m)),
        [("D05", Severity::Error), ("D06", Severity::Warning)]
    );
    // Hoist: the large contactors need 1.5 x 14 = 21 A.
    let mut h = h1();
    h.contactors[0].ac3_a = 16.0;
    assert_eq!(ids(&run_d(&h)), [("D06", Severity::Warning)]);
    // The small contactor follows the slow winding, minimum 12 A.
    let mut h = h1();
    h.contactors[3].ac3_a = 9.0;
    assert_eq!(ids(&run_d(&h)), [("D06", Severity::Warning)]);
}

#[test]
fn drive_output_split_case_d2() {
    let c = case("D2");
    let rated = f(&c["input"]["rated_a"]);
    let largest = f(&c["input"]["largest_drive_output_a"]);
    let inv = |unit: &str, tag: &str| Inverter {
        tag: tag.into(),
        unit: unit.into(),
        output_a: largest,
        input_a: 500.0,
    };
    // One drive for four 90 A motors: need 720 A.
    let one = Model {
        motors: (1..=4)
            .map(|i| motor(&format!("-M{i}"), "u", Role::Bridge, rated, None))
            .collect(),
        inverters: vec![inv("u", "-T1")],
        ..Model::default()
    };
    let findings = run_d(&one);
    assert_eq!(ids(&findings), [("D12", Severity::Warning)]);
    assert!(
        findings[0].message.contains("720"),
        "{}",
        findings[0].message
    );
    // Two drives with two motors each: need 360 A each.
    let two = Model {
        motors: (1..=4)
            .map(|i| {
                motor(
                    &format!("-M{i}"),
                    if i <= 2 { "u1" } else { "u2" },
                    Role::Bridge,
                    rated,
                    None,
                )
            })
            .collect(),
        inverters: vec![inv("u1", "-T1"), inv("u2", "-T2")],
        ..Model::default()
    };
    assert!(run_d(&two).is_empty());
}

#[test]
fn selectivity_and_main_protection() {
    let mk = |tag: &str, rated: f64, up: Option<&str>| Breaker {
        tag: tag.into(),
        rated_a: rated,
        range_a: None,
        setting_a: None,
        shows_setting: true,
        protects: Protects::Unspecified,
        upstream: up.map(Into::into),
    };
    // 63 A main, branches 16 + 16 + 25 = 57 A: fine.
    let ok = Model {
        breakers: vec![
            mk("-Q0", 63.0, None),
            mk("-Q1", 16.0, Some("-Q0")),
            mk("-Q2", 16.0, Some("-Q0")),
            mk("-Q3", 25.0, Some("-Q0")),
        ],
        ..Model::default()
    };
    assert!(run_d(&ok).is_empty());
    // 25 A main under 57 A of branches: D04 (25 < 0.6 x 57) and D03 for the 40 A branch.
    let bad = Model {
        breakers: vec![
            mk("-Q0", 25.0, None),
            mk("-Q1", 16.0, Some("-Q0")),
            mk("-Q2", 40.0, Some("-Q0")),
        ],
        ..Model::default()
    };
    assert_eq!(
        ids(&run_d(&bad)),
        [("D03", Severity::Error), ("D04", Severity::Warning)]
    );
    // Equal ratings are accepted by the default ratio 1.0; an unknown upstream tag is ignored.
    let eq = Model {
        breakers: vec![
            mk("-Q0", 16.0, None),
            mk("-Q1", 16.0, Some("-Q0")),
            mk("-Q2", 6.0, Some("-Q99")),
        ],
        ..Model::default()
    };
    assert!(run_d(&eq).is_empty());
}

#[test]
fn cable_against_protection_and_unknown_size() {
    let mut m = Model {
        breakers: vec![Breaker {
            protects: Protects::Unspecified,
            setting_a: Some(25.0),
            ..breaker("-Q1", "u", 25.0, (15.75, 25.0), 25.0)
        }],
        cables: vec![Cable {
            tag: "-W1".into(),
            cross_section_mm2: Some(2.5),
            protected_by: Some("-Q1".into()),
        }],
        ..Model::default()
    };
    assert_eq!(ids(&run_d(&m)), [("D07", Severity::Error)]);
    m.cables[0].cross_section_mm2 = Some(6.0);
    assert!(run_d(&m).is_empty());
    m.cables[0].cross_section_mm2 = Some(3.0);
    assert_eq!(ids(&run_d(&m)), [("D07", Severity::Info)]);
    m.cables[0].protected_by = None;
    assert!(run_d(&m).is_empty());
}

#[test]
fn nameplate_and_display_checks() {
    let mut m = t1();
    m.motors[0].rpm = Some(120.0);
    m.motors[0].ed_percent = Some(5.0);
    m.motors[1].nameplate_type = "M-TYPE-2".into();
    m.breakers[0].shows_setting = false;
    let got = ids(&run_d(&m));
    assert_eq!(got.iter().filter(|(c, _)| *c == "D09").count(), 2);
    assert!(got.contains(&("D10", Severity::Warning)));
    assert!(got.contains(&("D11", Severity::Warning)));
    // A fixed breaker needs no printed setting.
    let mut fixed = t1();
    fixed.breakers[0].range_a = None;
    fixed.breakers[0].setting_a = None;
    fixed.breakers[0].rated_a = 5.2;
    fixed.breakers[0].shows_setting = false;
    assert!(run_d(&fixed).is_empty());
}

#[test]
fn control_transformer_coil_load() {
    let t = |coils: Vec<CoilLoad>| Model {
        transformers: vec![ControlTransformer {
            tag: "-T9".into(),
            rated_va: 100.0,
            primary_rated_a: 0.25,
            coils,
        }],
        breakers: vec![Breaker {
            protects: Protects::Transformer("-T9".into()),
            range_a: None,
            setting_a: None,
            rated_a: 0.3,
            ..breaker("-Q8", "", 0.3, (0.3, 0.3), 0.3)
        }],
        ..Model::default()
    };
    let c = |p, h| CoilLoad {
        pull_in_va: p,
        hold_va: h,
    };
    // 60 + 5 + 5 = 70 VA.
    assert!(run_d(&t(vec![c(60.0, 6.0), c(30.0, 5.0), c(20.0, 5.0)])).is_empty());
    // 90 + 8 + 8 = 106 VA.
    assert_eq!(
        ids(&run_d(&t(vec![c(90.0, 9.0), c(40.0, 8.0), c(40.0, 8.0)]))),
        [("D08", Severity::Warning)]
    );
}

#[test]
fn severity_override_applies() {
    let mut m = t1();
    m.breakers[0].setting_a = Some(5.2 * 1.2);
    let text = DEFAULT_RULES.replace(
        "# Left empty on purpose: the catalogue defaults apply. Example: D04 = \"error\"",
        "D01 = \"info\"",
    );
    let s = Settings::parse(&text).unwrap();
    assert_eq!(ids(&run(&m, &s)), [("D01", Severity::Info)]);
}
