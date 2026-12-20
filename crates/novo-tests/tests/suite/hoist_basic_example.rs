//! The basic hoist example (`examples/hoist-basic`) as a machine: the drawn circuit lifts the hook
//! through the up contactor and the brake contactor, the brake holds it when the button is let go,
//! the upper limit stops the climb and the emergency stop drops the motor and the brake.

use novo_core::{Document, Project};
use novo_machine::cosim::StepConfig;
use novo_machine::hoist_loop::{HoistLoop, HoistModule};
use novo_machine::spec;
use novo_sim::machine::HookIs;
use novo_sim::walkthrough::{Action, Check, Verdict, Walkthrough, run_with};

fn example() -> Document {
    let mut doc = Document::default();
    novo_examples::gallery::hoist_basic::build_hoist_basic_example(&mut doc).expect("builds");
    doc
}

fn modules(project: &Project) -> Vec<HoistModule> {
    let mut out = Vec::new();
    for device in project.devices() {
        if !device.properties.contains_key(spec::HOIST_KEY) {
            continue;
        }
        let tag = device.tag.to_string();
        let get = |key: &str| device.properties.get(key).map(|v| v.to_string());
        if let Some(m) = spec::hoist_from_properties(&tag, &tag, &get).expect("hoist data") {
            out.push(m);
        }
    }
    out
}

fn make(project: &Project) -> impl Fn() -> HoistLoop + '_ {
    move || {
        let mut lp = HoistLoop::new(StepConfig::default()).unwrap();
        lp.hoists = modules(project);
        lp
    }
}

fn press(device: &str, operated: bool) -> Action {
    Action::Operate {
        device: device.into(),
        pin: None,
        operated,
    }
}

fn hook(hoist: &str, is: HookIs) -> Action {
    Action::Expect {
        check: Check::Hook {
            hoist: hoist.into(),
            is,
        },
    }
}

fn run(w: &Walkthrough, project: &Project) {
    let report = run_with(project, w, Some(&make(project)));
    for s in &report.steps {
        assert_ne!(s.verdict, Verdict::Fail, "{}: {}", s.label, s.detail);
    }
}

#[test]
fn the_motor_is_a_hoist_bound_to_the_drawn_devices() {
    let doc = example();
    let mods = modules(doc.project());
    assert_eq!(mods.len(), 1, "one hoist");
    let b = &mods[0].binding;
    assert_eq!(b.motor, "=HST+FLD-M1");
    assert_eq!(
        b.brake_feed, None,
        "the rectifier hangs on the motor terminals"
    );
    assert_eq!(b.limits.len(), 2, "two limits");
}

#[test]
fn up_lifts_the_hook_and_the_brake_holds_it_when_let_go() {
    let doc = example();
    let p = doc.project();
    let w = Walkthrough::new("up")
        .at(1.0, press("-S1", true))
        .at(1.2, press("-S1", false))
        .at(2.9, hook("=HST+FLD-M1", HookIs::Above { m: 0.05 }))
        .at(2.9, hook("=HST+FLD-M1", HookIs::Moving));
    run(&w, p);
}

#[test]
fn the_emergency_stop_stops_the_hook_and_the_brake_holds_it() {
    let doc = example();
    let p = doc.project();
    let w = Walkthrough::new("estop")
        .at(1.0, press("-S1", true))
        .at(1.2, press("-S1", false))
        .at(2.0, press("-S0", true))
        .at(2.2, press("-S0", false))
        .at(5.0, hook("=HST+FLD-M1", HookIs::Standing))
        .at(5.0, hook("=HST+FLD-M1", HookIs::Above { m: 0.05 }));
    run(&w, p);
}

fn net(at: &str, is: novo_sim::walkthrough::NetIs) -> Action {
    Action::Expect {
        check: Check::Net { at: at.into(), is },
    }
}

fn coil(device: &str, on: bool) -> Action {
    Action::Expect {
        check: Check::Coil {
            device: device.into(),
            on,
        },
    }
}

#[test]
fn the_brake_is_off_at_rest_before_any_contactor_pulls_in() {
    let doc = example();
    let p = doc.project();
    let w = Walkthrough::new("rest")
        .at(0.5, coil("=HST+FLD-Y1", false))
        .at(0.5, coil("=HST+CAB-K1", false))
        .at(0.5, coil("=HST+CAB-K2", false));
    run(&w, p);
}

#[test]
fn the_upper_limit_cuts_its_rail_when_the_hook_reaches_it() {
    use novo_sim::walkthrough::NetIs;
    let doc = example();
    let p = doc.project();
    // Up held for 30 s: the hook climbs to the upper limit at 4 m and the limit opens.
    let w = Walkthrough::new("limit")
        .at(0.5, net("=HST+FLD-B1:22", NetIs::Carries("+24V".into())))
        .at(0.5, net("=HST+CAB-S0:12", NetIs::Carries("+24V".into())))
        .at(1.0, press("-S1", true))
        .at(30.0, hook("=HST+FLD-M1", HookIs::Above { m: 3.5 }))
        .at(30.0, net("=HST+FLD-B1:22", NetIs::Dead))
        .at(30.0, net("=HST+CAB-S0:12", NetIs::Dead))
        .at(30.0, coil("=HST+CAB-K1", false));
    run(&w, p);
}

#[test]
fn the_brake_rectifier_is_drawn_and_its_output_is_dead_at_rest() {
    use novo_sim::walkthrough::NetIs;
    let doc = example();
    let p = doc.project();
    assert!(
        p.devices().any(|d| d.tag.to_string() == "=HST+FLD-G2"),
        "the brake rectifier -G2 is drawn"
    );
    // A converter's output is live only while its input is energised: at rest the motor
    // terminals carry nothing, so the rectifier output and the brake coil are dead.
    let w = Walkthrough::new("rectifier-rest")
        .at(0.5, net("=HST+FLD-G2:+", NetIs::Dead))
        .at(0.5, coil("=HST+FLD-Y1", false));
    run(&w, p);
}
