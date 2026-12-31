//! The meter readings the TIN-211 motor fault lessons quote, taken on the example starter with the
//! fault each lesson plants (`novo_sim::measure`, as the Measure card does).

use std::collections::BTreeSet;

use novo_core::{Endpoint, Project, SymbolId};
use novo_sim::inject::{Defect, DefectSet};
use novo_sim::measure::{Quantity, Reading, take};
use novo_sim::{Clock, PoleState, rest_state, settle_faulted};

use crate::actions::Action as AppAction;
use crate::app::gate1_tests::Drive;

fn example() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, AppAction::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

/// The reading between `a` and `b` (or clamped at `a`) with start pressed and let go.
fn read(
    project: &Project,
    fault: Option<Defect>,
    q: Quantity,
    a: &str,
    b: Option<&str>,
) -> Reading {
    let mut defects = DefectSet::new();
    if let Some(fault) = fault {
        defects.inject(fault);
    }
    let prepared = defects.prepare(project);
    assert!(prepared.problems.is_empty(), "{:?}", prepared.problems);
    let faulted = prepared.project(project);
    let netlist = prepared.netlist().clone();
    let faults = prepared.faults().clone();
    let start = project
        .devices()
        .find(|d| d.tag.to_string().ends_with("-S1"))
        .expect("the start button")
        .id;
    let start = project.symbols_of_device(start)[0].id;
    let rest = rest_state(project);
    let mut pressed: PoleState = rest.clone();
    pressed.set(start, 0, true);
    let mut clock = Clock::default();
    let mut held: BTreeSet<SymbolId> = BTreeSet::new();
    let mut settled = settle_faulted(
        faulted,
        &netlist,
        &pressed,
        &BTreeSet::new(),
        &held,
        &mut clock,
        &faults,
    );
    for _ in 0..3 {
        held = settled.energized.clone();
        settled = settle_faulted(
            faulted,
            &netlist,
            &rest,
            &BTreeSet::new(),
            &held,
            &mut clock,
            &faults,
        );
    }
    let pin = |text: &str| -> Endpoint {
        let p = novo_learn::check::pins_named(project, text)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no pin {text}"));
        Endpoint::pin(p.symbol, p.pin)
    };
    take(
        faulted,
        &netlist,
        &settled,
        &rest,
        &faults,
        &BTreeSet::new(),
        q,
        pin(a),
        b.map(pin),
    )
}

fn open_at(at: &str) -> Option<Defect> {
    Some(Defect::ConductorOpen { at: at.into() })
}

fn overload(percent: u32) -> Option<Defect> {
    Some(Defect::Overload {
        device: "-M1".into(),
        percent,
    })
}

fn volts(project: &Project, fault: Option<Defect>, a: &str, b: &str) -> f64 {
    let r = read(project, fault, Quantity::Voltage, a, Some(b));
    assert!(!r.open, "{a} to {b}: {}", r.text);
    r.value.abs()
}

fn near(value: f64, want: f64, within: f64) {
    assert!((value - want).abs() <= within, "{value} is not {want}");
}

#[test]
fn the_motor_lead_lesson_reads_200_volts_at_the_open_terminal_and_400_at_the_relay() {
    let (_dir, d) = example();
    let p = project(&d);
    let f = || open_at("-M1:V1");
    near(volts(p, f(), "-M1:U1", "-M1:V1"), 200.0, 10.0);
    near(volts(p, f(), "-M1:U1", "-M1:W1"), 400.0, 5.0);
    near(volts(p, f(), "-F2:2", "-F2:4"), 400.0, 5.0);
    near(volts(p, None, "-M1:U1", "-M1:V1"), 400.0, 5.0);
}

#[test]
fn the_upstream_lesson_reads_the_lost_phase_back_to_the_supply_terminal() {
    let (_dir, d) = example();
    let p = project(&d);
    let f = || open_at("-F1:5");
    near(volts(p, f(), "-F2:2", "-F2:6"), 200.0, 10.0);
    near(volts(p, f(), "-F1:1", "-F1:5"), 200.0, 10.0);
    near(volts(p, f(), "-F1:5", "-F1:6"), 0.0, 1.0);
    near(volts(p, f(), "-F1:1", "-X0:L3"), 400.0, 5.0);
    near(volts(p, None, "-F1:1", "-F1:5"), 400.0, 5.0);
}

#[test]
fn the_overload_lessons_clamp_the_currents_they_quote() {
    let (_dir, d) = example();
    let p = project(&d);
    let amps = |fault| read(p, fault, Quantity::Current, "-F2:2", None).value;
    near(amps(None), 4.59, 0.05);
    near(amps(overload(140)), 6.42, 0.05);
    near(amps(overload(170)), 7.80, 0.05);
}

#[test]
fn the_earth_lead_lesson_reads_open_at_the_motor_and_sound_in_the_cabinet() {
    let (_dir, d) = example();
    let p = project(&d);
    let ohms = |fault, a: &str, b: &str| read(p, fault, Quantity::Resistance, a, Some(b));
    let f = || open_at("-M1:PE");
    assert!(ohms(f(), "-M1:PE", "-X1:PE").open);
    assert!(!ohms(f(), "-X1:PE", "-X0:PE").open);
    let sound = ohms(None, "-M1:PE", "-X1:PE");
    assert!(!sound.open && sound.value < 1.0, "{}", sound.text);
}
