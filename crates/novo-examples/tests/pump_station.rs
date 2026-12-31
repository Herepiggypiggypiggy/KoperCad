//! The pump station generator: every scheme parses, validates and builds, the drawing has no
//! slanted or looping wire, and the sizing is what the formulas give.

use novo_core::Document;
use novo_examples::lineup::{Control, PumpStation, PumpStationInput, pump_station};
use novo_examples::pumping::duty::Scheme;
use novo_examples::spec_validate::validate;

fn station(duty: usize, standby: usize, vfd: bool) -> (PumpStation, Document) {
    built(PumpStationInput {
        scheme: Scheme { duty, standby },
        vfd,
        ..PumpStationInput::default()
    })
}

/// The same with a thermostat and a leak sensor in every pump.
fn monitored(duty: usize, standby: usize) -> (PumpStation, Document) {
    built(PumpStationInput {
        scheme: Scheme { duty, standby },
        monitoring: true,
        ..PumpStationInput::default()
    })
}

fn built(input: PumpStationInput) -> (PumpStation, Document) {
    let name = input.scheme.label();
    let got = pump_station(&input).unwrap_or_else(|e| panic!("{name}: {e}"));
    let spec = got.texts.parse().unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(validate(&spec), vec![], "{name}");
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{name}: {e}"));
    (got, doc)
}

