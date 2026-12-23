//! What the Aluminium lessons ALU-318 (hazardous areas) and ALU-321 (energy efficiency II) say,
//! read against the engines. The lesson text is the claim; these tests are the reviewer who reads
//! it against the code. Every figure a lesson quotes from the program is asserted here; every
//! figure that is plain arithmetic is asserted too, so a changed example cannot make the text wrong
//! silently. Registered in the lesson's own `assets/lessons/<id>/claims.toml`.

use std::collections::BTreeMap;

use novo_checks::calc::tables::TableSet;
use novo_checks::standards::set_info_property;
use novo_checks::{ProblemKind, check, plant, single_line};
use novo_core::{Document, Value};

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

fn device_with_tag(doc: &Document, suffix: &str) -> novo_core::DeviceId {
    doc.project()
        .devices()
        .find(|d| d.tag.to_string().ends_with(suffix))
        .unwrap_or_else(|| panic!("no device {suffix}"))
        .id
}

fn plant_messages(doc: &Document) -> Vec<String> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::PlantData)
        .map(|p| p.message)
        .collect()
}

fn near(value: f64, expected: f64, tolerance: f64) -> bool {
    (value - expected).abs() <= tolerance
}

/// alu-318-site-zone and alu-318-device-zone.
#[test]
fn the_hazardous_area_lessons_quote_the_zone_lines_the_check_writes() {
    let mut doc = pump_station();
    assert!(
        plant_messages(&doc).is_empty(),
        "the shipped example states no plant data: {:?}",
        plant_messages(&doc)
    );
    // The site zone alone: the note the lesson quotes.
    doc.transact("Plant", |tx| {
        set_info_property(tx, plant::ZONE, Some(Value::Text("1".into())))
    })
    .unwrap();
    assert!(
        plant_messages(&doc).iter().any(|m| m.contains(
            "The plant has zone 1 but no device says it sits in one: give those devices a zone"
        )),
        "{:?}",
        plant_messages(&doc)
    );
    // A device in a zone, whose part states no marking: the line the second lesson quotes. The
    // line starts with the long tag; the lesson says so.
    let m1 = device_with_tag(&doc, "FLD-M1");
    doc.transact("Zone", |tx| {
        tx.set_property(m1, "zone", Some(Value::Text("1".into())))
    })
    .unwrap();
    let msgs = plant_messages(&doc);
    assert!(
        msgs.iter()
            .any(|m| m == "=PMP+FLD-M1: in zone 1 but no Ex marking is stated on its part"),
        "{msgs:?}"
    );
    // The accepted zone values and the window label the lessons name.
    for zone in ["0", "1", "2", "20", "21", "22"] {
        assert!(plant::ZONES.contains(&zone));
    }
    let window = include_str!("../../novo-app/src/app/electrical_plant.rs");
    assert!(window.contains("\"Hazardous zone on site\""));
    assert!(window.contains("\"Plant\""));
}

/// alu-321-plate-to-kwh, alu-321-power-factor: what the single-line diagram shows for -M1 and the
/// arithmetic the two lessons do around it.
#[test]
fn the_energy_lessons_quote_the_motor_figures_the_diagram_shows() {
    let doc = pump_station();
    let project = doc.project();
    let netlist = project.netlist();
    let diagram =
        single_line::single_line(project, &netlist, &TableSet::builtin(), &BTreeMap::new());
    let m1 = diagram
        .nodes
        .iter()
        .find(|n| n.tag.ends_with("FLD-M1"))
        .expect("-M1 is a box of the single-line diagram");
    let power = m1.power_kw.value.expect("the motor states its power");
    let current = m1
        .current_a
        .value
        .expect("the diagram gives the motor a current");
    assert!(near(power, 2.2, 1e-9), "power {power}");
    // "about 4.6 A", calculated from the power with typical efficiency 0.865 and power factor 0.80.
    assert!(near(current, 4.6, 0.05), "current {current}");
    let eta_times_pf = 2200.0 / (3f64.sqrt() * 400.0 * current);
    assert!(
        near(eta_times_pf, 0.865 * 0.80, 0.003),
        "eta x pf {eta_times_pf}"
    );

    // The arithmetic of alu-321-plate-to-kwh.
    let input_kw = 2.2 / 0.865;
    assert!(near(input_kw, 2.54, 0.005));
    assert!(near(input_kw * 4000.0, 10_200.0, 50.0));
    assert!(near(2.2 * 4000.0, 8_800.0, 1e-9));
    assert!(near(1.0 - 8_800.0 / (input_kw * 4000.0), 0.14, 0.01));
    assert!(near((input_kw - 2.2) * 4000.0, 1_400.0, 30.0));

    // The arithmetic of alu-321-power-factor.
    let apparent = input_kw / 0.80;
    assert!(near(apparent, 3.18, 0.005), "S {apparent}");
    let amps_at = |pf: f64| input_kw * 1000.0 / (3f64.sqrt() * 400.0 * pf);
    assert!(near(amps_at(0.80), 4.6, 0.05));
    assert!(near(amps_at(0.95), 3.9, 0.05));
    assert!(near(1.0 - amps_at(0.95) / amps_at(0.80), 0.16, 0.005));
    let heat_ratio = (amps_at(0.95) / amps_at(0.80)).powi(2);
    assert!(near(1.0 - heat_ratio, 0.29, 0.01), "ratio {heat_ratio}");
    assert!(near(apparent / input_kw - 1.0, 0.25, 1e-9));
}

