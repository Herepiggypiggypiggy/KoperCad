//! A pump station and a one-belt conveyor that a controller starts (PW-B-114): the new contacts
//! and pages stay inside the sheet, no symbol or wire joins another by touching, and the design
//! check finds no error.

use novo_core::{Document, Point};
use novo_examples::lineup::{
    BeltRow, LineInput, PlcLink, PumpStationInput, conveyor_from_rows, pump_station_with,
};
use novo_examples::overlap::touch_joins;
use novo_examples::pumping::duty::Scheme;
use novo_examples::spec::Spec;

fn link(feedback: bool) -> PlcLink {
    PlcLink {
        run: Some("PLC.X1.RUN".into()),
        feedback: feedback.then(|| "PLC.X1.FB".into()),
    }
}

fn line(drive: &str, plc: PlcLink) -> Spec {
    let row = BeltRow {
        name: "Belt".into(),
        length_m: 6.0,
        width_mm: 500.0,
        speed_m_s: 0.5,
        load_kg_per_m: 15.0,
        incline_deg: 0.0,
        support: "rollers".into(),
        drive: drive.into(),
        motor_kw: 0.0,
        sensor: true,
        cable_m: 12.0,
    };
    let input = LineInput {
        id: "plc".into(),
        name: "PLC".into(),
        plant: "=CNV".into(),
        short_circuit_ka: 10.0,
        start_delay_s: 3.0,
    };
    let mut got = conveyor_from_rows(&[row], &input).expect("line");
    got.line.plc = plc;
    got.line.build_spec().expect("spec")
}

fn check(what: &str, spec: &Spec) {
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, spec).unwrap_or_else(|e| panic!("{what}: {e}"));
    let errors: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.severity == novo_checks::Severity::Error)
        .map(|p| p.message)
        .collect();
    assert_eq!(errors, Vec::<String>::new(), "{what}");
    let p = doc.project();
    assert_eq!(
        touch_joins(p).len(),
        0,
        "{what}: {:?}",
        touch_joins(p)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    let inside = |a: Point| {
        a.x >= 10.0 && a.y >= 10.0 && a.x <= 410.0 && a.y <= 285.0 && (a.x <= 270.0 || a.y <= 250.0)
    };
    for w in p.wires() {
        for pt in novo_wiring::geometry::wire_points(p, w.id).expect("routed") {
            assert!(inside(pt), "{what}: wire at {pt:?}");
        }
    }
}

#[test]
fn a_one_belt_line_takes_a_run_command_and_gives_feedback() {
    for drive in ["dol", "drive"] {
        for feedback in [false, true] {
            check(&format!("{drive} {feedback}"), &line(drive, link(feedback)));
        }
    }
}

#[test]
fn every_pump_arrangement_takes_a_run_command_and_gives_feedback() {
    for (duty, standby) in [(1, 1), (2, 1), (3, 1), (2, 2)] {
        let input = PumpStationInput {
            scheme: Scheme { duty, standby },
            ..PumpStationInput::default()
        };
        let spec = pump_station_with(&input, &link(true))
            .expect("station")
            .texts
            .parse()
            .expect("spec");
        check(&format!("{duty}+{standby}"), &spec);
    }
}

fn notes(spec: &Spec) -> String {
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, spec).expect("builds");
    doc.project()
        .texts()
        .filter_map(|t| match &t.content {
            novo_core::TextContent::Literal { text } => Some(text.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_page_note_says_what_the_controller_does_and_what_the_feedback_is() {
    // Feedback without a run command: the controller does not start or stop the belt.
    let only_reads = PlcLink {
        run: None,
        feedback: Some("PLC.X1.FB".into()),
    };
    let text = notes(&line("dol", only_reads));
    assert!(
        text.contains("only reads the belt's running feedback"),
        "{text}"
    );
    assert!(!text.contains("starts and stops the belt"), "{text}");
    // A run command: the controller starts and stops it.
    let text = notes(&line("dol", link(true)));
    assert!(text.contains("starts and stops the belt"), "{text}");
    assert!(!text.contains("in fault too"), "{text}");
    // With a drive the feedback is the line contactor, closed while the drive is in fault.
    let text = notes(&line("drive", link(true)));
    assert!(
        text.contains("line contactor") && text.contains("in fault too"),
        "{text}"
    );
}

#[test]
fn parallel_pump_contacts_give_the_feedback_from_the_first_junction_of_the_lower_rail() {
    let input = PumpStationInput {
        scheme: Scheme {
            duty: 2,
            standby: 1,
        },
        ..PumpStationInput::default()
    };
    let spec = pump_station_with(&input, &link(true))
        .expect("station")
        .texts
        .parse()
        .expect("spec");
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).expect("builds");
    let p = doc.project();
    // The wire that ends at the feedback link leaves from the junction at x = 100, the first of the
    // lower rail, and is as long as the drop from the rail (24 mm), not the width of the rail.
    let longest_run_back = p
        .wires()
        .filter_map(|w| novo_wiring::geometry::wire_points(p, w.id))
        .filter(|pts| pts.len() >= 2)
        .filter(|pts| pts.iter().all(|q| (q.y - 104.0).abs() < 0.01))
        .map(|pts| (pts[pts.len() - 1].x - pts[0].x).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        (longest_run_back - 24.0).abs() < 0.01,
        "the longest wire along the lower rail is {longest_run_back} mm (one contact pitch, 24 mm)"
    );
}
