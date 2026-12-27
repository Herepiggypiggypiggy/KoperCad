//! The crane kit examples do not start again by themselves (walk rows PW-B-131-kit and PW-B-136):
//! after a radio emergency stop, a motor breaker trip, a lost supply or the cabinet emergency stop the
//! main contactor stays out while the radio main key and a motion contact are still held, and comes
//! back only after the main key was released and pressed again.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};
use novo_sim::walkthrough::{Action, Check, Step, Walkthrough, run};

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