/// alu-321-load-profile, alu-321-drive-savings, alu-321-standby: the arithmetic they print.
#[test]
fn the_energy_lessons_add_up_what_they_print() {
    // load-profile: the invented year.
    // (the figures come from the energy engine: see `the_energy_lessons_quote_the_energy_tab`)
    let year = 1000.0 * 2.54 + 2000.0 * 1.757 + 1000.0 * 1.26;
    assert!(near(year, 7_310.0, 8.0));
    assert!(near(year / 8760.0, 0.83, 0.005));
    assert!(near(8760.0 * 2.54, 22_230.0, 25.0));
    let hours = [1000.0_f64, 2000.0, 1000.0, 4760.0];
    assert_eq!(hours.iter().sum::<f64>(), 8760.0);

    // drive-savings: the cube law.
    assert!(near(0.8f64.powi(3), 0.512, 1e-9));
    assert!(near(0.5f64.powi(3), 0.125, 1e-9));
    assert!(near(2.2 * 0.125, 0.275, 1e-9));

    // standby: the invented 60 W idle, and a watt a year.
    assert!(near(0.060 * 8760.0, 525.6, 1e-9));
    assert!(near(0.001 * 8760.0, 8.8, 0.05));
}

/// alu-321-load-profile, -drive-savings, -standby, -power-factor: what they read off the Energy tab
/// (Check > Calculations > Energy), on the pump station with the inputs the lessons type.
#[test]
fn the_energy_lessons_quote_the_energy_tab() {
    use novo_checks::energy::{correction_kvar, drive_case, energy_sheet, input_kw, parse_profile};
    let mut doc = pump_station();
    let m1 = device_with_tag(&doc, "FLD-M1");
    let u1 = device_with_tag(&doc, "CAB-U1");

    // power-factor: two pumps, no inputs typed, typical values.
    let sheet = energy_sheet(doc.project());
    let (p, q, s) = sheet.plate_totals();
    assert!(
        near(p, 5.07, 0.005) && near(q, 3.81, 0.005) && near(s, 6.34, 0.005),
        "{p} {q} {s}"
    );
    assert!(near(p / s, 0.80, 0.005));
    assert!(near(correction_kvar(p, p / s, 0.95), 2.1, 0.05));

    // standby: -U1 with 60 W and no motor profile counts the whole year.
    doc.transact("standby", |tx| {
        tx.set_property(u1, "standby_w", Some(Value::Float(60.0)))
    })
    .unwrap();
    let sheet = energy_sheet(doc.project());
    assert!(
        near(sheet.idle_hours, 8_760.0, 1e-9),
        "{}",
        sheet.idle_hours
    );
    assert_eq!(sheet.standby.len(), 1);
    assert!(
        near(sheet.standby[0].kwh, 526.0, 0.5),
        "{}",
        sheet.standby[0].kwh
    );

    // load-profile: the profile the lessons type into -M1.
    doc.transact("profile", |tx| {
        tx.set_property(
            m1,
            "load_profile",
            Some(Value::Text("1000@100, 2000@70, 1000@50".into())),
        )
    })
    .unwrap();
    let sheet = energy_sheet(doc.project());
    let m = sheet
        .motors
        .iter()
        .find(|m| m.tag.ends_with("FLD-M1"))
        .unwrap();
    assert!(near(m.run_hours, 4_000.0, 1e-9));
    assert!(near(m.run_kwh, 7_310.0, 5.0), "{}", m.run_kwh);
    for (load, kw) in [(1.0, 2.54), (0.7, 1.76), (0.5, 1.26)] {
        assert!(near(input_kw(2.2, m.efficiency, load), kw, 0.005));
    }
    assert!(near(m.run_kwh / 8_760.0, 0.83, 0.005));
    assert!(near(
        8_760.0 * input_kw(2.2, m.efficiency, 1.0),
        22_230.0,
        5.0
    ));

    // drive-savings: the tab's defaults, 20 % static head and 3 % drive loss.
    let prof = parse_profile("1000@100, 2000@70, 1000@50").unwrap();
    let case = drive_case(2.2, m.efficiency, &prof, 0.20, 0.03);
    assert!(
        near(case.throttle_kwh, 7_860.0, 5.0),
        "{}",
        case.throttle_kwh
    );
    assert!(near(case.drive_kwh, 5_350.0, 5.0), "{}", case.drive_kwh);
    assert!(
        near(case.saving_kwh(), 2_510.0, 5.0),
        "{}",
        case.saving_kwh()
    );
    assert!(near(
        100.0 * case.saving_kwh() / case.throttle_kwh,
        32.0,
        0.5
    ));
}
