//! Claims of the ALU-309 lessons (docs/learning/CURRICULUM.md): the numbers the drives and motors
//! lessons quote from Simulate > Motor at variable frequency and from the Starting table of
//! Check > Calculations, for the pump motor `=PMP+FLD-M1` of the pump-station example. Every
//! value is compared as the window prints it (the same rounding as its table).

use crate::app::motor_freq::{Params, View, compute};
use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_core::{Document, Project};

fn build(id: &str) -> Document {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == id)
        .expect("the example is registered");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    doc
}

fn view(boost_v: f64, quadratic: bool, limit_percent: f64) -> View {
    let doc = build("pump-station");
    let project = doc.project();
    let netlist = project.netlist();
    let motor = project
        .symbols()
        .find(|s| novo_sim::is_motor(s))
        .expect("the pump station has a motor");
    let (m, _) = novo_sim::network::motor_of(project, &netlist, motor.id).unwrap();
    let p = Params {
        base_hz: 0.0,
        boost_v,
        quadratic,
        limit_percent,
        max_hz: 100.0,
        cooling_percent: 40.0,
    };
    compute(&m, &[], &p).unwrap()
}

/// One table row as the window prints it: volts, rated point, breakdown, within limit, flux.
fn row(v: &View, hz: f64) -> String {
    let r = v
        .rows
        .iter()
        .find(|r| (r.frequency_hz - hz).abs() < 0.01)
        .unwrap_or_else(|| panic!("no {hz} Hz row"));
    let rated = match (r.rated_torque_rpm, r.rated_torque_current_a) {
        (Some(rpm), Some(a)) => format!("{rpm:.0} rpm, {a:.1} A"),
        _ => "triangle".to_owned(),
    };
    let standstill = if r.breakdown_reachable {
        ""
    } else {
        " (at standstill)"
    };
    format!(
        "{:.0} V | {rated} | bd {:.0}{standstill} | lim {:.0} | flux {:.2} | {:?}",
        r.volts_ll, r.breakdown_nm, r.current_limited_nm, r.flux_pu, r.region
    )
}

#[test]
fn alu309_torque_by_frequency_quotes_the_nameplate_line_and_three_rows() {
    let v = view(0.0, false, 150.0);
    let m = &v.motor;
    assert_eq!(m.poles(), 4);
    assert_eq!(format!("{:.0}", m.rated_v_ll()), "400");
    assert_eq!(format!("{:.0}", m.rated_hz()), "50");
    assert_eq!(format!("{:.1}", m.rated_torque_nm()), "14.8");
    assert_eq!(format!("{:.0}", m.rated_rpm()), "1419");
    assert_eq!(format!("{:.1}", v.rated_current_a), "4.6");
    assert_eq!(
        row(&v, 50.0),
        "400 V | 1419 rpm, 4.6 A | bd 63 | lim 24 | flux 0.96 | ConstantFlux"
    );
    assert_eq!(
        row(&v, 60.0),
        "400 V | 1681 rpm, 5.0 A | bd 50 | lim 21 | flux 0.80 | FieldWeakening"
    );
    // 87 Hz keeps no rated torque point at the 150 % limit: the table shows the triangle.
    assert!(row(&v, 87.0).contains("triangle"), "{}", row(&v, 87.0));
}

#[test]
fn alu309_pump_curve_quotes_the_straight_and_the_squared_law() {
    let straight = view(0.0, false, 150.0);
    assert!(row(&straight, 30.0).starts_with("240 V | 812 rpm, 4.7 A | bd 41 | lim 23"));
    let squared = view(0.0, true, 150.0);
    assert!(row(&squared, 30.0).starts_with("144 V | triangle | bd 15 | lim 12"));
    assert!(row(&squared, 20.0).starts_with("64 V | triangle | bd 4 | lim 4"));
    assert!(row(&squared, 10.0).starts_with("16 V | triangle | bd 1 | lim 1"));
    assert!(row(&squared, 50.0).starts_with("400 V | 1419 rpm, 4.6 A"));
    // The pump asks for the square of the speed: (3/5)^2, (2/5)^2 and (1/5)^2 of 14.8 N m.
    let rated = squared.motor.rated_torque_nm();
    assert_eq!(format!("{:.1}", rated * 0.36), "5.3");
    assert_eq!(format!("{:.1}", rated * 0.16), "2.4");
    assert_eq!(format!("{:.1}", rated * 0.04), "0.6");
    // At 30 Hz the squared law keeps more than twice what the pump asks; at 10 Hz about as much.
    let at = |hz: f64| squared.rows.iter().find(|r| r.frequency_hz == hz).unwrap();
    assert!(at(30.0).current_limited_nm > 2.0 * rated * 0.36);
    assert!(at(20.0).current_limited_nm > rated * 0.16);
    assert!(at(10.0).current_limited_nm < 2.0 * rated * 0.04);
}

