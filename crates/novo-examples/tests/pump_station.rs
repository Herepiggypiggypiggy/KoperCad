//! The pump station generator: every scheme parses, validates and builds, the drawing has no
//! slanted or looping wire, and the sizing is what the formulas give.

use novo_core::Document;
use novo_examples::lineup::{PumpStation, PumpStationInput, pump_station};
use novo_examples::pumping::duty::Scheme;
use novo_examples::spec_validate::validate;

fn station(duty: usize, standby: usize, vfd: bool) -> (PumpStation, Document) {
    let input = PumpStationInput {
        scheme: Scheme { duty, standby },
        vfd,
        ..PumpStationInput::default()
    };
    let got = pump_station(&input).unwrap_or_else(|e| panic!("{duty}+{standby}: {e}"));
    let spec = got
        .texts
        .parse()
        .unwrap_or_else(|e| panic!("{duty}+{standby}: {e}"));
    assert_eq!(validate(&spec), vec![], "{duty}+{standby}");
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec)
        .unwrap_or_else(|e| panic!("{duty}+{standby}: {e}"));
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
fn a_generated_station_breaks_no_cabinet_rule() {
    let rules = novo_layout::rules::RuleSet::standard();
    for (pumps, vfd) in [(2, false), (3, false), (4, false), (2, true), (4, true)] {
        let (_, doc) = station(pumps - 1, 1, vfd);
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