fn crooked(doc: &Document) -> Vec<String> {
    let p = doc.project();
    let mut bad = Vec::new();
    for w in p.wires() {
        let Some(pts) = novo_wiring::geometry::wire_points(p, w.id) else {
            bad.push(format!("wire {:?} has no route", w.id));
            continue;
        };
        for s in pts.windows(2) {
            if (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6 {
                bad.push(format!(
                    "page {:?}: ({}, {}) to ({}, {})",
                    w.page, s[0].x, s[0].y, s[1].x, s[1].y
                ));
            }
        }
    }
    bad
}

#[test]
fn every_scheme_builds_direct_and_on_drives() {
    for (duty, standby) in [(1, 1), (2, 1), (3, 1), (2, 2)] {
        for vfd in [false, true] {
            let (got, doc) = station(duty, standby, vfd);
            assert_eq!(
                crooked(&doc),
                Vec::<String>::new(),
                "{duty}+{standby} {vfd}"
            );
            assert_eq!(got.report.flow_per_pump_m3h, 36.0 / duty as f64);
            assert!(got.report.wet_well_m3 > 0.0);
        }
        let (_, doc) = monitored(duty, standby);
        assert_eq!(crooked(&doc), Vec::<String>::new(), "{duty}+{standby}");
    }
}

#[test]
fn findings_of_the_checks() {
    let (_, doc) = station(2, 1, false);
    let found = novo_checks::check(doc.project());
    for f in found.iter().take(60) {
        println!("{:?} {:?} {}", f.severity, f.kind, f.message);
    }
}

mod live {
    use novo_core::Document;
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};

    pub fn op(t: f64, device: &str, operated: bool) -> Step {
        Step {
            t,
            action: Action::Operate {
                device: device.into(),
                pin: None,
                operated,
            },
            note: String::new(),
        }
    }

    pub fn coil(t: f64, device: &str, on: bool, note: &str) -> Step {
        Step {
            t,
            action: Action::Expect {
                check: Check::Coil {
                    device: device.into(),
                    on,
                },
            },
            note: note.into(),
        }
    }

    /// Reset and Start, as after a power-up: nothing runs before them.
    pub fn armed() -> Vec<Step> {
        vec![
            op(0.0, "=PS+CAB-S60", true),
            op(0.1, "=PS+CAB-S60", false),
            op(0.2, "=PS+CAB-S61", true),
            op(0.3, "=PS+CAB-S61", false),
        ]
    }

    /// Runs `steps` one second after the station was reset and started.
    pub fn walk(doc: &Document, steps: Vec<Step>) {
        let mut all = armed();
        all.extend(steps.into_iter().map(|mut s| {
            s.t += 1.0;
            s
        }));
        walk_cold(doc, all);
    }

    /// Runs `steps` from a station just switched on.
    pub fn walk_cold(doc: &Document, steps: Vec<Step>) {
        let w = Walkthrough {
            format: 1,
            name: "pump station".into(),
            description: String::new(),
            tail: 0.5,
            steps,
        };
        let report = run(doc.project(), &w);
        let failed: Vec<String> = report
            .steps
            .iter()
            .filter(|s| s.verdict == Verdict::Fail)
            .map(|s| format!("t={} {} ({}): {}", s.t, s.label, s.note, s.detail))
            .collect();
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}

const AUTO1: &str = "=PS+CAB-S112";
const AUTO2: &str = "=PS+CAB-S122";
const K1: &str = "=PS+CAB-K11";
const K2: &str = "=PS+CAB-K12";

#[test]
fn floats_start_and_stop_the_pumps_in_turn() {
    use live::{coil, op, walk};
    let (_, doc) = station(1, 1, false);
    let dry = "=PS+FLD-B1";
    let start = "=PS+FLD-B2";
    let stop = "=PS+FLD-B3";
    walk(
        &doc,
        vec![
            op(0.0, AUTO1, true),
            op(0.0, AUTO2, true),
            op(0.2, dry, true),
            op(0.2, stop, true),
            coil(0.6, K1, false, "above stop level only: nothing runs"),
            op(1.0, start, true),
            coil(1.4, K1, true, "start level: pump 1 leads"),
            coil(1.4, K2, false, "pump 2 waits"),
            op(1.8, start, false),
            coil(2.2, K1, true, "the latch holds below the start level"),
            op(2.6, stop, false),
            coil(3.0, K1, false, "stop level: off"),
            op(3.4, stop, true),
            op(3.8, start, true),
            coil(4.2, K2, true, "next start: pump 2 leads"),
            coil(4.2, K1, false, "pump 1 rests"),
        ],
    );
}

#[test]
fn the_dry_run_float_stops_every_pump_and_hand_runs_one() {
    use live::{coil, op, walk};
    let (_, doc) = station(1, 1, false);
    let dry = "=PS+FLD-B1";
    let start = "=PS+FLD-B2";
    let stop = "=PS+FLD-B3";
    walk(
        &doc,
        vec![
            op(0.0, AUTO1, true),
            op(0.2, dry, true),
            op(0.2, stop, true),
            op(0.4, start, true),
            coil(0.8, K1, true, "running"),
            op(1.0, dry, false),
            coil(1.4, K1, false, "dry run cuts the pump"),
            op(1.8, AUTO1, false),
            op(1.8, "=PS+CAB-S121", true),
            coil(2.2, K2, false, "hand without water stays off"),
            op(2.4, dry, true),
            coil(2.8, K2, false, "water back: hand waits for Start"),
            op(3.0, "=PS+CAB-S61", true),
            op(3.1, "=PS+CAB-S61", false),
            coil(3.4, K2, true, "hand starts pump 2"),
        ],
    );
}

#[test]
fn the_standby_takes_over_and_the_high_float_runs_all_duty_pumps() {
    use live::{coil, op, walk};
    let (_, doc) = station(2, 1, false);
    let (dry, lead, stop, high) = ("=PS+FLD-B1", "=PS+FLD-B2", "=PS+FLD-B3", "=PS+FLD-B4");
    let k3 = "=PS+CAB-K13";
    walk(
        &doc,
        vec![
            op(0.0, AUTO1, true),
            op(0.0, AUTO2, true),
            op(0.0, "=PS+CAB-S132", true),
            op(0.2, dry, true),
            op(0.2, stop, true),
            op(0.4, lead, true),
            coil(0.8, K1, true, "lead"),
            coil(0.8, K2, false, "one pump"),
            op(1.0, high, true),
            coil(1.4, K1, true, "both duty pumps"),
            coil(1.4, K2, true, "both duty pumps"),
            coil(1.4, k3, false, "standby waits"),
            op(1.6, "=PS+CAB-Q11", true),
            coil(2.2, K1, false, "pump 1 tripped"),
            coil(2.2, k3, true, "standby takes over"),
        ],
    );
}

#[test]
fn a_hot_motor_stops_its_pump_and_a_leak_only_lights_its_lamp() {
    use live::{coil, op, walk};
    let (_, doc) = monitored(1, 1);
    let (dry, start, stop) = ("=PS+FLD-B1", "=PS+FLD-B2", "=PS+FLD-B3");
    let (hot, leak) = ("=PS+FLD-B5", "=PS+FLD-B6");
    walk(
        &doc,
        vec![
            op(0.0, AUTO1, true),
            op(0.0, AUTO2, true),
            op(0.2, dry, true),
            op(0.2, stop, true),
            op(0.4, start, true),
            coil(0.8, K1, true, "the first pump runs"),
            coil(0.8, "=PS+CAB-K21", true, "its winding is cool"),
            op(1.0, leak, true),
            coil(1.4, "=PS+CAB-K31", false, "the seal leaks"),
            coil(1.4, K1, true, "and the pump goes on"),
            op(1.6, hot, true),
            coil(2.2, "=PS+CAB-K21", false, "the winding is hot"),
            coil(2.2, K1, false, "the pump stops"),
            coil(2.2, K2, true, "the standby takes over"),
            op(2.4, AUTO1, false),
            op(2.4, "=PS+CAB-S111", true),
            coil(2.8, K1, false, "not by hand either"),
        ],
    );
}

#[test]
fn a_generated_station_breaks_no_cabinet_rule() {
    let rules = novo_layout::rules::RuleSet::standard();
    let stations = [(2, false), (3, false), (4, false), (2, true), (4, true)]
        .map(|(pumps, vfd)| (pumps, station(pumps - 1, 1, vfd).1));
    let with_sensors = [2, 4].map(|pumps| (pumps, monitored(pumps - 1, 1).1));
    for (pumps, doc) in stations.into_iter().chain(with_sensors) {
        let project = doc.project();
        for s in project.structures().filter(|s| s.plate.is_some()) {
            let layout = novo_layout::model::load(project, s.id).expect("a plate");
            let specs = novo_layout::rules::model::specs(project, s.id);
            let ducts = novo_layout::model::ducts(project, s.id);
            let violations = novo_layout::check::check_surfaces(&layout, &ducts, &specs, &rules);
            let tag = |id: u64| {
                let d = project.device(novo_core::DeviceId::from(id));
                d.map_or_else(String::new, |d| {
                    format!(
                        "{} {:?} {:?}",
                        d.tag,
                        novo_layout::site::stated_site(project, d),
                        layout.off_plate.get(&id)
                    )
                })
            };
            let text: Vec<String> = violations
                .iter()
                .map(|v| v.describe(&rules, &tag))
                .collect();
            assert!(violations.is_empty(), "{pumps} pumps: {text:#?}");
            assert!(
                layout.report().opening_conflicts.is_empty(),
                "{pumps} pumps: a device covers a wiring opening"
            );
            assert!(
                layout.opening_problems.is_empty(),
                "{pumps} pumps: {:?}",
                layout.opening_problems
            );
        }
    }
}

fn booster() -> (PumpStation, Document) {
    let input = PumpStationInput {
        control: Control::Pressure {
            cut_in_bar: 3.0,
            cut_out_bar: 4.5,
        },
        ..PumpStationInput::default()
    };
    let got = pump_station(&input).unwrap_or_else(|e| panic!("booster: {e}"));
    let spec = got.texts.parse().unwrap_or_else(|e| panic!("booster: {e}"));
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("booster: {e}"));
    (got, doc)
}