#[test]
fn alu309_slow_speed_quotes_the_low_rows_with_and_without_boost() {
    let plain = view(0.0, false, 150.0);
    assert!(row(&plain, 5.0).starts_with("40 V | triangle | bd 7 (at standstill) | lim 7"));
    assert!(row(&plain, 10.0).starts_with("80 V | triangle | bd 14 | lim 14"));
    assert!(plain.motor.rated_torque_nm() > 2.0 * plain.rows[1].breakdown_nm);
    let boosted = view(20.0, false, 150.0);
    assert!(row(&boosted, 5.0).starts_with("56 V | triangle | bd 14 (at standstill)"));
    assert!(row(&boosted, 10.0).starts_with("92 V | 195 rpm, 4.8 A | bd 19"));
    // Above 30 Hz the boost changes nothing.
    assert_eq!(row(&boosted, 30.0), row(&plain, 30.0));
}

#[test]
fn alu309_current_limit_quotes_where_rated_torque_survives() {
    let hundred = view(0.0, false, 100.0);
    let held: Vec<f64> = hundred
        .rows
        .iter()
        .filter(|r| r.rated_torque_rpm.is_some())
        .map(|r| r.frequency_hz)
        .collect();
    assert_eq!(held, vec![50.0]);
    for (hz, lim) in [(50.0, "15"), (87.0, "10"), (100.0, "9")] {
        assert!(
            row(&hundred, hz).contains(&format!("lim {lim} ")),
            "{hz} Hz: {}",
            row(&hundred, hz)
        );
    }
    let double = view(0.0, false, 200.0);
    assert!(row(&double, 10.0).contains("triangle"));
    assert!(row(&double, 20.0).contains("rpm"));
    assert!(row(&double, 87.0).starts_with("400 V | 2334 rpm, 7.0 A"));
    assert!(row(&double, 100.0).starts_with("400 V | 2612 rpm, 8.2 A"));
    assert_eq!(format!("{:.1}", 8.2 / double.rated_current_a), "1.8");
}

#[test]
fn alu309_starting_methods_quotes_the_extract_fan_motor() {
    let doc = build("ventilation-unit");
    let p = doc.project();
    let sheet = calc_sheet(
        p,
        &p.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    // The supply fan -M11 is fed by a drive; the extract fan -M12 starts direct on line.
    let first = sheet
        .starters
        .iter()
        .find(|s| s.tag == "=VNT+FLD-M12")
        .expect("the extract fan starter");
    let st = first.starting.as_ref().unwrap_or_else(|| {
        panic!(
            "starting study: missing {:?} notes {:?}",
            first.missing, first.notes
        )
    });
    assert_eq!(st.chosen.method.label(), "Direct on line");
    let line = |label: &str| {
        let o = st
            .compared
            .iter()
            .find(|o| o.method.label() == label)
            .unwrap_or_else(|| panic!("no {label}"));
        format!(
            "{:.1}x | {:.0} % | {}",
            o.line_x_in,
            o.torque_pct,
            if o.ok() { "passes" } else { "fails" }
        )
    };
    assert_eq!(line("Direct on line"), "6.4x | 229 % | passes");
    assert_eq!(line("Star-delta"), "2.2x | 79 % | passes");
    assert_eq!(line("Soft starter"), "3.0x | 51 % | passes");
    assert_eq!(line("Drive"), "1.1x | 150 % | passes");
    let dol = st
        .compared
        .iter()
        .find(|o| o.method.label() == "Direct on line")
        .unwrap();
    assert_eq!(format!("{:.2}", dol.line_a), "29.09");
}

#[test]
fn alu309_starting_methods_the_arrow_follows_the_start_method_property() {
    let mut doc = build("ventilation-unit");
    let motor = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "=VNT+FLD-M12")
        .expect("the extract fan motor")
        .id;
    doc.transact("star-delta", |tx| {
        tx.set_property(
            motor,
            "start_method",
            Some(novo_core::Value::Text("star-delta".into())),
        )
    })
    .unwrap();
    let p = doc.project();
    let sheet = calc_sheet(
        p,
        &p.netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let st = sheet
        .starters
        .iter()
        .find(|s| s.tag == "=VNT+FLD-M12")
        .and_then(|s| s.starting.as_ref())
        .unwrap();
    assert_eq!(st.chosen.method.label(), "Star-delta");
    assert_eq!(format!("{:.1}x", st.chosen.line_x_in), "2.2x");
    assert_eq!(format!("{:.0} %", st.chosen.torque_pct), "79 %");
}
