//! What the supply and control circuit fault lessons (TIN-211) say the meter shows, read from the
//! same solution the Live view and the Measure card use: each planted fault gives the reading the
//! lesson quotes, and the healthy twin reading is the one the lesson compares it with.

use std::collections::BTreeSet;

use novo_core::{Document, Endpoint, Project};
use novo_sim::inject::{Defect, DefectSet};
use novo_sim::measure::{Quantity, Reading, take};
use novo_sim::walkthrough::{Action, Check, Verdict, Walkthrough, run};
use novo_sim::{Clock, PoleState, rest_state};

fn example(id: &str) -> Project {
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == id)
        .expect("the example is registered");
    let mut doc = Document::new(Project::default());
    (spec.build)(&mut doc).expect("the example builds");
    doc.project().clone()
}

fn read(project: &Project, fault: Defect, quantity: Quantity, a: &str, b: &str) -> Reading {
    let pin = |text: &str| {
        let p = novo_learn::check::pins_named(project, text)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no pin {text}"));
        Endpoint::pin(p.symbol, p.pin)
    };
    let mut set = DefectSet::new();
    set.inject(fault);
    let prepared = set.prepare(project);
    assert!(prepared.problems.is_empty(), "{:?}", prepared.problems);
    let manual: PoleState = rest_state(project);
    let none = BTreeSet::new();
    let mut clock = Clock::default();
    let settled = prepared.settle(project, &manual, &none, &none, &mut clock);
    take(
        prepared.project(project),
        prepared.netlist(),
        &settled,
        &manual,
        prepared.faults(),
        &none,
        quantity,
        pin(a),
        Some(pin(b)),
    )
}

fn stuck(device: &str, pin: Option<&str>) -> Defect {
    Defect::ContactStuckOpen {
        device: device.into(),
        pin: pin.map(str::to_owned),
    }
}

#[test]
fn the_one_fuse_lesson_says_the_blown_fuse_has_the_phase_voltage_across_it() {
    let p = example("motor-starter");
    let fault = || stuck("-F1", Some("5"));
    let good = read(&p, fault(), Quantity::Voltage, "-F1:1", "-F1:2");
    assert!(good.value.abs() <= 1.0, "{}", good.text);
    let blown = read(&p, fault(), Quantity::Voltage, "-F1:5", "-F1:6");
    assert!(
        (200.0..=260.0).contains(&blown.value.abs()),
        "{}",
        blown.text
    );
}

#[test]
fn the_main_fuses_lesson_says_four_hundred_volts_go_in_and_nothing_comes_out() {
    let p = example("motor-starter");
    let fault = || Defect::Tripped {
        device: "-F1".into(),
    };
    let before = read(&p, fault(), Quantity::Voltage, "-F1:1", "-F1:3");
    assert!(before.value.abs() >= 300.0, "{}", before.text);
    let after = read(&p, fault(), Quantity::Voltage, "-F1:2", "-F1:4");
    assert!(after.value.abs() <= 1.0, "{}", after.text);
}

#[test]
fn the_control_breaker_lesson_says_the_breaker_reads_open_and_the_stop_button_closed() {
    let p = example("motor-starter");
    let fault = || stuck("-F3", None);
    assert!(!read(&p, fault(), Quantity::Resistance, "-S0:11", "-S0:12").open);
    assert!(read(&p, fault(), Quantity::Resistance, "-F3:1", "-F3:2").open);
}

#[test]
fn the_interlock_lesson_says_only_the_interlock_reads_open() {
    let p = example("roller-door");
    let fault = || stuck("-K2", Some("11"));
    assert!(!read(&p, fault(), Quantity::Resistance, "-S3:11", "-S3:12").open);
    assert!(!read(&p, fault(), Quantity::Resistance, "-Q1:11", "-Q1:12").open);
    assert!(read(&p, fault(), Quantity::Resistance, "-K2:11", "-K2:12").open);
}

/// B7-673: after the down button, -K2 holds itself in until stop, so the interlock lesson has the
/// learner press stop before it meters the contacts "with -K2 released".
#[test]
fn the_interlock_lesson_says_down_holds_itself_in_until_stop_drops_it() {
    let p = example("roller-door");
    let press = |device: &str, operated: bool| Action::Operate {
        device: device.into(),
        pin: None,
        operated,
    };
    let coil = |on: bool| Action::Expect {
        check: Check::Coil {
            device: "-K2".into(),
            on,
        },
    };
    let w = Walkthrough::new("down seals in")
        .at(
            0.1,
            Action::Inject {
                with: stuck("-K2", Some("11")),
            },
        )
        .at(0.3, press("-S2", true))
        .at(0.7, press("-S2", false))
        .at(1.2, coil(true))
        .at(1.5, press("-S3", true))
        .at(1.9, press("-S3", false))
        .at(2.5, coil(false));
    let report = run(&p, &w);
    for step in &report.steps {
        assert_ne!(
            step.verdict,
            Verdict::Fail,
            "{}: {}",
            step.label,
            step.detail
        );
    }
}

#[test]
fn the_overload_contact_lesson_says_the_coil_reads_ohms_and_the_contact_open() {
    let p = example("motor-starter");
    let fault = || stuck("-F2", Some("95"));
    assert!(!read(&p, fault(), Quantity::Resistance, "-K1:A1", "-K1:A2").open);
    assert!(read(&p, fault(), Quantity::Resistance, "-F2:95", "-F2:96").open);
}