#[test]
fn a_booster_set_is_sized_on_its_cut_out_pressure() {
    let (got, doc) = booster();
    assert_eq!(crooked(&doc), Vec::<String>::new());
    let r = &got.report;
    // 4.5 bar of water at 15 C is 45.9 m; the suction level of 0.5 m helps.
    let loss = PumpStationInput::default().system.loss_m(36.0);
    assert!(
        (r.head_m - (45.92 - 0.5 + loss)).abs() < 0.1,
        "{}",
        r.head_m
    );
    // Precharge 2.8 bar, switching 3.0 to 4.5 bar (Boyle): usable share of the vessel is
    // 3.813 / 4.013 - 3.813 / 5.513 = 0.2585. Drawdown 36 / 40 = 0.9 m3.
    assert!((r.vessel_m3 - 0.9 / 0.2585).abs() < 0.02, "{}", r.vessel_m3);
}

#[test]
fn a_booster_refuses_a_cut_out_below_its_cut_in() {
    let input = PumpStationInput {
        control: Control::Pressure {
            cut_in_bar: 4.0,
            cut_out_bar: 4.1,
        },
        ..PumpStationInput::default()
    };
    assert!(pump_station(&input).is_err());
}

#[test]
fn pressure_switches_start_and_stop_a_booster() {
    use live::{coil, op, walk};
    let (_, doc) = booster();
    // B1 closes on inlet pressure; B2 (cut-in), B3 (cut-out) and B4 (lag) open when the system
    // pressure reaches their set point, so "operated" means "pressure above".
    let (inlet, cut_in, cut_out, lag) = ("=PS+FLD-B1", "=PS+FLD-B2", "=PS+FLD-B3", "=PS+FLD-B4");
    walk(
        &doc,
        vec![
            op(0.0, AUTO1, true),
            op(0.0, AUTO2, true),
            coil(0.2, K1, false, "no inlet pressure: nothing runs"),
            op(0.4, inlet, true),
            coil(0.8, K1, true, "an empty system: pump 1 fills it"),
            op(1.0, lag, true),
            op(1.0, cut_in, true),
            coil(1.4, K1, true, "the latch holds up to cut-out"),
            op(1.6, cut_out, true),
            coil(2.0, K1, false, "cut-out: off"),
            op(2.2, cut_out, false),
            coil(2.6, K1, false, "between cut-out and cut-in: still off"),
            coil(2.6, K2, false, "between cut-out and cut-in: still off"),
            op(2.8, cut_in, false),
            coil(3.2, K2, true, "next start: pump 2 leads"),
            coil(3.2, K1, false, "pump 1 rests"),
            op(3.4, inlet, false),
            coil(3.8, K2, false, "no inlet pressure stops the set"),
        ],
    );
}

