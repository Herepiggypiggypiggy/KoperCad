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
    // No wire of zero length: a junction does not sit on a pin.
    let zero: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::ZeroLengthWire)
        .map(|p| p.message)
        .collect();
    assert_eq!(zero, Vec::<String>::new(), "{what}");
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
    // A note keeps inside the sheet: 2.5 mm characters, 0.6 mm of advance to the millimetre.
    for t in p.texts() {
        if let novo_core::TextContent::Literal { text } = &t.content {
            let cols = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
            let right = t.placement.offset.x + cols as f64 * t.height_mm * 0.6;
            assert!(right <= 410.0, "{what}: text ends at {right:.0} mm: {text}");
        }
    }
    for w in p.wires() {
        let pts = novo_wiring::geometry::wire_points(p, w.id).expect("routed");
        for pt in &pts {
            assert!(inside(*pt), "{what}: wire at {pt:?}");
        }
        for pair in pts.windows(2) {
            assert!(
                (pair[0].x - pair[1].x).abs() < 1e-6 || (pair[0].y - pair[1].y).abs() < 1e-6,
                "{what}: slanted wire from {:?} to {:?}",
                pair[0],
                pair[1]
            );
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
        .replace('\n', " ")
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
    // The wire that ends at the feedback link leaves the first junction of the lower rail straight
    // down: every point of it is at x = 100. The old wire ran back along the rail first.
    let feedback_wires = p
        .wires()
        .filter_map(|w| novo_wiring::geometry::wire_points(p, w.id))
        .filter(|pts| {
            pts.iter()
                .any(|q| (q.x - 100.0).abs() < 0.01 && (q.y - 128.0).abs() < 0.01)
        })
        .collect::<Vec<_>>();
    assert!(
        !feedback_wires.is_empty(),
        "a wire reaches the feedback link at (100, 128)"
    );
    for pts in feedback_wires {
        assert!(
            pts.iter().all(|q| (q.x - 100.0).abs() < 0.01),
            "the feedback wire leaves the first junction straight down: {pts:?}"
        );
    }
}

#[test]
fn the_pump_page_note_follows_the_run_command_the_drives_and_the_sensing() {
    let station = |control, vfd, plc| {
        let input = PumpStationInput {
            control,
            vfd,
            ..PumpStationInput::default()
        };
        let spec = pump_station_with(&input, &plc)
            .expect("station")
            .texts
            .parse()
            .expect("spec");
        notes(&spec)
    };
    let reads_only = PlcLink {
        run: None,
        feedback: Some("PLC.X1.FB".into()),
    };
    let text = station(novo_examples::lineup::Control::Level, false, reads_only);
    assert!(
        text.contains("only reads the pumps' running feedback"),
        "{text}"
    );
    assert!(text.contains("while any one pump runs"), "{text}");
    assert!(!text.contains("calls for the lead pump"), "{text}");
    let text = station(novo_examples::lineup::Control::Level, true, link(true));
    assert!(
        text.contains("level switches") && text.contains("line contactor"),
        "{text}"
    );
    let text = station(
        novo_examples::lineup::Control::Pressure {
            cut_in_bar: 3.0,
            cut_out_bar: 5.0,
        },
        false,
        link(false),
    );
    assert!(
        text.contains("pressure switches") && !text.contains("line contactor"),
        "{text}"
    );
}

/// The belt in the live simulation, with the controller's run command (K7) and the selector (S3)
/// worked by hand, in every combination: selecting a mode, or a reset, starts nothing; the command
/// starts the belt only when it came after the selection; in Hand the Start button works whatever
/// the command is.
#[test]
fn the_belt_starts_from_the_command_only_after_it_was_released_and_in_hand_from_start() {
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    // The controller is not part of the line: a hand switch -S9 on the controller page stands in
    // for it and feeds the same link the controller's output would.
    let row = BeltRow {
        name: "Belt".into(),
        length_m: 6.0,
        width_mm: 500.0,
        speed_m_s: 0.5,
        load_kg_per_m: 15.0,
        incline_deg: 0.0,
        support: "rollers".into(),
        drive: "dol".into(),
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
    got.line.plc = link(false);
    let mut texts = got.line.generate().expect("texts");
    texts.drawing.push_str(
        "\n[[element]]\nkind = \"feed\"\npage = \"7\"\nid = \"fx1\"\npotential = \"+24V\"\nat = [160.0, 24.0]\n\
         \n[[element]]\nkind = \"symbol\"\npage = \"7\"\nid = \"sx1\"\nsymbol = \"iec/operators/pushbutton_no\"\ntag = \"=CNV+CAB-S9\"\nat = [160.0, 72.0]\n\
         \n[[element]]\nkind = \"interruption\"\npage = \"7\"\nid = \"ix1\"\nname = \"PLC.X1.RUN\"\nat = [160.0, 120.0]\nleaves_down = true\n",
    );
    texts.wiring.push_str(
        "\n[[wire]]\npage = \"7\"\nfrom = \"fx1:1\"\nto = \"sx1:13\"\nmm2 = 0.75\n\
         \n[[wire]]\npage = \"7\"\nfrom = \"sx1:14\"\nto = \"ix1:1\"\nmm2 = 0.75\n",
    );
    let spec = texts.parse().expect("spec");
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).expect("builds");
    // "K7" below is the command relay; the hand switch -S9 gives its command.
    let op = |t: f64, device: &str, operated: bool| Step {
        t,
        action: Action::Operate {
            device: format!("=CNV+CAB-{device}"),
            pin: None,
            operated,
        },
        note: String::new(),
    };
    let coil = |t: f64, device: &str, on: bool, note: &str| Step {
        t,
        action: Action::Expect {
            check: Check::Coil {
                device: format!("=CNV+CAB-{device}"),
                on,
            },
        },
        note: note.into(),
    };
    let w = Walkthrough {
        format: 1,
        name: "belt command and selector".into(),
        description: String::new(),
        tail: 0.5,
        steps: vec![
            // Hand, command on: Start works.
            op(0.2, "S9", true),
            coil(
                0.8,
                "K10",
                false,
                "hand, command on: nothing runs by itself",
            ),
            op(1.0, "S2", true),
            op(1.3, "S2", false),
            coil(
                1.8,
                "K10",
                true,
                "hand with the command on: Start runs the belt",
            ),
            // To Auto with the command still on: the belt stops and does not come back.
            op(2.2, "S3", true),
            coil(2.8, "K6", false, "auto with the command on: not enabled"),
            coil(
                2.8,
                "K10",
                false,
                "turning to Auto does not keep or start the belt",
            ),
            // Command released: enabled; command again: the belt runs.
            op(3.2, "S9", false),
            coil(3.8, "K6", true, "the released command enables auto"),
            coil(3.8, "K10", false, "enabled alone starts nothing"),
            op(4.2, "S9", true),
            coil(4.8, "K10", true, "the command runs the belt in auto"),
            // Emergency stop: everything drops and the standing command does not restart it.
            op(5.2, "S0", true),
            coil(5.8, "K10", false, "emergency stop"),
            coil(5.8, "K6", false, "emergency stop drops the enabling"),
            op(6.2, "S0", false),
            coil(
                7.0,
                "K10",
                false,
                "reset with the command on starts nothing",
            ),
            coil(
                7.0,
                "K6",
                false,
                "reset with the command on does not enable",
            ),
            // Back in Auto, released and called again: the belt runs. Turning the selector to Hand
            // then leaves it running until Stop (the page note says so).
            op(7.2, "S3", true),
            op(7.6, "S9", false),
            coil(8.2, "K6", true, "released in auto: enabled"),
            op(8.6, "S9", true),
            coil(9.2, "K10", true, "the command runs the belt in auto again"),
            op(9.6, "S3", false),
            coil(
                10.2,
                "K10",
                true,
                "turned to Hand while running: it runs on until Stop",
            ),
        ],
    };
    let report = run(doc.project(), &w);
    let failed: Vec<String> = report
        .steps
        .iter()
        .filter(|s| s.verdict == Verdict::Fail)
        .map(|s| format!("t={} {}: {}", s.t, s.note, s.detail))
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
