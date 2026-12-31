//! The interface panel of a bought-in machine: every variant validates and builds, and bad
//! input is refused in plain words.

use novo_core::Document;
use novo_examples::lineup::{MachinePanel, MachineSignal, MachineSupply};
use novo_examples::spec_validate::validate;

fn panel(phases: u8, current_a: f64, signals: usize, stop: bool, curtain: bool) -> MachinePanel {
    MachinePanel {
        id: "machine-panel-test".into(),
        name: "Palletiser".into(),
        key: "PL1".into(),
        plant: "=M".into(),
        short_circuit_ka: 10.0,
        supply: MachineSupply {
            voltage_v: if phases == 3 { 400.0 } else { 230.0 },
            phases,
            current_a,
            cable_m: 15.0,
        },
        signals: (0..signals)
            .map(|i| MachineSignal {
                name: format!("Signal {i}"),
                from_machine: i % 2 == 0,
                analog: i % 5 == 4,
            })
            .collect(),
        emergency_stop: stop,
        light_curtain: curtain,
        guard_door: !curtain,
        left_out: Vec::new(),
    }
}

#[test]
fn every_kind_of_panel_validates_and_builds() {
    for p in [
        panel(3, 20.0, 9, true, true),
        panel(3, 40.0, 0, true, false),
        panel(1, 6.0, 6, false, false),
        panel(1, 10.0, 13, false, true),
    ] {
        let spec = p.build_spec().unwrap();
        assert_eq!(validate(&spec), vec![], "{p:?}");
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    }
}

#[test]
fn bad_input_is_refused() {
    for p in [
        panel(3, 0.0, 1, true, false),
        panel(2, 10.0, 1, true, false),
        panel(3, 80.0, 1, true, false),
        panel(3, 10.0, 25, true, false),
    ] {
        assert!(p.generate().is_err(), "{p:?}");
    }
    // Over the limit, the message names the limit that really applies and where it comes from.
    let why = panel(3, 55.0, 1, true, false)
        .generate()
        .err()
        .unwrap()
        .to_string();
    assert!(
        why.starts_with("55.0 A is more than the 50.4 A this panel takes"),
        "{why}"
    );
    assert!(why.contains("1.25 times") && why.contains("63 A"), "{why}");
    assert!(panel(3, 50.0, 1, true, false).generate().is_ok());
}

#[test]
fn the_only_warning_of_a_panel_is_the_unused_test_output_of_the_curtain_relay() {
    let mut doc = Document::default();
    let spec = panel(3, 20.0, 9, true, true).build_spec().unwrap();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let warnings: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .map(|p| p.message)
        .collect();
    assert_eq!(warnings, ["=M+CAB-K5: S11, S21 not connected"]);
}

/// Every safety device of a panel in Live: nothing runs before the resets, each device drops both
/// supply contactors, putting it back starts nothing, and only its own reset does.
mod live {
    use super::*;
    use novo_sim::inject::Defect;
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};

    const K: [&str; 2] = ["=M+CAB-K20", "=M+CAB-K21"];
    /// (the field device, the reset button of its relay).
    const DEVICES: [(&str, &str); 4] = [
        ("=M+FLD-S41", "=M+CAB-S51"),
        ("=M+FLD-S42", "=M+CAB-S51"),
        ("=M+FLD-B2", "=M+CAB-S62"),
        ("=M+FLD-S60", "=M+CAB-S61"),
    ];

    struct Script(f64, Vec<Step>);

    impl Script {
        fn push(&mut self, action: Action, note: &str) {
            self.0 += 0.3;
            self.1.push(Step {
                t: self.0,
                action,
                note: note.into(),
            });
        }
        fn hold(&mut self, device: &str, operated: bool) {
            let action = Action::Operate {
                device: device.into(),
                pin: None,
                operated,
            };
            self.push(action, "");
        }
        fn press(&mut self, device: &str) {
            self.hold(device, true);
            self.hold(device, false);
        }
        fn contactors(&mut self, on: bool, note: &str) {
            for device in K {
                let check = Check::Coil {
                    device: device.into(),
                    on,
                };
                self.push(Action::Expect { check }, note);
            }
        }
    }

    fn failures(doc: &Document, steps: Vec<Step>) -> String {
        let report = run(
            doc.project(),
            &Walkthrough {
                format: 1,
                name: "machine panel".into(),
                description: String::new(),
                tail: 0.5,
                steps,
            },
        );
        report
            .steps
            .iter()
            .filter(|s| s.verdict == Verdict::Fail)
            .map(|s| format!("t={} {} ({}): {}", s.t, s.label, s.note, s.detail))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Two contactors in series: one welded still leaves the other to cut the supply, and its
    /// open mirror contact keeps the relay that was tripped from being reset. Each device alone,
    /// so that every relay's own reset loop is what refuses.
    #[test]
    fn a_welded_supply_contactor_is_stopped_by_the_other_and_refuses_the_next_reset() {
        for welded in K {
            let mut p = panel(3, 20.0, 0, true, true);
            p.guard_door = true;
            let mut doc = Document::default();
            novo_examples::build::build_spec(&mut doc, &p.build_spec().unwrap()).unwrap();
            let other = K.into_iter().find(|k| *k != welded).unwrap();
            for (device, reset) in DEVICES {
                let mut s = Script(0.0, Vec::new());
                for reset in ["=M+CAB-S51", "=M+CAB-S62", "=M+CAB-S61"] {
                    s.press(reset);
                }
                s.contactors(true, "running");
                s.push(
                    Action::Inject {
                        with: Defect::ContactWelded {
                            device: welded.into(),
                            pin: None,
                            mirror: true,
                        },
                    },
                    "weld",
                );
                s.hold(device, true);
                let off = Check::Coil {
                    device: other.into(),
                    on: false,
                };
                s.push(Action::Expect { check: off.clone() }, "the other one drops");
                s.hold(device, false);
                s.press(reset);
                s.push(Action::Expect { check: off }, "the reset is refused");
                assert_eq!(failures(&doc, s.1), "", "{welded} welded, {device}");
            }
        }
    }

    #[test]
    fn every_safety_device_stops_the_machine_and_only_a_reset_starts_it_again() {
        let mut p = panel(3, 20.0, 0, true, true);
        p.guard_door = true;
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &p.build_spec().unwrap()).unwrap();
        let mut s = Script(0.0, Vec::new());
        s.contactors(false, "nothing before a reset");
        for reset in ["=M+CAB-S51", "=M+CAB-S62", "=M+CAB-S61"] {
            s.contactors(false, "not before the last reset");
            s.press(reset);
        }
        s.contactors(true, "all three reset");
        for (device, reset) in DEVICES {
            s.hold(device, true);
            s.contactors(false, &format!("{device} stops it"));
            s.press(reset);
            s.contactors(
                false,
                &format!("{device} still operated: the reset does nothing"),
            );
            s.hold(device, false);
            s.contactors(
                false,
                &format!("{device} put back: nothing starts by itself"),
            );
            s.press(reset);
            s.contactors(true, &format!("{device}: reset starts it again"));
        }
        assert_eq!(failures(&doc, s.1), "");
    }
}
