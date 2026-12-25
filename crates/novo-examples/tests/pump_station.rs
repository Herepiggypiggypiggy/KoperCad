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

    pub fn walk(doc: &Document, steps: Vec<Step>) {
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
            coil(2.8, K2, true, "hand starts pump 2"),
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
