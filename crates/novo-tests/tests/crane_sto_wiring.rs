//! B7-435: a relay the drive example names as a safe torque off channel switches that input of the
//! drive in the drawing, not only in the drive's properties.

use std::path::{Path, PathBuf};

use novo_core::{Document, Endpoint, Project};
use novo_examples::{build::build_spec, external};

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
