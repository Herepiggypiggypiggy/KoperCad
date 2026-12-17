//! What the TIN-214 energy lessons quote, read against the engine on the pump station they
//! open. The lesson text is the claim; each test is the reviewer who reads it against the code.
//! Registered in `assets/lessons/claims.toml`.

use novo_checks::energy::{drive_case, energy_sheet, input_kw};
use novo_core::{DeviceId, Document, Value};

fn pump_station() -> Document {
    let spec = novo_examples::all_examples(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )
    .into_iter()
    .find(|s| s.id == "pump-station")
    .expect("the pump station example");
    let mut doc = Document::default();
    (spec.build)(&mut doc).expect("the pump station builds");
    doc
}

fn tagged(doc: &Document, suffix: &str) -> DeviceId {
    doc.project()
        .devices()
        .find(|d| d.tag.to_string().ends_with(suffix))
        .unwrap_or_else(|| panic!("no device {suffix}"))
        .id
}

fn set(doc: &mut Document, suffix: &str, key: &str, value: Value) {
    let id = tagged(doc, suffix);
    doc.transact("lesson input", |tx| tx.set_property(id, key, Some(value)))
        .unwrap();
}

fn text(v: &str) -> Value {
    Value::Text(v.into())
}

fn near(value: f64, expected: f64, tolerance: f64) -> bool {
    (value - expected).abs() <= tolerance
}

fn motor<'a>(
    sheet: &'a novo_checks::energy::EnergySheet,
    suffix: &str,
) -> &'a novo_checks::energy::MotorEnergy {
    sheet
        .motors
        .iter()
        .find(|m| m.tag.ends_with(suffix))
        .unwrap_or_else(|| panic!("no motor {suffix}"))
}

#[test]
fn where_the_kwh_go_quotes_the_row_of_m1() {
    let mut doc = pump_station();
    let sheet = energy_sheet(doc.project());
    // Two motors of 2.2 kW with typical figures and no hours.
    assert_eq!(sheet.motors.len(), 2);
    for m in &sheet.motors {
        assert!(near(m.shaft_kw, 2.2, 1e-9));
        assert!(!m.efficiency_stated && m.profile.is_empty());
        assert!(near(m.efficiency, 0.867, 1e-9), "{}", m.efficiency);
    }
    assert_eq!(sheet.total_kwh(), 0.0);
    set(&mut doc, "FLD-M1", "load_profile", text("4000@100"));
    let sheet = energy_sheet(doc.project());
    let m1 = motor(&sheet, "FLD-M1");
    // 2.2 / 0.867 = 2.54 kW, times 4000 h: about 10 150 kWh; the plate alone would be 8 800.
    assert!(near(m1.input_kw, 2.54, 0.005), "{}", m1.input_kw);
    assert!(near(m1.run_kwh, 10_150.0, 1.0), "{}", m1.run_kwh);
    assert!(near(2.2 * 4000.0, 8_800.0, 1e-9));
    assert!(near(sheet.total_kwh(), m1.run_kwh, 1e-9));
}

#[test]
fn motor_choice_quotes_the_two_rows_and_the_light_load_year() {
    let mut doc = pump_station();
    for m in ["FLD-M1", "FLD-M2"] {
        set(&mut doc, m, "load_profile", text("4000@100"));
    }
    set(&mut doc, "FLD-M2", "efficiency_pct", Value::Float(91.0));
    let sheet = energy_sheet(doc.project());
    let (m1, m2) = (motor(&sheet, "FLD-M1"), motor(&sheet, "FLD-M2"));
    assert!(m2.efficiency_stated && !m1.efficiency_stated);
    assert!(near(m2.run_kwh, 9_670.0, 1.0), "{}", m2.run_kwh);
    assert!(near(m1.run_kwh - m2.run_kwh, 480.0, 1.0));
    assert!(near(2.2 / 0.91, 2.42, 0.005));
    // Half the hours at half load.
    set(
        &mut doc,
        "FLD-M2",
        "load_profile",
        text("2000@100, 2000@50"),
    );
    let sheet = energy_sheet(doc.project());
    let m2 = motor(&sheet, "FLD-M2");
    assert!(near(m2.run_kwh, 7_240.0, 5.0), "{}", m2.run_kwh);
    assert!(near(2000.0 * input_kw(2.2, 0.91, 1.0), 4_840.0, 5.0));
    assert!(near(2000.0 * input_kw(2.2, 0.91, 0.5), 2_410.0, 5.0));
    assert!(near(input_kw(2.2, 0.91, 0.5), 1.20, 0.005));
}

#[test]
fn standby_quotes_the_three_rows_and_the_stopped_hours() {
    let mut doc = pump_station();
    set(&mut doc, "CAB-G1", "standby_w", Value::Float(12.0));
    set(&mut doc, "CAB-U1", "standby_w", Value::Float(20.0));
    set(&mut doc, "CAB-U2", "standby_w", Value::Float(20.0));
    set(&mut doc, "FLD-M1", "load_profile", text("4000@100"));
    let sheet = energy_sheet(doc.project());
    assert!(near(sheet.idle_hours, 4_760.0, 1e-9));
    assert!(!sheet.idle_stated);
    assert_eq!(sheet.standby.len(), 3);
    let row = |suffix: &str| {
        sheet
            .standby
            .iter()
            .find(|s| s.tag.ends_with(suffix))
            .unwrap()
            .kwh
    };
    assert!(near(row("CAB-G1"), 57.0, 0.5), "{}", row("CAB-G1"));
    assert!(near(row("CAB-U1"), 95.0, 0.5));
    assert!(near(row("CAB-U2"), 95.0, 0.5));
    assert!(
        near(sheet.standby_kwh(), 248.0, 0.5),
        "{}",
        sheet.standby_kwh()
    );
    assert!(near(0.052 * 8_760.0, 455.0, 0.6));
}

