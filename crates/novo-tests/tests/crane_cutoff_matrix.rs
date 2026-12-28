//! Crane travel cut-off grid and direction logic: every combination of the per-direction limit choices
//! (end limit stops fast, end limit stops all motion, anti-collision) of the bridge and the crab, with
//! every drive kind, both temperature sensor kinds and the status lamps, generates a project that builds,
//! and the travel pages (limits, direction control, temperature monitoring, status lamp) leave no pin
//! open, no wire on another wire, no short and no interruption point without its partner.
//!
//! The pages of the pendant, the E-stop chain and the power pages are not part of this test: they are
//! checked by the generator gate (lane P).

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use novo_checks::ProblemKind;
use novo_core::{Document, Project};
use novo_examples::crane_profile::run::{KitFiles, run};
use serde_json::{Value, json};

fn data() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data")
}

fn read_all(dir: &str, suffix: &str) -> Vec<String> {
    let mut files: Vec<_> = std::fs::read_dir(data().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(suffix))
        .collect();
    files.sort();
    files
        .iter()
        .map(|f| std::fs::read_to_string(f).unwrap())
        .collect()
}

/// The problems of the generated project on the travel pages, as `kind page-title message` lines.
fn problems(values: Value) -> Vec<String> {
    let sets = read_all("modules", ".module-set.toml");
    let rules = read_all("rules", ".rules.toml");
    let maps = read_all("symbols", ".symbols.toml");
    let profile =
        std::fs::read_to_string(data().join("standards/neutral-crane-basic.standard.toml"))
            .unwrap();
    let files = KitFiles {
        module_sets: sets.iter().map(String::as_str).collect(),
        profile: &profile,
        rules: &rules[0],
        symbol_map: &maps[0],
        parts: Vec::new(),
    };
    let lib = novo_symbols::Library::builtin().unwrap();
    let mut v = json!({"doc.cabinet_layout": true, "doc.install_overview": true, "doc.layout_any": true, "ext.count": 0});
    for (k, x) in values.as_object().unwrap() {
        v[k] = x.clone();
    }
    let answers = json!({
        "values": v,
        "cranes": [{ "motors": {
            "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0 },
            "crab": { "current_fast_a": 6.0, "current_slow_a": 2.0 },
            "hoist": { "current_fast_a": 20.0, "current_slow_a": 6.0 },
        } }],
    });
    let out = run(&files, &lib, &answers).unwrap_or_else(|e| panic!("{e}: {values}"));
    if let Ok(dir) = std::env::var("DUMP") {
        let t = &out.projects[0].texts;
        for (n, x) in [
            ("devices", &t.devices),
            ("drawing", &t.drawing),
            ("wiring", &t.wiring),
        ] {
            std::fs::write(format!("{dir}/{n}.toml"), x).unwrap();
        }
    }
    let spec = out.projects[0].texts.parse().unwrap();
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    if let Ok(path) = std::env::var("PDF") {
        let bytes = novo_pdf::export_pdf(doc.project(), &novo_pdf::PdfOptions::default()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let mut lines = Vec::new();
    // The generator gate's diagonal-wire finding, kept to the travel and status pages.
    for f in novo_examples::gates::crane::crane_project_gate(
        doc.project(),
        novo_examples::gates::crane::CraneKind::Single,
    )
    .findings
    .iter()
    .filter(|f| f.code == "diagonal-wire")
    {
        let m = f.message.to_lowercase();
        if (m.contains("travel") || m.contains("status lamp")) && !m.contains("power") {
            lines.push(format!("Diagonal | {}", f.message));
        }
    }
    for p in novo_checks::check(doc.project()) {
        if !matches!(
            p.kind,
            ProblemKind::UnconnectedPin
                | ProblemKind::WireOverlap
                | ProblemKind::ZeroLengthWire
                | ProblemKind::OpenWire
                | ProblemKind::DanglingJunction
                | ProblemKind::PotentialConflict
                | ProblemKind::LoneInterruption
                | ProblemKind::CoilSupply
        ) {
            continue;
        }
        let Some(page) = p.page.and_then(|id| doc.project().page(id)) else {
            continue;
        };
        let structure = page.structure.to_string();
        let travel = structure.contains("WTRV")
            || structure.contains("CRB")
            || page.title.to_lowercase().contains("status lamp");
        // The power pages are the generator gate's (terminal sides), not the cut-off logic's.
        if !travel || page.title.to_lowercase().contains("power") {
            continue;
        }
        lines.push(format!("{:?} | {} | {}", p.kind, page.title, p.message));
    }
    lines
}

/// One generated crane for the combination number `bits` (0..64) and a bridge drive kind.
fn combo(drive: &str, bits: u32) -> Value {
    let b = |i: u32| bits >> i & 1 == 1;
    let kinds = ["1speed", "2speed", "vfd"];
    let shift = kinds.iter().position(|k| *k == drive).unwrap();
    let crab = kinds[(shift + bits as usize) % 3];
    // The crab grid has four choices; the bridge combination number covers all sixteen of them.
    let c = |i: u32| (bits % 16) >> i & 1 == 1;
    let lamp = |i: usize| bits as usize % 3 > i;
    json!({
        "drive.bridge.kind": drive,
        "drive.crab.kind": crab,
        "limits.bridge.fwd.end_fast": b(0), "limits.bridge.fwd.end_stop": b(1), "limits.bridge.fwd.anti_collision": b(2),
        "limits.bridge.bwd.end_fast": b(3), "limits.bridge.bwd.end_stop": b(4), "limits.bridge.bwd.anti_collision": b(5),
        "limits.crab.lft.end_fast": c(0), "limits.crab.lft.end_stop": c(1),
        "limits.crab.rgt.end_fast": c(2), "limits.crab.rgt.end_stop": c(3),
        "motor.temp_sensor": if bits.count_ones().is_multiple_of(2) { "ptc" } else { "thermal_contact" },
        "status.lamp.bridge": lamp(0), "status.lamp.crab": lamp(1), "status.lamp.hoist": lamp(2),
        "status.lamp.flasher": bits.is_multiple_of(5),
    })
}

fn sweep(drive: &str, combinations: Range<u32>) {
    let mut bad: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for bits in combinations {
        for line in problems(combo(drive, bits)) {
            bad.entry(line).or_default().push(bits);
        }
    }
    let report: Vec<String> = bad
        .iter()
        .map(|(l, b)| format!("{l}  [{} combinations, first {}]", b.len(), b[0]))
        .collect();
    assert!(report.is_empty(), "{drive}:\n{}", report.join("\n"));
}

#[test]
fn every_cut_off_combination_with_a_one_speed_bridge_is_clean_first_half() {
    sweep("1speed", 0..32);
}

#[test]
fn every_cut_off_combination_with_a_one_speed_bridge_is_clean_second_half() {
    sweep("1speed", 32..64);
}

#[test]
fn every_cut_off_combination_with_a_two_speed_bridge_is_clean_first_half() {
    sweep("2speed", 0..32);
}

#[test]
fn every_cut_off_combination_with_a_two_speed_bridge_is_clean_second_half() {
    sweep("2speed", 32..64);
}

#[test]
fn every_cut_off_combination_with_a_frequency_drive_bridge_is_clean_first_half() {
    sweep("vfd", 0..32);
}

#[test]
fn every_cut_off_combination_with_a_frequency_drive_bridge_is_clean_second_half() {
    sweep("vfd", 32..64);
}

/// Prints the problems of one combination (`SHOW='{"drive.bridge.kind":"1speed"}' cargo test ... show`).
#[test]
fn show() {
    let values = if let Ok(c) = std::env::var("COMBO") {
        let (drive, bits) = c.split_once(':').unwrap();
        combo(drive, bits.parse().unwrap())
    } else if let Ok(text) = std::env::var("SHOW") {
        serde_json::from_str(&text).unwrap()
    } else {
        return;
    };
    eprintln!("{values}");
    for l in problems(values) {
        println!("{l}");
    }
}
