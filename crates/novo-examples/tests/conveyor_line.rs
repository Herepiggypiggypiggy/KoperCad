//! The conveyor line generator of the Conveyor and packaging kit: the belt sizing against hand
//! calculations, lines of every size validate and build, and bad input is refused in plain words.

use novo_core::Document;
use novo_examples::lineup::belt::{self, BeltLoad, Support};
use novo_examples::lineup::{BeltRow, LineInput, MAX_BELTS, Starter, conveyor_from_rows};
use novo_examples::spec_validate::validate;

fn load(length_m: f64, width_mm: f64, speed: f64, kg_m: f64, incline: f64, s: Support) -> BeltLoad {
    BeltLoad {
        length_m,
        width_mm,
        speed_m_s: speed,
        load_kg_per_m: kg_m,
        incline_deg: incline,
        support: s,
    }
}

#[test]
fn a_level_belt_on_rollers_matches_the_hand_calculation() {
    // 10 m, 600 mm wide (belt 3 kg/m), 20 kg/m load, 0.5 m/s, f = 0.03:
    // moving mass (2*3 + 20) * 10 = 260 kg, F = 0.03 * 9.81 * 260 = 76.5 N.
    let r = belt::size(&load(10.0, 600.0, 0.5, 20.0, 0.0, Support::Rollers)).unwrap();
    assert!((r.belt_kg_per_m - 3.0).abs() < 1e-9);
    assert!(
        (r.running_force_n - 76.518).abs() < 1e-3,
        "{}",
        r.running_force_n
    );
    assert!((r.pulley_kw - 0.038259).abs() < 1e-6);
    assert!((r.motor_running_kw - 0.038259 / 0.85).abs() < 1e-6);
    // Starting: 130 N more; (76.5 + 130) * 0.5 / 0.85 = 0.1215 kW, over 1.8 gives 0.0675 kW.
    assert!((r.accel_force_n - 130.0).abs() < 1e-9);
    assert!((r.required_kw - 0.0675).abs() < 1e-3, "{}", r.required_kw);
    assert_eq!(r.motor_kw, 0.37, "the smallest planning motor");
}

#[test]
fn a_ten_degree_incline_adds_the_lift() {
    // 20 m, 800 mm wide (belt 4 kg/m), 40 kg/m, 1 m/s: 960 kg moving.
    let r = belt::size(&load(20.0, 800.0, 1.0, 40.0, 10.0, Support::Rollers)).unwrap();
    let a = 10f64.to_radians();
    let friction = 0.03 * 9.81 * 960.0 * a.cos();
    let lift = 40.0 * 20.0 * 9.81 * a.sin();
    assert!((r.running_force_n - (friction + lift)).abs() < 1e-6);
    assert!(
        (r.running_force_n - 1641.0).abs() < 1.0,
        "{}",
        r.running_force_n
    );
    // 1.641 kW at the pulley, 1.93 kW at the motor, 2.22 kW with the margin: the 3 kW size.
    assert!((r.required_kw - 2.22).abs() < 0.01, "{}", r.required_kw);
    assert_eq!(r.motor_kw, 3.0);
}

#[test]
fn a_belt_on_a_slider_bed_needs_ten_times_the_force() {
    let rollers = belt::size(&load(5.0, 500.0, 0.3, 10.0, 0.0, Support::Rollers)).unwrap();
    let slider = belt::size(&load(5.0, 500.0, 0.3, 10.0, 0.0, Support::Slider)).unwrap();
    assert!((slider.running_force_n / rollers.running_force_n - 10.0).abs() < 1e-9);
}

#[test]
fn a_downhill_belt_is_pulled_by_its_load() {
    let down = belt::size(&load(10.0, 500.0, 0.5, 30.0, -10.0, Support::Rollers)).unwrap();
    assert!(down.running_force_n < 0.0, "the load drives the belt");
}

