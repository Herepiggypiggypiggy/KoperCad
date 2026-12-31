//! B7-435: a relay the drive example names as a safe torque off channel switches that input of the
//! drive in the drawing, not only in the drive's properties. In the live view the inputs carry the
//! drive's 24 V while the crane is switched on and lose it at the emergency stop, each through its
//! own relay.

use std::path::{Path, PathBuf};

use novo_core::{Document, Endpoint, Project};
use novo_examples::{build::build_spec, external};
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Check, NetIs, Verdict, Walkthrough, run as walk};

/// Example, relay of channel A, relay of channel B, the drives they stop.
const STO: [(&str, &str, &str, &[&str]); 4] = [
    (
        "crane-cabinet-vfd-hoist",
        "=CRN+CAB-K17",
        "=CRN+CAB-K18",
        &["=CRN+CAB-U11"],
    ),
    (
        "gantry-crane",
        "=GNT+CAB-K17",
        "=GNT+CAB-K18",
        &["=GNT+CAB-U21", "=GNT+CAB-U22", "=GNT+CAB-U23"],
    ),
    (
        "two-crane-runway",
        "=CRN+CAB1-K17",
        "=CRN+CAB1-K18",
        &["=CRN+CAB1-U21", "=CRN+CAB1-U22"],
    ),
    (
        "two-crane-runway",
        "=CRN+CAB2-K17",
        "=CRN+CAB2-K18",
        &["=CRN+CAB2-U21", "=CRN+CAB2-U22"],
    ),
];

fn built(id: &str) -> Project {
    let kit: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples")
        .join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    doc.project().clone()
}

/// The pins of `tag`'s symbols that are named `pin`.
fn pins(project: &Project, tag: &str, pin: &str) -> Vec<Endpoint> {
    project
        .devices()
        .filter(|d| d.tag.to_string() == tag)
        .flat_map(|d| project.symbols_of_device(d.id))
        .flat_map(|s| {
            s.pins
                .iter()
                .enumerate()
                .filter(|(_, p)| p.name == pin)
                .map(|(i, _)| Endpoint::pin(s.id, u16::try_from(i).unwrap()))
        })
        .collect()
}

#[test]
fn a_safe_torque_off_relay_switches_the_input_of_each_drive_it_stops() {
    let mut missing = Vec::new();
    for (id, a, b, drives) in STO {
        let project = built(id);
        let netlist = project.netlist();
        for (relay, input) in [(a, "STO_A"), (b, "STO_B")] {
            // The make contacts of the relay, by the pins that leave it (14, 24).
            let outputs: Vec<_> = ["14", "24"]
                .iter()
                .flat_map(|p| pins(&project, relay, p))
                .filter_map(|e| netlist.net_of(e))
                .collect();
            for drive in drives {
                let wired = pins(&project, drive, input)
                    .into_iter()
                    .filter_map(|e| netlist.net_of(e))
                    .any(|n| outputs.contains(&n));
                if !wired {
                    missing.push(format!("{id}: {relay} does not switch {input} of {drive}"));
                }
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// The radio and the monitored reset switch the crane with the cabinet `prefix` on.
fn switch_on(prefix: &str) -> Vec<Action> {
    let operate = |device: &str, pin: Option<&str>, operated| Action::Operate {
        device: format!("{prefix}{device}"),
        pin: pin.map(Into::into),
        operated,
    };
    vec![
        operate("S1", None, true),
        operate("S1", None, false),
        operate("A1", Some("E1"), true),
        operate("A1", Some("M1"), true),
    ]
}

/// What `steps` leave on the STO inputs of `drives`, compared with whether channel A and B should
/// be fed.
fn inputs_after(
    project: &Project,
    steps: &[Action],
    drives: &[&str],
    supply: &str,
    fed: [bool; 2],
) -> Vec<String> {
    let mut w = Walkthrough::new("safe torque off");
    let mut t = 1.0;
    for step in steps {
        w = w.at(t, step.clone());
        t += 0.5;
    }
    let mut asked = Vec::new();
    for drive in drives {
        for (input, fed) in ["STO_A", "STO_B"].iter().zip(fed) {
            let is = if fed {
                NetIs::Carries(supply.into())
            } else {
                NetIs::Dead
            };
            let at = format!("{drive}:{input}");
            let check = Check::Net { at: at.clone(), is };
            w = w.at(t + 1.0, Action::Expect { check });
            asked.push(format!("{at} fed={fed}"));
        }
    }
    let report = walk(project, &w);
    report.steps[steps.len()..]
        .iter()
        .zip(asked)
        .filter(|(step, _)| step.verdict != Verdict::Pass)
        .map(|(step, asked)| format!("expected {asked}: {step:?}"))
        .collect()
}

#[test]
fn the_safe_torque_off_inputs_are_fed_when_on_and_dead_after_the_emergency_stop() {
    let mut bad = Vec::new();
    for (id, a, b, drives) in STO {
        let project = built(id);
        let prefix = &a[..a.len() - "K17".len()];
        let supply = match prefix.strip_prefix("=CRN+CAB") {
            Some("1-") => "C1.DRIVE_24V",
            Some("2-") => "C2.DRIVE_24V",
            _ => "DRIVE_24V",
        };
        let on = switch_on(prefix);
        let then = |action| [on.clone(), vec![action]].concat();
        let stopped = then(Action::Operate {
            device: format!("{prefix}S0"),
            pin: None,
            operated: true,
        });
        let coil_open = |relay: &str| {
            then(Action::Inject {
                with: Defect::CoilOpen {
                    device: relay.into(),
                },
            })
        };
        for (case, steps, fed) in [
            ("switched on", on.clone(), [true, true]),
            ("emergency stop", stopped, [false, false]),
            ("channel A relay open", coil_open(a), [false, true]),
            ("channel B relay open", coil_open(b), [true, false]),
        ] {
            for fault in inputs_after(&project, &steps, drives, supply, fed) {
                bad.push(format!("{id}, {case}: {fault}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// PW-B-167: each drive of the crane examples states the 24 V it makes, so Live view can take it
/// away with the drive's mains. Nothing else ties the two together.
#[test]
fn every_drives_own_24v_is_stated_on_the_drive() {
    for id in [
        "crane-cabinet-vfd-hoist",
        "crane-cabinet",
        "crane-simulation",
        "gantry-crane",
        "jib-crane",
        "monorail-hoist",
        "two-crane-runway",
    ] {
        let project = built(id);
        let stated: std::collections::BTreeSet<String> = project
            .devices()
            .filter_map(|d| match d.properties.get(novo_sim::OWN_SUPPLY_KEY) {
                Some(novo_core::Value::Text(t)) => Some(t),
                _ => None,
            })
            .flat_map(|t| t.split(',').map(|n| n.trim().to_owned()))
            .collect();
        let drawn: std::collections::BTreeSet<String> = project
            .potentials()
            .filter(|p| p.name.contains("24V.U") || p.name == "DRIVE_24V")
            .map(|p| p.name.clone())
            .collect();
        assert!(!drawn.is_empty(), "{id}");
        assert_eq!(stated, drawn, "{id}");
        assert_eq!(novo_sim::own_supply_problems(&project), [], "{id}");
    }
}

/// What a user types in the inspector's "Add property" box is the key that Live view reads.
#[test]
fn own_supply_can_be_typed_in_the_inspector() {
    assert_eq!(
        novo_parts::property_key("Own supply").as_deref(),
        Some(novo_sim::OWN_SUPPLY_KEY)
    );
}
