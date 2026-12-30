//! The limit switches of the crane kit examples really sit in series in a live path: both sides of
//! the contact are wired to something, and the two sides are different nets, so opening the
//! switch in the live view cuts the path instead of changing nothing.

use std::path::{Path, PathBuf};

use novo_core::{Document, Endpoint, Project};
use novo_examples::{build::build_spec, external};

const IDS: [&str; 8] = [
    "crane-cabinet",
    "crane-cabinet-vfd-hoist",
    "crane-simulation",
    "default-crane",
    "gantry-crane",
    "jib-crane",
    "monorail-hoist",
    "two-crane-runway",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_limit_switch_contact_joins_two_wired_nets() {
    let mut total = 0;
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let p = doc.project();
        let netlist = p.netlist();
        for s in p.symbols() {
            let Some(device) = s.device().and_then(|d| p.device(d)) else {
                continue;
            };
            if !device.description.to_lowercase().contains("limit")
                || device.description.to_lowercase().contains("wind")
            {
                continue;
            }
            for group in &s.pass_through {
                if group.len() < 2 {
                    continue;
                }
                total += 1;
                let nets: Vec<_> = group
                    .iter()
                    .map(|&pin| {
                        netlist.net_of(Endpoint::pin(s.id, pin)).unwrap_or_else(|| {
                            panic!("{id}: {} pin {pin} is not wired", device.tag)
                        })
                    })
                    .collect();
                for (i, a) in nets.iter().enumerate() {
                    assert!(
                        netlist.net(*a).endpoints.len() >= 2,
                        "{id}: {} pin {} hangs on nothing",
                        device.tag,
                        group[i]
                    );
                    assert!(
                        nets.iter().skip(i + 1).all(|b| a != b),
                        "{id}: {} has both sides of its contact on one net",
                        device.tag
                    );
                }
            }
        }
    }
    assert!(total >= 4, "only {total} limit switch contacts were found");
}
