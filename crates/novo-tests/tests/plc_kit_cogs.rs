//! The PLC kit's cogs: each loads, and its program does what its header says.

use std::path::Path;

use novo_sim::cog::load_cog;
use novo_sim::program::{Address, Program, Runtime, Value};

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/plc-kit/pack/data/cogs")
}

fn run(name: &str) -> Runtime {
    let cog = load_cog(&folder(), &format!("{name}.cog.toml")).unwrap_or_else(|e| panic!("{e}"));
    Runtime::new(Program::parse(&cog.st).unwrap())
}

/// Sets the input bits (`%IX0.n`) and scans for `seconds` in steps of 100 ms.
fn scan(rt: &mut Runtime, inputs: &[bool], seconds: f64) {
    for (bit, v) in inputs.iter().enumerate() {
        let address = Address::parse(&format!("%IX0.{bit}")).unwrap();
        rt.set_input(address, Value::Bool(*v));
    }
    for _ in 0..(seconds * 10.0).round() as usize {
        rt.scan(100_000).unwrap();
    }
}

fn on(rt: &Runtime, name: &str) -> bool {
    rt.number(name).unwrap() > 0.5
}

#[test]
fn a_valve_leaves_closed_at_once_and_reports_open_after_the_travel() {
    let mut rt = run("plc-valve-feedback");
    scan(&mut rt, &[false], 0.5);
    assert!(on(&rt, "is_closed") && !on(&rt, "is_open"));
    scan(&mut rt, &[true], 1.0);
    assert!(!on(&rt, "is_closed") && !on(&rt, "is_open"), "travelling");
    scan(&mut rt, &[true], 2.5);
    assert!(on(&rt, "is_open"));
    scan(&mut rt, &[false], 1.0);
    assert!(!on(&rt, "is_open") && !on(&rt, "is_closed"), "closing");
    scan(&mut rt, &[false], 2.5);
    assert!(on(&rt, "is_closed"));
}

#[test]
fn a_watchdog_drops_when_the_heartbeat_stops() {
    let mut rt = run("plc-watchdog-relay");
    scan(&mut rt, &[true, false], 0.5);
    assert!(!on(&rt, "healthy"), "no beat seen yet");
    for i in 0..6 {
        scan(&mut rt, &[true, i % 2 == 0], 0.5);
    }
    assert!(on(&rt, "healthy"));
    scan(&mut rt, &[true, true], 3.0);
    assert!(!on(&rt, "healthy"), "stuck heartbeat");
}

#[test]
fn bus_loss_drops_the_enable_until_a_reset() {
    let mut rt = run("plc-bus-loss-relay");
    let ok = |link, reset| [true, link, reset];
    scan(&mut rt, &ok(true, false), 0.5);
    assert!(!on(&rt, "enable"), "no restart by itself");
    scan(&mut rt, &ok(true, true), 0.2);
    scan(&mut rt, &ok(true, false), 0.2);
    assert!(on(&rt, "enable"));
    scan(&mut rt, &ok(false, false), 0.2);
    assert!(!on(&rt, "enable"));
    scan(&mut rt, &ok(true, false), 0.5);
    assert!(!on(&rt, "enable"), "a returning bus does not restart it");
}