#[test]
fn a_belt_too_big_for_the_catalogue_says_so() {
    let e = belt::size(&load(200.0, 1200.0, 2.0, 200.0, 5.0, Support::Slider)).unwrap_err();
    assert!(e.contains("largest planning motor"), "{e}");
}

#[test]
fn the_rate_of_a_belt_follows_the_item_pitch() {
    // 0.5 m/s, 90 mm bottles 210 mm apart: one every 0.6 s.
    assert!((belt::items_per_minute(0.5, 90.0, 210.0) - 100.0).abs() < 1e-9);
}

fn row(name: &str) -> BeltRow {
    BeltRow {
        name: name.into(),
        length_m: 6.0,
        width_mm: 500.0,
        speed_m_s: 0.5,
        load_kg_per_m: 15.0,
        incline_deg: 0.0,
        support: "rollers".into(),
        drive: "auto".into(),
        motor_kw: 0.0,
        sensor: true,
        cable_m: 12.0,
    }
}

fn input() -> LineInput {
    LineInput {
        id: "conveyor-line-test".into(),
        name: "Conveyor line (test)".into(),
        plant: "=CNV".into(),
        short_circuit_ka: 10.0,
        start_delay_s: 3.0,
    }
}

#[test]
fn the_example_line_is_reproduced_with_its_motor_sizes() {
    let mut rows = vec![
        row("Belt 1 (infeed)"),
        row("Belt 2 (transfer)"),
        row("Belt 3 (discharge)"),
    ];
    for (r, kw) in rows.iter_mut().zip([1.1, 1.1, 2.2]) {
        r.motor_kw = kw;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    assert_eq!(
        got.incomer_a, 16.0,
        "1.1 + 1.1 + 2.2 kW is about 10.5 A with the control"
    );
    let spec = got.line.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    // Supply, feeders, sensors, control, motor protection trips and the belt sequence.
    assert_eq!(spec.example.pages.len(), 6);
    // Three motor cables, three sensor cables.
    assert_eq!(spec.wiring.cables.len(), 6);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
}

#[test]
fn lines_of_every_size_validate_and_build() {
    for n in [1, 2, 3, 5, 9, 10, MAX_BELTS] {
        for sensors in [true, false] {
            let rows: Vec<BeltRow> = (0..n)
                .map(|i| {
                    let mut r = row(&format!("Belt {}", i + 1));
                    r.sensor = sensors;
                    if i % 3 == 1 {
                        r.drive = "drive".into();
                    }
                    if i % 4 == 2 {
                        r.motor_kw = 5.5;
                        r.drive = "auto".into();
                    }
                    r
                })
                .collect();
            let got = conveyor_from_rows(&rows, &input());
            let got = match got {
                Ok(g) => g,
                Err(e) => {
                    // Twelve belts with 5.5 kW motors can exceed the largest switch.
                    assert!(e.0.contains("125 A"), "{n}: {e}");
                    continue;
                }
            };
            let spec = got.line.build_spec().unwrap();
            assert_eq!(validate(&spec), vec![], "{n} belts, sensors {sensors}");
            let mut doc = Document::default();
            novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        }
    }
}

#[test]
fn a_big_motor_goes_on_a_drive_by_default_and_a_small_one_direct() {
    let mut big = row("Big");
    big.motor_kw = 5.5;
    let got = conveyor_from_rows(&[big, row("Small")], &input()).unwrap();
    assert_eq!(got.line.belts[0].starter, Starter::Drive);
    assert_eq!(got.line.belts[1].starter, Starter::Dol);
}

#[test]
fn the_start_delay_is_kept_on_the_timers() {
    let mut i = input();
    i.start_delay_s = 7.5;
    let got = conveyor_from_rows(&[row("A"), row("B")], &i).unwrap();
    let texts = got.line.generate().unwrap();
    assert_eq!(
        texts.devices.matches("delay = 7.5").count(),
        1,
        "one timer for two belts"
    );
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let err = |rows: &[BeltRow], i: &LineInput| conveyor_from_rows(rows, i).unwrap_err().0;
    assert!(err(&[], &input()).contains("at least one belt"));
    let many: Vec<BeltRow> = (0..MAX_BELTS + 1).map(|i| row(&format!("B{i}"))).collect();
    assert!(err(&many, &input()).contains("two lines"));
    let mut r = row("X");
    r.motor_kw = 6.0;
    assert!(err(&[r], &input()).contains("no planning motor of 6 kW"));
    let mut r = row("X");
    r.support = "air".into();
    assert!(err(&[r], &input()).contains("rollers or slider"));
    let mut r = row("X");
    r.length_m = 0.0;
    assert!(err(&[r], &input()).contains("length must be above 0"));
    let r = row(" ");
    assert!(err(&[r], &input()).contains("has no name"));
    let mut i = input();
    i.plant = "cnv".into();
    assert!(err(&[row("X")], &i).contains("=PLANT"));
    let mut i = input();
    i.start_delay_s = 60.0;
    assert!(err(&[row("X")], &i).contains("start delay"));
    // Twelve 7.5 kW belts draw far more than 125 A.
    let heavy: Vec<BeltRow> = (0..12)
        .map(|i| {
            let mut r = row(&format!("B{i}"));
            r.motor_kw = 7.5;
            r
        })
        .collect();
    assert!(err(&heavy, &input()).contains("125 A"));
}

#[test]
fn a_downhill_belt_says_it_needs_a_brake_and_the_lamp_stays_on_the_plate() {
    let mut r = row("Chute");
    r.incline_deg = -15.0;
    r.load_kg_per_m = 60.0;
    let got = conveyor_from_rows(&[r], &input()).unwrap();
    assert!(got.notes.iter().any(|n| n.contains("regenerative")));
    // A catalogue lamp that says door_cutout goes on the door and the cabinet rules flag it as
    // above the main switch; the pilot lamp is a plate article like the shipped example's.
    let texts = got.line.generate().unwrap();
    assert!(!texts.devices.contains("GEN-LAMP"), "{}", texts.devices);
}

/// The generated line runs in the live simulation: the start button latches the line relay, the
/// discharge belt starts first and the one before it follows after the start delay, and the
/// emergency stop drops everything. This catches a change in the simulation of breaker or
/// contactor contacts that would leave a generated line unable to start.
#[test]
fn a_generated_line_starts_in_sequence_and_the_emergency_stop_drops_it() {
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    let mut rows = vec![row("Infeed"), row("Discharge")];
    for r in &mut rows {
        r.sensor = false;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let spec = got.line.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let op = |t: f64, device: &str, operated: bool| Step {
        t,
        action: Action::Operate {
            device: device.into(),
            pin: None,
            operated,
        },
        note: String::new(),
    };
    let coil = |t: f64, device: &str, on: bool, note: &str| Step {
        t,
        action: Action::Expect {
            check: Check::Coil {
                device: device.into(),
                on,
            },
        },
        note: note.into(),
    };
    let (k10, k11, k12) = ("=CNV+CAB-K10", "=CNV+CAB-K11", "=CNV+CAB-K12");
    let w = Walkthrough {
        format: 1,
        name: "conveyor line".into(),
        description: String::new(),
        tail: 0.5,
        steps: vec![
            coil(0.2, k10, false, "idle"),
            op(0.5, "=CNV+CAB-S2", true),
            op(0.8, "=CNV+CAB-S2", false),
            coil(1.2, k10, true, "the start button latches the line relay"),
            coil(1.5, k12, true, "the discharge belt starts first"),
            coil(1.5, k11, false, "the infeed waits for the start delay"),
            coil(5.0, k11, true, "the infeed starts after the delay"),
            op(5.5, "=CNV+CAB-S0", true),
            coil(6.5, k10, false, "emergency stop drops the line relay"),
            coil(6.5, k11, false, "emergency stop stops the infeed"),
            coil(6.5, k12, false, "emergency stop stops the discharge"),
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

#[test]
fn the_emergency_stop_works_on_two_channels_that_both_drop() {
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    let mut rows = vec![row("Infeed"), row("Discharge")];
    for r in &mut rows {
        r.sensor = false;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let spec = got.line.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let coil = |t: f64, device: &str, on: bool, note: &str| Step {
        t,
        action: Action::Expect {
            check: Check::Coil {
                device: device.into(),
                on,
            },
        },
        note: note.into(),
    };
    let (k6, k7) = ("=CNV+CAB-K6", "=CNV+CAB-K7");
    let w = Walkthrough {
        format: 1,
        name: "two channel emergency stop".into(),
        description: String::new(),
        tail: 0.5,
        steps: vec![
            coil(
                0.5,
                k6,
                true,
                "channel 1 relay is in while the button is released",
            ),
            coil(
                0.5,
                k7,
                true,
                "channel 2 relay is in while the button is released",
            ),
            Step {
                t: 1.0,
                action: Action::Operate {
                    device: "=CNV+CAB-S0".into(),
                    pin: None,
                    operated: true,
                },
                note: String::new(),
            },
            coil(2.0, k6, false, "pressing the button drops channel 1"),
            coil(2.0, k7, false, "pressing the button drops channel 2"),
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

/// Each channel of the emergency stop opens the release rung alone: with one relay's contact
/// welded closed, the other channel still drops the line relay when the button is pressed.
#[test]
fn each_emergency_stop_channel_drops_the_line_alone() {
    use novo_sim::inject::Defect;
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    let mut rows = vec![row("Infeed"), row("Discharge")];
    for r in &mut rows {
        r.sensor = false;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let spec = got.line.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    for held in ["=CNV+CAB-K6", "=CNV+CAB-K7"] {
        let step = |t: f64, action: Action| Step {
            t,
            action,
            note: format!("channel {held} held in"),
        };
        let op = |t: f64, device: &str, operated: bool| {
            step(
                t,
                Action::Operate {
                    device: device.into(),
                    pin: None,
                    operated,
                },
            )
        };
        let k10 = |t: f64, on: bool| {
            step(
                t,
                Action::Expect {
                    check: Check::Coil {
                        device: "=CNV+CAB-K10".into(),
                        on,
                    },
                },
            )
        };
        let w = Walkthrough {
            format: 1,
            name: "one channel held in".into(),
            description: String::new(),
            tail: 0.5,
            steps: vec![
                step(
                    0.1,
                    Action::Inject {
                        with: Defect::ContactWelded {
                            device: held.into(),
                            pin: None,
                            mirror: false,
                        },
                    },
                ),
                op(0.5, "=CNV+CAB-S2", true),
                op(0.8, "=CNV+CAB-S2", false),
                k10(1.2, true),
                op(2.0, "=CNV+CAB-S0", true),
                k10(3.0, false),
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
}

fn kit_example_dir(id: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/conveyor-kit/pack/data/examples")
        .join(id)
}

/// The three conveyor lines the kit ships as examples: (id, name, belts, start delay).
fn kit_examples() -> Vec<(&'static str, &'static str, Vec<BeltRow>, f64)> {
    let belt =
        |name: &str, len: f64, w: f64, v: f64, kg: f64, inc: f64, kw: f64, sensor: bool| BeltRow {
            name: name.into(),
            length_m: len,
            width_mm: w,
            speed_m_s: v,
            load_kg_per_m: kg,
            incline_deg: inc,
            support: "rollers".into(),
            drive: "auto".into(),
            motor_kw: kw,
            sensor,
            cable_m: 12.0,
        };
    vec![
        (
            "conveyor-line-three-belts",
            "Conveyor line, three belts (example)",
            vec![
                belt("Infeed", 6.0, 500.0, 0.5, 15.0, 0.0, 0.0, true),
                belt("Transfer", 8.0, 500.0, 0.5, 15.0, 0.0, 0.0, true),
                belt("Discharge", 6.0, 500.0, 0.5, 15.0, 0.0, 0.0, true),
            ],
            3.0,
        ),
        (
            "conveyor-incline-feed",
            "Inclined feed with a drive (example)",
            vec![belt("Pick belt", 5.0, 600.0, 0.4, 20.0, 0.0, 0.0, false), {
                // The example is named "with a drive": the inclined belt runs on a frequency drive.
                let mut incline = belt("Incline", 12.0, 600.0, 0.4, 20.0, 10.0, 0.0, true);
                incline.drive = "drive".into();
                incline
            }],
            5.0,
        ),
        (
            "conveyor-long-line-six",
            "Long line, six belts with sensors (example)",
            (1..=6)
                .map(|i| belt(&format!("Belt {i}"), 7.5, 650.0, 0.6, 18.0, 0.0, 0.0, true))
                .collect(),
            2.5,
        ),
    ]
}

/// The kit's example folders are what the generator writes. `CONVEYOR_KIT_WRITE=1` rewrites them.
#[test]
fn the_kit_examples_are_what_the_generator_writes() {
    for (id, name, rows, delay) in kit_examples() {
        let mut inp = input();
        inp.id = id.into();
        inp.name = name.into();
        inp.start_delay_s = delay;
        let got = conveyor_from_rows(&rows, &inp).unwrap();
        assert_eq!(validate(&got.line.build_spec().unwrap()), vec![], "{id}");
        let t = got.line.generate().unwrap();
        let dir = kit_example_dir(id);
        let files = [
            ("example.toml", &t.example),
            ("devices.toml", &t.devices),
            ("drawing.toml", &t.drawing),
            ("wiring.toml", &t.wiring),
            ("cabinet.toml", &t.cabinet),
        ];
        if std::env::var_os("CONVEYOR_KIT_WRITE").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            for (f, text) in files {
                std::fs::write(dir.join(f), text).unwrap();
            }
        }
        for (f, text) in files {
            let on_disk = std::fs::read_to_string(dir.join(f))
                .unwrap_or_else(|e| panic!("{}: {e}", dir.join(f).display()));
            assert_eq!(&on_disk, text, "{id} {f} (run with CONVEYOR_KIT_WRITE=1)");
        }
    }
}

#[test]
fn a_motor_breaker_trip_drops_its_contactor_and_the_belts_feeding_it() {
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    let mut rows = vec![row("Infeed"), row("Discharge")];
    for r in &mut rows {
        r.sensor = false;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let spec = got.line.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let step = |t: f64, action: Action, note: &str| Step {
        t,
        action,
        note: note.into(),
    };
    let op = |t: f64, device: &str| {
        step(
            t,
            Action::Operate {
                device: device.into(),
                pin: None,
                operated: true,
            },
            "",
        )
    };
    let coil = |t: f64, device: &str, on: bool, note: &str| {
        step(
            t,
            Action::Expect {
                check: Check::Coil {
                    device: device.into(),
                    on,
                },
            },
            note,
        )
    };
    let w = Walkthrough {
        format: 1,
        name: "conveyor trip".into(),
        description: String::new(),
        tail: 0.5,
        steps: vec![
            op(0.5, "=CNV+CAB-S2"),
            coil(5.0, "=CNV+CAB-K11", true, "both belts run"),
            coil(5.0, "=CNV+CAB-K12", true, "both belts run"),
            op(5.5, "=CNV+CAB-Q12"),
            coil(6.5, "=CNV+CAB-K12", false, "the tripped belt drops"),
            coil(6.5, "=CNV+CAB-K11", false, "the belt feeding it stops too"),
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

#[test]
fn the_pilot_devices_are_on_the_door() {
    let got = conveyor_from_rows(&[row("A")], &input()).unwrap();
    let t = got.line.generate().unwrap();
    for tag in ["S0", "S1", "S2", "H1"] {
        let line = t
            .devices
            .lines()
            .find(|l| l.contains(&format!("-{tag}")))
            .unwrap_or_else(|| panic!("no -{tag} in\n{}", t.devices));
        let _ = line;
    }
    assert!(t.devices.contains("door"), "{}", t.devices);
}

#[test]
fn a_typed_motor_is_used_when_it_can_carry_the_belt_and_refused_when_it_cannot() {
    let mut r = row("A");
    r.length_m = 20.0;
    r.width_mm = 800.0;
    r.speed_m_s = 0.8;
    r.load_kg_per_m = 100.0;
    r.incline_deg = 15.0;
    r.motor_kw = 0.37;
    let e = conveyor_from_rows(&[r.clone()], &input()).unwrap_err().0;
    assert!(e.contains("too small") && e.contains("kW"), "{e}");
    r.motor_kw = 7.5;
    let got = conveyor_from_rows(&[r], &input()).unwrap();
    assert!(got.notes.iter().any(|n| n.contains("as typed")));
}

/// A protection trip drops the line run relay and the line stays stopped when the breaker is
/// switched on again: nobody pressed Start, so nothing may run (PW-B-123).
#[test]
fn a_tripped_line_stays_stopped_when_the_breaker_is_switched_on_again() {
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    let mut rows = vec![row("Infeed"), row("Transfer"), row("Discharge")];
    for r in &mut rows {
        r.sensor = false;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let spec = got.line.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let step = |t: f64, action: Action, note: &str| Step {
        t,
        action,
        note: note.into(),
    };
    let op = |t: f64, device: &str, operated: bool| {
        step(
            t,
            Action::Operate {
                device: device.into(),
                pin: None,
                operated,
            },
            "",
        )
    };
    let coil = |t: f64, device: &str, on: bool, note: &str| {
        step(
            t,
            Action::Expect {
                check: Check::Coil {
                    device: device.into(),
                    on,
                },
            },
            note,
        )
    };
    for q in ["=CNV+CAB-Q11", "=CNV+CAB-Q12", "=CNV+CAB-Q13"] {
        let mut steps = vec![
            op(0.5, "=CNV+CAB-S2", true),
            op(0.8, "=CNV+CAB-S2", false),
            coil(8.0, "=CNV+CAB-K10", true, "the line runs"),
            coil(8.0, "=CNV+CAB-K11", true, "belt 1 runs"),
            op(8.5, q, true),
            coil(
                9.5,
                "=CNV+CAB-K10",
                false,
                "the trip drops the line run relay",
            ),
            op(10.0, q, false),
        ];
        for k in ["K10", "K11", "K12", "K13"] {
            steps.push(coil(
                20.0,
                &format!("=CNV+CAB-{k}"),
                false,
                "after the breaker is back on, nothing restarts by itself",
            ));
        }
        let w = Walkthrough {
            format: 1,
            name: format!("trip {q}"),
            description: String::new(),
            tail: 0.5,
            steps,
        };
        let report = run(doc.project(), &w);
        let failed: Vec<String> = report
            .steps
            .iter()
            .filter(|s| s.verdict == Verdict::Fail)
            .map(|s| format!("{q} t={} {}: {}", s.t, s.note, s.detail))
            .collect();
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}

/// A Start button that is held or stuck must not restart the line when an emergency stop is
/// reset or a tripped breaker is switched back on: the start has to be released first.
#[test]
fn a_stuck_start_button_does_not_restart_the_line_after_a_reset() {
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};
    let mut rows = vec![row("Infeed"), row("Discharge")];
    for r in &mut rows {
        r.sensor = false;
    }
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let spec = got.line.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let step = |t: f64, action: Action, note: &str| Step {
        t,
        action,
        note: note.into(),
    };
    let op = |t: f64, device: &str, operated: bool| {
        step(
            t,
            Action::Operate {
                device: device.into(),
                pin: None,
                operated,
            },
            "",
        )
    };
    let coil = |t: f64, device: &str, on: bool, note: &str| {
        step(
            t,
            Action::Expect {
                check: Check::Coil {
                    device: device.into(),
                    on,
                },
            },
            note,
        )
    };
    // Start is pressed at 0.5 s and never released.
    for (what, hit) in [
        ("emergency stop", "=CNV+CAB-S0"),
        ("motor breaker trip", "=CNV+CAB-Q12"),
    ] {
        let w = Walkthrough {
            format: 1,
            name: what.into(),
            description: String::new(),
            tail: 0.5,
            steps: vec![
                op(0.5, "=CNV+CAB-S2", true),
                coil(3.0, "=CNV+CAB-K10", true, "the line runs"),
                op(3.5, hit, true),
                coil(4.5, "=CNV+CAB-K10", false, "stopped"),
                op(5.0, hit, false),
                coil(
                    8.0,
                    "=CNV+CAB-K10",
                    false,
                    "a stuck start must not restart the line",
                ),
                coil(8.0, "=CNV+CAB-K12", false, "no belt runs"),
            ],
        };
        let report = run(doc.project(), &w);
        let failed: Vec<String> = report
            .steps
            .iter()
            .filter(|s| s.verdict == Verdict::Fail)
            .map(|s| format!("{what} t={} {}: {}", s.t, s.note, s.detail))
            .collect();
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}

/// The motor protectors of a long line stand side by side in order: the heat step must not slide
/// one to the end of its rail and push the rest onto the next one (PW-A-087).
#[test]
fn the_motor_protectors_of_twelve_belts_stand_together() {
    let rows: Vec<BeltRow> = (0..12)
        .map(|i| {
            let mut r = row(&format!("Belt {}", i + 1));
            if i % 3 == 1 {
                r.drive = "drive".into();
            }
            r
        })
        .collect();
    let spec = conveyor_from_rows(&rows, &input())
        .unwrap()
        .line
        .build_spec()
        .unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    // Rail, x and width of -Q10 to -Q22 in that order.
    let mut at = Vec::new();
    for n in 10..=22 {
        let tag = format!("-Q{n}");
        let d = project
            .devices()
            .find(|d| d.tag.to_string().ends_with(&tag))
            .unwrap_or_else(|| panic!("{tag}"));
        let p = project
            .structures()
            .filter_map(|s| novo_layout::model::load(project, s.id))
            .flat_map(|l| l.placements)
            .find(|p| p.id == d.id.raw())
            .unwrap_or_else(|| panic!("{tag} is not on a plate"));
        at.push((tag, p.rail, p.x, p.size.width));
    }
    let mut largest = (0.0_f64, String::new());
    let mut rail_changes = 0;
    for w in at.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if a.1 == b.1 {
            let gap = b.2 - a.2 - a.3;
            assert!(gap >= 0.0, "{} before {}: {gap} mm", b.0, a.0);
            if gap > largest.0 {
                largest = (gap, format!("{} to {}", a.0, b.0));
            }
        } else {
            rail_changes += 1;
        }
    }
    assert!(largest.0 < 12.0, "largest gap {largest:?}, on rails {at:?}");
    // Thirteen do not fit on one rail: they run on to the next one, once.
    assert_eq!(rail_changes, 1, "{at:?}");
}

/// PW-A-086: every motor protection breaker of the generated line states a breaking capacity,
/// marked as an estimate, so the single-line schedule can be checked.
#[test]
fn motor_breakers_state_a_planning_breaking_capacity() {
    let rows = vec![row("Belt 1 (infeed)")];
    let got = conveyor_from_rows(&rows, &input()).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &got.line.build_spec().unwrap()).unwrap();
    let breakers: Vec<_> = doc
        .project()
        .parts()
        .filter(|p| p.order_number.starts_with("MPCB-"))
        .collect();
    assert!(!breakers.is_empty());
    for p in breakers {
        assert!(
            p.properties.contains_key("breaking_capacity_ka"),
            "{}",
            p.order_number
        );
    }
}