/// With one pump's selector at off (service), the others must run at once, in every scheme.
#[test]
fn a_pump_switched_off_never_delays_the_others() {
    use live::{coil, op, walk};
    let (dry, start, stop, high) = ("=PS+FLD-B1", "=PS+FLD-B2", "=PS+FLD-B3", "=PS+FLD-B4");
    for (duty, standby) in [(1, 1), (2, 1), (3, 1), (2, 2)] {
        let (_, doc) = station(duty, standby, false);
        let total = duty + standby;
        for off in 0..total {
            let mut steps = vec![op(0.2, dry, true), op(0.2, stop, true)];
            for i in (0..total).filter(|&i| i != off) {
                steps.push(op(0.0, &format!("=PS+CAB-S1{}2", i + 1), true));
            }
            // Three fillings, so the lead comes round to every position.
            for (cycle, t0) in [1.0, 3.0, 5.0].into_iter().enumerate() {
                let running = |need: usize| -> Vec<usize> {
                    (0..total)
                        .map(|k| (cycle % total + k) % total)
                        .filter(|&i| i != off)
                        .take(need)
                        .collect()
                };
                let mut expect = |t: f64, need: usize, note: &str| {
                    let on = running(need);
                    for i in 0..total {
                        let note = format!("{duty}+{standby}, pump {} off: {note}", off + 1);
                        steps.push(coil(
                            t,
                            &format!("=PS+CAB-K1{}", i + 1),
                            on.contains(&i),
                            &note,
                        ));
                    }
                };
                expect(t0 + 0.4, 1, "start level");
                expect(t0 + 0.8, duty, "high level");
                expect(t0 + 1.6, 0, "stop level");
                steps.push(op(t0, start, true));
                steps.push(op(t0 + 0.6, high, true));
                for float in [start, high, stop] {
                    steps.push(op(t0 + 1.2, float, false));
                }
                steps.push(op(t0 + 1.8, stop, true));
            }
            steps.sort_by(|a, b| a.t.total_cmp(&b.t));
            walk(&doc, steps);
        }
    }
}