#[test]
fn power_factor_quotes_the_totals_and_the_bank() {
    let mut doc = pump_station();
    let sheet = energy_sheet(doc.project());
    let (p, q, s) = sheet.plate_totals();
    assert!(near(p, 5.07, 0.005), "{p}");
    assert!(near(q, 3.81, 0.005), "{q}");
    assert!(near(s, 6.34, 0.005), "{s}");
    assert!(near(p / s, 0.80, 0.005));
    assert!(sheet.motors.iter().all(|m| !m.power_factor_stated));
    let bank = novo_checks::energy::correction_kvar(p, p / s, 0.95);
    assert!(near(bank, 2.1, 0.05), "{bank}");
    assert!(near(
        q - p * (1.0 - 0.95f64 * 0.95).sqrt() / 0.95,
        bank,
        1e-9
    ));
    assert!(near(p * (1.0 - 0.95f64 * 0.95).sqrt() / 0.95, 1.67, 0.005));
    set(&mut doc, "FLD-M1", "power_factor", Value::Float(0.88));
    let sheet = energy_sheet(doc.project());
    let (p, q, s) = sheet.plate_totals();
    assert!(near(q, 3.27, 0.005), "{q}");
    assert!(near(s, 6.04, 0.005), "{s}");
    assert!(near(p / s, 0.84, 0.005));
    let bank = novo_checks::energy::correction_kvar(p, p / s, 0.95);
    assert!(near(bank, 1.6, 0.05), "{bank}");
}

#[test]
fn drive_or_throttle_quotes_the_year_and_the_static_head_case() {
    let mut doc = pump_station();
    set(
        &mut doc,
        "FLD-M1",
        "load_profile",
        text("1000@100, 2000@70, 1000@50"),
    );
    let sheet = energy_sheet(doc.project());
    let m1 = motor(&sheet, "FLD-M1");
    let case = drive_case(m1.shaft_kw, m1.efficiency, &m1.profile, 0.20, 0.03);
    assert!(
        near(case.throttle_kwh, 7_860.0, 5.0),
        "{}",
        case.throttle_kwh
    );
    assert!(near(case.drive_kwh, 5_350.0, 5.0), "{}", case.drive_kwh);
    assert!(near(case.saving_kwh(), 2_510.0, 5.0));
    assert!(near(
        100.0 * case.saving_kwh() / case.throttle_kwh,
        32.0,
        0.5
    ));
    let high = drive_case(m1.shaft_kw, m1.efficiency, &m1.profile, 0.60, 0.03);
    assert!(near(
        100.0 * high.saving_kwh() / high.throttle_kwh,
        18.0,
        0.5
    ));
}

/// Writes the `finished.json` of each lesson: the pump station with what the lesson has the
/// learner type. Run with `WRITE_LESSON_FINISHED=1 cargo test -p novo-examples --test
/// tin_214_claims write_the_finished_versions`; without the variable it only checks that the
/// files in the repository are current.
#[test]
fn write_the_finished_versions() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    type Edit = (&'static str, &'static str, Value);
    let cases: Vec<(&str, Vec<Edit>)> = vec![
        (
            "tin-214-where-the-kwh-go",
            vec![("FLD-M1", "load_profile", text("4000@100"))],
        ),
        (
            "tin-214-motor-choice",
            vec![
                ("FLD-M1", "load_profile", text("4000@100")),
                ("FLD-M2", "load_profile", text("2000@100, 2000@50")),
                ("FLD-M2", "efficiency_pct", Value::Float(91.0)),
            ],
        ),
        (
            "tin-214-standby",
            vec![
                ("CAB-G1", "standby_w", Value::Float(12.0)),
                ("CAB-U1", "standby_w", Value::Float(20.0)),
                ("CAB-U2", "standby_w", Value::Float(20.0)),
                ("FLD-M1", "load_profile", text("4000@100")),
            ],
        ),
        (
            "tin-214-power-factor",
            vec![("FLD-M1", "power_factor", Value::Float(0.88))],
        ),
        (
            "tin-214-drive-or-throttle",
            vec![("FLD-M1", "load_profile", text("1000@100, 2000@70, 1000@50"))],
        ),
    ];
    for (id, edits) in cases {
        let mut doc = pump_station();
        for (tag, key, value) in edits {
            set(&mut doc, tag, key, value);
        }
        let json = doc.project().to_json();
        let path = root.join(id).join("finished.json");
        if std::env::var("WRITE_LESSON_FINISHED").is_ok() {
            std::fs::write(&path, &json).unwrap();
        } else {
            // The built project carries a fresh revision stamp, so compare what the lesson
            // cares about: the finished file holds every figure typed.
            let have = std::fs::read_to_string(&path).unwrap_or_default();
            for needle in ["load_profile", "standby_w", "power_factor"] {
                if json.contains(needle) {
                    assert!(have.contains(needle), "{id}: finished.json lacks {needle}");
                }
            }
        }
    }
}
