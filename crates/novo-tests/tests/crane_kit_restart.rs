//! The crane kit examples do not start again by themselves (walk rows PW-B-131-kit and PW-B-136):
//! after a radio emergency stop, a motor breaker trip, a lost supply or the cabinet emergency stop the
//! main contactor stays out while the radio main key and a motion contact are still held, and comes
//! back only after the main key was released and pressed again.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};

const IDS: [&str; 7] = [
    "crane-cabinet",
    "crane-cabinet-vfd-hoist",
    "crane-simulation",
    "gantry-crane",
    "jib-crane",
    "monorail-hoist",
    "two-crane-runway",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn op(t: f64, device: &str, pin: Option<&str>, operated: bool) -> Step {
    Step {
        t,
        action: Action::Operate {
            device: device.into(),
            pin: pin.map(Into::into),
            operated,
        },
        note: String::new(),
    }
}

fn coil(t: f64, device: &str, on: bool, note: &str) -> Step {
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

fn project(id: &str) -> Project {
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    doc.project().clone()
}

#[test]
fn nothing_starts_again_by_itself_in_the_kit_examples() {
    for id in IDS {
        let project = project(id);
        // The first crane: its cabinet prefix is the one of its main contactor.
        let k0 = project
            .devices()
            .map(|d| d.tag.to_string())
            .filter(|t| t.ends_with("-K0"))
            .min()
            .unwrap();
        let cab = k0.trim_end_matches("-K0").to_owned();
        let (s0, s1, a1) = (
            format!("{cab}-S0"),
            format!("{cab}-S1"),
            format!("{cab}-A1"),
        );
        let q11 = format!("{cab}-Q11");
        let mut steps = vec![
            op(0.5, &s1, None, true),
            op(0.7, &s1, None, false),
            op(1.0, &a1, Some("E1"), true),
            op(1.0, &a1, Some("M1"), true),
            coil(2.0, &k0, true, "the key press starts the crane"),
            op(3.0, &a1, Some("1"), true),
            // Radio emergency stop opened and closed again, the key and the motion contact still held.
            op(5.0, &a1, Some("E1"), false),
            op(6.0, &a1, Some("E1"), true),
            coil(8.0, &k0, false, "radio emergency stop released"),
            // A new key press starts it again.
            op(8.5, &a1, Some("M1"), false),
            op(9.0, &a1, Some("M1"), true),
            coil(10.5, &k0, true, "a new press of the main key"),
            // Motor breaker trip and back.
            op(11.0, &q11, None, true),
            op(12.0, &q11, None, false),
            coil(14.0, &k0, false, "motor breaker put back"),
            op(14.5, &a1, Some("M1"), false),
            op(15.0, &a1, Some("M1"), true),
            coil(16.5, &k0, true, "a new press of the main key"),
            // Cabinet emergency stop, released and reset.
            op(17.0, &s0, None, true),
            op(18.0, &s0, None, false),
            op(18.5, &s1, None, true),
            op(18.7, &s1, None, false),
            coil(21.0, &k0, false, "cabinet emergency stop reset"),
            op(21.5, &a1, Some("M1"), false),
            op(22.0, &a1, Some("M1"), true),
            coil(23.5, &k0, true, "a new press of the main key"),
        ];
        steps.sort_by(|a, b| a.t.total_cmp(&b.t));
        let report = run(
            &project,
            &Walkthrough {
                format: 1,
                name: "restart".into(),
                description: String::new(),
                tail: 0.5,
                steps,
            },
        );
        let failed: Vec<_> = report
            .steps
            .iter()
            .filter(|s| s.verdict == novo_sim::walkthrough::Verdict::Fail)
            .map(|s| format!("t={} {}", s.t, s.note))
            .collect();
        assert!(failed.is_empty(), "{id}: {failed:?}");
    }
}

/// Every cause that stops a crane, one at a time, with the radio main key and every motion contact still
/// held while the cause is put back: the main contactor must stay out until the key is released and pressed
/// again. The causes are the loss and return of the supply (the main switch off and on), every motor
/// breaker trip, every motor temperature trip and the cabinet emergency stop, for every crane of every
/// kit example (the examples have a radio and no pendant; the generated cranes with a pendant are covered
/// by `crane_restart`).
#[test]
fn every_cause_and_every_motion_keep_the_crane_stopped_until_the_key_is_pressed_again() {
    const SUPPLY: [&str; 8] = ["L1", "L2", "L3", "L1.1", "L2.1", "L3.1", "48V", "0V48"];
    for id in IDS {
        let project = project(id);
        let tags: Vec<String> = project.devices().map(|d| d.tag.to_string()).collect();
        let lost: Vec<Defect> = project
            .potentials()
            .map(|p| p.name.to_string())
            .filter(|n| {
                let base = n
                    .split_once('.')
                    .filter(|(c, _)| c.starts_with('C') && c.len() == 2);
                SUPPLY.contains(&n.as_str()) || base.is_some_and(|(_, rest)| SUPPLY.contains(&rest))
            })
            .map(|potential| Defect::PhaseLost { potential })
            .collect();
        assert!(lost.len() >= 5, "{id}: the supply's potentials: {lost:?}");
        let mut failed = Vec::new();
        for k0 in tags.iter().filter(|t| t.ends_with("-K0")) {
            let cab = k0.trim_end_matches("-K0");
            let (s0, s1, a1) = (
                format!("{cab}-S0"),
                format!("{cab}-S1"),
                format!("{cab}-A1"),
            );
            // A breaker that protects a motor or the control transformer. The brake supply breaker and the
            // phase monitoring relay are not here: their trip is not a stop of the main contactor by design
            // (a lost brake supply closes the brake; phase failure is covered by the loss of the supply).
            let own = |suffix: &str| -> Vec<String> {
                tags.iter()
                    .filter(|t| t.starts_with(cab) && t.contains(suffix))
                    .filter(|t| {
                        project
                            .devices()
                            .find(|d| d.tag.to_string() == **t)
                            .is_some_and(|d| !d.description.contains("Brake supply"))
                    })
                    .cloned()
                    .collect()
            };
            // The motion contacts of this radio: the pins that exist, found by operating each one.
            let probe: Vec<Step> = (1..=12)
                .map(|n| op(f64::from(n), &a1, Some(&n.to_string()), true))
                .collect();
            let probed = run(
                &project,
                &Walkthrough {
                    format: 1,
                    name: "pins".into(),
                    description: String::new(),
                    tail: 0.5,
                    steps: probe,
                },
            );
            let motions: Vec<String> = probed
                .steps
                .iter()
                .enumerate()
                .filter(|(_, r)| r.verdict != Verdict::Fail)
                .map(|(i, _)| (i + 1).to_string())
                .collect();
            assert!(
                motions.len() >= 4,
                "{id}: the radio's motion contacts: {motions:?}"
            );
            let mut causes: Vec<(String, Vec<Action>, Vec<Action>)> = vec![
                (
                    "loss of the supply".into(),
                    lost.iter()
                        .map(|d| Action::Inject { with: d.clone() })
                        .collect(),
                    lost.iter()
                        .map(|d| Action::Repair { with: d.clone() })
                        .collect(),
                ),
                (
                    "cabinet emergency stop".into(),
                    vec![Action::Operate {
                        device: s0.clone(),
                        pin: None,
                        operated: true,
                    }],
                    vec![Action::Operate {
                        device: s0.clone(),
                        pin: None,
                        operated: false,
                    }],
                ),
            ];
            for device in own("-Q1") {
                let with = Defect::Tripped {
                    device: device.clone(),
                };
                causes.push((
                    format!("breaker trip {device}"),
                    vec![Action::Inject { with: with.clone() }],
                    vec![Action::Repair { with }],
                ));
            }
            for (name, stop, back) in causes {
                for motion in &motions {
                    let name = format!("{name}, motion {motion} held");
                    let mut at = 0.0;
                    let mut steps = Vec::new();
                    let mut expect = Vec::new();
                    let mut push = |action: Action| {
                        at += 1.0;
                        steps.push(Step {
                            t: at,
                            action,
                            note: String::new(),
                        });
                    };
                    let press = |device: &str, pin: Option<&str>, operated: bool| Action::Operate {
                        device: device.into(),
                        pin: pin.map(Into::into),
                        operated,
                    };
                    let ask = |on: bool,
                               note: &str,
                               steps: &mut Vec<Step>,
                               at: &mut f64,
                               expect: &mut Vec<usize>| {
                        *at += 1.0;
                        expect.push(steps.len());
                        steps.push(Step {
                            t: *at,
                            action: Action::Expect {
                                check: Check::Coil {
                                    device: k0.clone(),
                                    on,
                                },
                            },
                            note: note.into(),
                        });
                    };
                    push(press(&s1, None, true));
                    push(press(&s1, None, false));
                    push(press(&a1, Some("E1"), true));
                    push(press(&a1, Some("M1"), true));
                    push(press(&a1, Some(motion), true));
                    ask(
                        true,
                        "the key press starts the crane",
                        &mut steps,
                        &mut at,
                        &mut expect,
                    );
                    for a in stop.clone() {
                        steps.push(Step {
                            t: {
                                at += 1.0;
                                at
                            },
                            action: a,
                            note: String::new(),
                        });
                    }
                    ask(
                        false,
                        "the cause stops the crane",
                        &mut steps,
                        &mut at,
                        &mut expect,
                    );
                    for a in back.clone() {
                        steps.push(Step {
                            t: {
                                at += 1.0;
                                at
                            },
                            action: a,
                            note: String::new(),
                        });
                    }
                    steps.push(Step {
                        t: {
                            at += 1.0;
                            at
                        },
                        action: press(&s1, None, true),
                        note: String::new(),
                    });
                    steps.push(Step {
                        t: {
                            at += 1.0;
                            at
                        },
                        action: press(&s1, None, false),
                        note: String::new(),
                    });
                    ask(
                        false,
                        "put back and reset, key and motions still held: nothing starts by itself",
                        &mut steps,
                        &mut at,
                        &mut expect,
                    );
                    steps.push(Step {
                        t: {
                            at += 1.0;
                            at
                        },
                        action: press(&a1, Some("M1"), false),
                        note: String::new(),
                    });
                    steps.push(Step {
                        t: {
                            at += 1.0;
                            at
                        },
                        action: press(&a1, Some("M1"), true),
                        note: String::new(),
                    });
                    ask(
                        true,
                        "a new press of the main key starts it again",
                        &mut steps,
                        &mut at,
                        &mut expect,
                    );
                    let report = run(
                        &project,
                        &Walkthrough {
                            format: 1,
                            name: "causes".into(),
                            description: String::new(),
                            tail: 0.5,
                            steps,
                        },
                    );
                    for i in expect {
                        let r = &report.steps[i];
                        if r.verdict != Verdict::Pass {
                            failed.push(format!("{id} {k0} {name}: {}", r.note));
                        }
                    }
                }
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