#[test]
fn switching_off_the_running_pump_hands_over_at_once() {
    use live::{coil, op, walk};
    let (_, doc) = booster();
    let inlet = "=PS+FLD-B1";
    walk(
        &doc,
        vec![
            op(0.0, AUTO1, true),
            op(0.0, AUTO2, true),
            op(0.2, inlet, true),
            coil(0.6, K1, true, "pump 1 leads"),
            op(0.8, AUTO1, false),
            coil(1.2, K1, false, "switched off"),
            coil(1.2, K2, true, "pump 2 takes over at once"),
            op(1.4, AUTO1, true),
            op(1.6, AUTO2, false),
            coil(2.0, K1, true, "and back"),
            coil(2.0, K2, false, "switched off"),
        ],
    );
}

/// Found on the walk of the kit (PW-B-052, PW-B-051): the first crashed the program, the second
/// advised more pumps for a pipe that was too small.
#[test]
fn a_station_too_large_for_one_cabinet_or_on_a_tiny_pipe_is_refused_in_words() {
    let mut big = PumpStationInput {
        flow_m3h: 500.0,
        vfd: true,
        cable_m: 150.0,
        ..PumpStationInput::default()
    };
    big.system.static_head_m = 30.0;
    big.system.length_m = 800.0;
    big.system.diameter_mm = 300.0;
    big.scheme.duty = 4;
    big.scheme.standby = 0;
    let why = pump_station(&big).expect_err("refused").to_string();
    assert!(why.contains("125 A"), "{why}");

    let mut narrow = PumpStationInput {
        flow_m3h: 2000.0,
        ..PumpStationInput::default()
    };
    narrow.system.diameter_mm = 15.0;
    let why = pump_station(&narrow).expect_err("refused").to_string();
    assert!(why.contains("larger pipe"), "{why}");
}

/// Presses and releases a button of the cabinet.
fn press(t: f64, button: &str) -> [novo_sim::walkthrough::Step; 2] {
    let tag = format!("=PS+CAB-{button}");
    [live::op(t, &tag, true), live::op(t + 0.1, &tag, false)]
}

