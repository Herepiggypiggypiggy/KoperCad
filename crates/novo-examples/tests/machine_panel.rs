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
    assert_eq!(warnings, ["=M+CAB-K5: S21 not connected"]);
}
