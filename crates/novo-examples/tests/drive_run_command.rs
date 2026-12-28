//! A drive whose run input is drawn (`U1:DI1`) gives its motor nothing until the input is fed:
//! in the pump station the drive is powered by -K1, but the pump may only run while -K11 is in
//! (selector on and water present).

use novo_core::{Document, Project};
use novo_sim::walkthrough::{Action, Check, MotorIs, Step, Verdict, Walkthrough, run};

#[test]
fn a_pump_runs_only_while_its_run_relay_feeds_the_drive() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::all_examples(&root)
        .into_iter()
        .find(|s| s.id == "pump-station")
        .expect("the pump station is shipped");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap();

    let operate = |t: f64, device: &str, operated: bool| Step {
        t,
        action: Action::Operate {
            device: device.into(),
            pin: None,
            operated,
        },
        note: String::new(),
    };
    let pump = |t: f64, is: MotorIs, note: &str| Step {
        t,
        action: Action::Expect {
            check: Check::Motor {
                device: "=PMP+FLD-M1".into(),
                is,
            },
        },
        note: note.into(),
    };
    let walk = Walkthrough {
        format: 1,
        name: "pump".into(),
        description: String::new(),
        tail: 0.5,
        steps: vec![
            operate(0.2, "=PMP+CAB-S1", true),
            operate(0.4, "=PMP+CAB-S1", false),
            operate(0.6, "=PMP+CAB-S10", true),
            operate(0.8, "=PMP+CAB-S10", false),
            pump(2.0, MotorIs::Stopped, "drive powered, selector off"),
            operate(2.2, "=PMP+CAB-S11", true),
            pump(4.0, MotorIs::Running, "selector on, water there"),
            operate(4.2, "=PMP+FLD-B2", true),
            pump(6.0, MotorIs::Stopped, "low water"),
            operate(6.2, "=PMP+FLD-B2", false),
            pump(8.0, MotorIs::Running, "water back"),
            operate(8.2, "=PMP+CAB-S11", false),
            pump(10.0, MotorIs::Stopped, "selector off again"),
        ],
    };
    let failed: Vec<String> = run(doc.project(), &walk)
        .steps
        .into_iter()
        .filter(|s| s.verdict == Verdict::Fail)
        .map(|s| format!("{}: {}", s.t, s.note))
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}