/// PW-B-124 and PW-B-125: with a pump on Hand, nothing that comes back by itself restarts it:
/// releasing the emergency stop, switching the motor breaker back on, or a supply returning.
#[test]
fn a_pump_on_hand_waits_for_start_after_every_stop() {
    use live::{coil, op, walk};
    let level = station(2, 1, false).1;
    let booster = booster().1;
    for (doc, dry) in [(level, "=PS+FLD-B1"), (booster, "=PS+FLD-B1")] {
        let pumps = doc
            .project()
            .devices()
            .filter(|d| d.tag.to_string().contains("-K1") && d.tag.to_string().contains("+CAB"))
            .count();
        assert!(pumps >= 2);
        for n in 0..pumps {
            let motor = format!("=PS+CAB-K1{}", n + 1);
            let breaker = format!("=PS+CAB-Q1{}", n + 1);
            let hand = format!("=PS+CAB-S1{}1", n + 1);
            let motor = motor.as_str();
            let mut steps = vec![
                op(0.0, dry, true),
                op(0.0, &hand, true),
                // The floats or the inlet come after the reset: hand needs its own Start.
                coil(0.4, motor, false, "no Start since the water is there"),
            ];
            steps.extend(press(0.6, "S61"));
            steps.push(coil(1.0, motor, true, "Start runs it"));
            let mut t = 1.0;
            steps.extend([
                op(t + 0.2, "=PS+CAB-S01", true),
                coil(t + 0.6, motor, false, "emergency stop"),
                op(t + 0.8, "=PS+CAB-S01", false),
                coil(t + 1.2, motor, false, "released: still off"),
            ]);
            steps.extend(press(t + 1.4, "S61"));
            steps.push(coil(t + 1.8, motor, false, "Start without reset"));
            steps.extend(press(t + 2.0, "S60"));
            steps.push(coil(t + 2.4, motor, false, "reset alone"));
            steps.extend(press(t + 2.6, "S61"));
            steps.push(coil(t + 3.0, motor, true, "reset, then Start"));
            t += 3.0;
            steps.extend([
                op(t + 0.2, &breaker, true),
                coil(t + 0.6, motor, false, "breaker off or tripped"),
                op(t + 0.8, &breaker, false),
                coil(t + 1.2, motor, false, "breaker on again: still off"),
            ]);
            steps.extend(press(t + 1.4, "S61"));
            steps.push(coil(t + 1.8, motor, true, "Start runs it again"));
            t += 1.8;
            for supply in ["=PS+CAB-Q0", "=PS+CAB-Q10"] {
                steps.extend([
                    op(t + 0.2, supply, true),
                    coil(t + 0.6, motor, false, "supply off"),
                    op(t + 0.8, supply, false),
                    coil(t + 1.4, motor, false, "supply back: still off"),
                ]);
                steps.extend(press(t + 1.6, "S60"));
                steps.extend(press(t + 2.0, "S61"));
                steps.push(coil(t + 2.4, motor, true, "reset and Start"));
                t += 2.4;
            }
            walk(&doc, steps);
        }
    }
}

/// PW-B-124 on automatic: after the emergency stop or a supply cut the level does not restart the
/// pumps until the stop is reset and Start pressed.
#[test]
fn pumps_on_automatic_wait_for_reset_and_start() {
    use live::{coil, op, walk};
    let (_, doc) = station(2, 1, false);
    let mut steps = vec![
        op(0.0, AUTO1, true),
        op(0.0, AUTO2, true),
        op(0.2, "=PS+FLD-B1", true),
        op(0.2, "=PS+FLD-B3", true),
        op(0.4, "=PS+FLD-B2", true),
        op(0.6, "=PS+FLD-B4", true),
        coil(1.0, K1, true, "both duty pumps"),
        coil(1.0, K2, true, "both duty pumps"),
    ];
    let mut t = 1.0;
    for (cause, back) in [
        ("=PS+CAB-S01", "emergency stop released"),
        ("=PS+CAB-Q0", "main switch on again"),
        ("=PS+CAB-Q10", "control supply back"),
    ] {
        steps.extend([
            op(t + 0.2, cause, true),
            coil(t + 0.6, K1, false, "stopped"),
            coil(t + 0.6, K2, false, "stopped"),
            op(t + 0.8, cause, false),
            coil(t + 1.4, K1, false, back),
            coil(t + 1.4, K2, false, back),
        ]);
        steps.extend(press(t + 1.6, "S60"));
        steps.push(coil(t + 2.0, K1, false, "reset alone"));
        steps.extend(press(t + 2.2, "S61"));
        steps.push(coil(t + 2.8, K1, true, "reset and Start"));
        steps.push(coil(t + 2.8, K2, true, "reset and Start"));
        t += 2.8;
    }
    walk(&doc, steps);
}

