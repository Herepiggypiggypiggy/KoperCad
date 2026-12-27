//! The end limits of the crane kit examples stop their motion (PW-B-203). A hoist upper limit, a
//! lower limit or a travel end limit used to drop only the fast step: the hoist went on up in the
//! slow step. Now the limit sits in the line of the direction relay, so opening it drops that
//! direction at every speed and leaves the opposite direction free.

use std::path::{Path, PathBuf};

use novo_core::{Document, Endpoint, Project, SymbolId};
use novo_examples::{build::build_spec, external};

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

/// The device tag of the relay coil a limit switch feeds in series, walking from the pin through
/// two-pin parts (NC contacts of interlocks) only. `None` when the walk leaves the line.
fn coil_fed_by(project: &Project, limit: SymbolId, out_pin: u16) -> Option<String> {
    let netlist = project.netlist();
    let mut prev = limit;
    let mut pin = out_pin;
    for _ in 0..8 {
        let net = netlist.net_of(Endpoint::pin(prev, pin))?;
        let mut others = Vec::new();
        for e in &netlist.net(net).endpoints {
            match e {
                Endpoint::Pin { symbol, pin: p } if *symbol != prev => others.push((*symbol, *p)),
                Endpoint::Pin { .. } => {}
                _ => return None,
            }
        }
        let [(sym, entry)] = others[..] else {
            return None;
        };
        let s = project.symbol(sym)?;
        if s.symbol.0.contains("coils/") {
            let device = project.device(s.device()?)?;
            return Some(device.tag.to_string());
        }
        let group = s.pass_through.iter().find(|g| g.contains(&entry))?;
        let next = group.iter().copied().find(|&p| p != entry)?;
        prev = sym;
        pin = next;
    }
    None
}

#[test]
fn every_end_limit_stops_its_direction_at_every_speed() {
    let mut checked = 0;
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap();
        let p = doc.project();
        // limit tag -> the direction relay its contact is in series with
        let mut fed: Vec<(String, String)> = Vec::new();
        for s in p.symbols() {
            let Some(device) = s.device().and_then(|d| p.device(d)) else {
                continue;
            };
            let d = device.description.to_lowercase();
            if !(d.contains("upper limit") || d.contains("lower limit") || d.contains("end limit"))
            {
                continue;
            }
            assert!(
                !d.contains("fast step"),
                "{id}: {} is described as dropping the fast step only",
                device.tag
            );
            let group = s.pass_through.iter().find(|g| g.len() == 2).unwrap();
            let coils: Vec<String> = group
                .iter()
                .filter_map(|&pin| coil_fed_by(p, s.id, pin))
                .collect();
            assert_eq!(
                coils.len(),
                1,
                "{id}: {} is not in series with exactly one direction relay coil",
                device.tag
            );
            fed.push((device.tag.to_string(), coils[0].clone()));
            checked += 1;
        }
        assert!(fed.len() >= 4, "{id}: only {} end limits found", fed.len());
        // every limit has its own relay: opening one leaves the opposite direction free
        let mut coils: Vec<&String> = fed.iter().map(|(_, c)| c).collect();
        coils.sort();
        coils.dedup();
        assert_eq!(
            coils.len(),
            fed.len(),
            "{id}: two limits share one relay: {fed:?}"
        );
    }
    assert!(checked >= 28, "only {checked} limits were found");
}