/// PW-B-131's case: a Start or reset button held or stuck down through a stop restarts nothing.
#[test]
fn a_held_button_restarts_no_pump() {
    use live::{coil, op, walk};
    let (_, doc) = station(2, 1, false);
    for cause in ["=PS+CAB-S01", "=PS+CAB-Q11", "=PS+CAB-Q0", "=PS+CAB-Q10"] {
        for stuck in ["=PS+CAB-S61", "=PS+CAB-S60"] {
            let motor = "=PS+CAB-K11";
            let button = |t: f64, b: &str, down: bool| op(t, &format!("=PS+CAB-{b}"), down);
            let mut steps = vec![op(0.0, "=PS+FLD-B1", true), op(0.0, "=PS+CAB-S111", true)];
            steps.extend([button(3.0, "S61", true), button(3.1, "S61", false)]);
            steps.push(coil(3.0 + 0.8, motor, true, "running"));
            let t = 3.0 + 0.8;
            // The button goes down and stays down through the stop and the reset.
            steps.extend([
                op(t + 0.2, stuck, true),
                op(t + 0.6, cause, true),
                coil(t + 1.0, motor, false, "stopped"),
                op(t + 1.2, cause, false),
                coil(t + 1.6, motor, false, "it does not restart by itself"),
            ]);
            if !stuck.ends_with("S60") {
                steps.extend([button(t + 1.8, "S60", true), button(t + 1.9, "S60", false)]);
            }
            steps.push(coil(t + 2.6, motor, false, "a held button starts nothing"));
            // A Start contact stuck closed stays useless; a held reset leaves Start alone.
            if stuck.ends_with("S60") && cause != "=PS+CAB-Q11" {
                steps.extend([button(t + 2.8, "S61", true), button(t + 2.9, "S61", false)]);
                steps.push(coil(
                    t + 3.4,
                    motor,
                    false,
                    "no reset while its button is held",
                ));
            }
            walk(&doc, steps);
        }
    }
}

/// The drawing says enough to compute the current of a pump: the voltage of the mains and the power
/// and current of the motor. The live view needs it to let the breaker of a jammed pump trip.
#[test]
fn a_running_pump_draws_the_current_of_its_motor() {
    let (_, doc) = station(1, 1, false);
    let project = doc.project();
    let mut poles = novo_sim::rest_state(project);
    for symbol in project.symbols() {
        if symbol.symbol.0.contains("contactor") {
            poles.set_all(project, symbol.id, true);
        }
    }
    let analysis = novo_sim::network::analyse_live(project, &project.netlist(), &poles);
    let motors: Vec<f64> = project
        .symbols()
        .filter(|s| novo_sim::is_motor(s))
        .filter_map(|s| analysis.load(s.id))
        .map(|l| l.current)
        .collect();
    assert_eq!(motors.len(), 2, "{:?}", analysis.notes);
    assert!(
        motors.iter().all(|a| (a / 6.4 - 1.0).abs() < 0.03),
        "{motors:?}"
    );
}

#[test]
fn the_pressure_transmitter_of_a_drive_booster_covers_the_cut_out_and_its_loop_budget_is_said() {
    let build_ohm = |cut_out_bar: f64, standby: usize, drive_input_ohm: f64| {
        let input = PumpStationInput {
            drive_input_ohm,
            control: Control::Pressure {
                cut_in_bar: 3.0,
                cut_out_bar,
            },
            vfd: true,
            scheme: Scheme { duty: 2, standby },
            ..PumpStationInput::default()
        };
        let got = pump_station(&input).unwrap_or_else(|e| panic!("booster: {e}"));
        let notes: Vec<String> = got.report.notes.iter().map(|n| n.0.clone()).collect();
        (format!("{:?}", got.texts), notes.join("\n"))
    };
    let build = |cut_out_bar: f64, standby: usize| build_ohm(cut_out_bar, standby, 100.0);
    let (low, notes) = build(4.5, 1);
    assert!(low.contains("0 to 10 bar"), "{low}");
    // Three drives: 300 of 545 ohm.
    assert!(notes.contains("use 300 of the 545 ohm"), "{notes}");
    let (high, _) = build(12.0, 1);
    assert!(
        high.contains("0 to 16 bar") && !high.contains("0 to 10 bar"),
        "{high}"
    );
    // Four drives (2+2) use 400 of the 545 ohm.
    let (_, four) = build(4.5, 2);
    assert!(four.contains("use 400 of the 545 ohm"), "{four}");
    // Drive inputs of 250 ohm: three drives need 750 ohm, more than 24 V allows.
    let (_, over) = build_ohm(4.5, 1, 250.0);
    assert!(
        over.contains("Warning: pressure loop") && over.contains("need 750 ohm"),
        "{over}"
    );
}
