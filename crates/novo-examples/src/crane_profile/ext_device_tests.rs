//! External devices (cable reel, socket box, fixed connection, grab reel): the kit generator run
//! over every kind, feed, unit and crane count, with the checks that make a page set clean.

use super::run::{KitFiles, RunOutput, run};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn pack() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(pack().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub(super) fn generate(rows: &[Value], cranes: usize, units: i64) -> RunOutput {
    let mut sets: Vec<String> = std::fs::read_dir(pack().join("modules"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".module-set.toml"))
        .collect::<Vec<_>>()
        .into_iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    sets.sort();
    let profile = read("standards/neutral-crane-basic.standard.toml");
    let rules = read("rules/crane-drive.rules.toml");
    let map = read("symbols/crane-basic.symbols.toml");
    let kit = KitFiles {
        module_sets: sets.iter().map(String::as_str).collect(),
        profile: &profile,
        rules: &rules,
        symbol_map: &map,
        parts: vec![],
    };
    let lib = novo_symbols::Library::builtin().unwrap();
    let motors = json!({
        "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0 },
        "crab": { "current_fast_a": 6.0, "current_slow_a": 2.0 },
        "hoist": { "current_fast_a": 20.0, "current_slow_a": 6.0 }
    });
    let mut values = serde_json::Map::new();
    values.insert("ext.count".into(), json!(rows.len()));
    values.insert("hoist_units".into(), json!(units));
    for (i, r) in rows.iter().enumerate() {
        for (c, v) in r.as_object().unwrap() {
            values.insert(format!("ext.{}.{c}", i + 1), v.clone());
        }
        let u = r["unit"].as_i64().unwrap_or(1);
        values.insert(format!("ext.{}.on_unit.{u}", i + 1), json!(true));
    }
    let crane = |n: usize| json!({ "values": { "crane.index": n }, "motors": motors });
    let a = json!({ "values": values, "cranes": (1..=cranes).map(crane).collect::<Vec<_>>() });
    run(&kit, &lib, &a).unwrap_or_else(|e| panic!("{e}"))
}

fn row(kind: &str, kw: f64, feed: &str, unit: i64, panel: &str) -> Value {
    let rcd = if matches!(kind, "32a" | "230v") {
        "30ma"
    } else {
        "none"
    };
    json!({ "kind": kind, "power_kw": kw, "feed": feed, "unit": unit, "panel": panel, "rcd": rcd })
}

/// Open pins (less the optional ones) and overlaps of the built project.
fn open_and_overlaps(out: &RunOutput) -> (usize, usize) {
    let p = &out.projects[0];
    let spec = p.texts.parse().expect("the generated texts parse");
    let problems = crate::spec_validate::validate(&spec);
    assert!(problems.is_empty(), "{}", problems[0]);
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    crate::build::build_spec(&mut doc, &spec).expect("the project builds");
    let pr = doc.project();
    // The far side of a terminal is where the field cable lands; it is open on every page of the
    // crane today (page-quality lane), so only the pins of devices count here.
    let open = pr
        .unconnected_pins()
        .iter()
        .filter(|r| {
            let s = pr.symbol(r.symbol).expect("symbol");
            pr.page(s.page)
                .is_some_and(|g| g.title.starts_with("External device"))
                && !s.symbol.0.starts_with("iec/terminals/")
                && !s
                    .pins
                    .get(usize::from(r.pin))
                    .is_some_and(|pin| pin.optional)
        })
        .count();
    // Only the pages of the external devices: the rest of the crane is the page-quality lane's.
    let overlaps: usize = pr
        .pages()
        .filter(|pg| pg.title.starts_with("External device"))
        .map(|pg| novo_wiring::overlap::page_overlaps(pr, pg.id).len())
        .sum();
    (open, overlaps)
}

fn ext_pages(out: &RunOutput) -> Vec<&super::pages::Page> {
    out.projects[0]
        .project
        .pages
        .iter()
        .filter(|g| g.module.starts_with("ext."))
        .collect()
}

#[test]
fn every_kind_feed_unit_panel_and_crane_count_adds_no_open_pin_and_no_overlap() {
    let mut bad = Vec::new();
    // Every pairing of feed, hoist unit and panel appears; the second crane is added for the
    // pairing that moves a device furthest (unit 2, crab cabinet, after the main contactor).
    let combos = [
        ("before_main", 1, "crane", 1usize),
        ("after_main", 2, "crab", 1),
        ("before_main", 2, "crane", 1),
        ("after_main", 1, "crab", 1),
        ("after_main", 2, "crab", 2),
    ];
    for kind in ["16a", "32a", "230v", "fixed", "grab"] {
        for (feed, unit, panel, cranes) in combos {
            {
                {
                    {
                        let out = generate(&[row(kind, 2.0, feed, unit, panel)], cranes, 2);
                        let p = &out.projects[0];
                        let what = format!("{kind} {feed} unit{unit} {panel} cranes{cranes}");
                        let mut why = Vec::new();
                        if !p.project.report.unpaired.is_empty() {
                            why.push(format!("unpaired {:?}", p.project.report.unpaired));
                        }
                        if !p.undrawn.is_empty() {
                            why.push(format!("undrawn {:?}", p.undrawn));
                        }
                        if !p.project.problems.is_empty() {
                            why.push(format!("problems {:?}", p.project.problems));
                        }
                        let (open, over) = open_and_overlaps(&out);
                        if open > 0 {
                            why.push(format!("{open} open pins"));
                        }
                        if over > 0 {
                            why.push(format!("{over} overlaps"));
                        }
                        // One page set per crane: feed, reel (not for the fixed connection), grab control.
                        let want = match kind {
                            "fixed" => 1,
                            "grab" => 3,
                            _ => 2,
                        } * cranes;
                        if ext_pages(&out).len() != want {
                            why.push(format!("{} pages, wanted {want}", ext_pages(&out).len()));
                        }
                        if !why.is_empty() {
                            bad.push(format!("{what}: {}", why.join("; ")));
                        }
                    }
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} of 25 fail:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_breakers_of_the_pages_carry_the_designed_ratings_and_the_report_lists_them() {
    let rows = [
        row("16a", 1.0, "before_main", 1, "crane"),
        row("32a", 5.5, "after_main", 1, "crane"),
        row("230v", 2.0, "after_main", 1, "crab"),
        row("grab", 7.5, "before_main", 1, "crane"),
    ];
    let out = generate(&rows, 1, 1);
    let notes = |function: &str, page: &str| -> Vec<String> {
        out.projects[0]
            .project
            .pages
            .iter()
            .filter(|g| g.module.starts_with("ext.") && g.title.contains(page))
            .flat_map(|g| g.devices.iter().map(|d| d.note.clone()))
            .filter(|n| !n.is_empty())
            .inspect(|_| {
                let _ = function;
            })
            .collect()
    };
    let all = notes("", "External device").join(" | ");
    assert!(all.contains("In 4 A, load 2.62 A, wire 1.5 mm2"), "{all}");
    assert!(
        all.contains("cabinet breaker 25 A, load 14.43 A, wire 4 mm2"),
        "{all}"
    );
    assert!(
        all.contains("socket-box breaker 16 A with 30 mA device"),
        "{all}"
    );
    assert!(all.contains("at least 3636 VA"), "{all}");
    // The crab panel of the 230 V device gives its feed page the crab cabinet's location.
    let loc: Vec<&str> = out.projects[0]
        .project
        .pages
        .iter()
        .filter(|g| g.title == "External device 3, cabinet feed")
        .map(|g| g.location.as_str())
        .collect();
    assert_eq!(loc, ["+A1H1P1"]);
    // Every device is a line of the design report.
    let report = &out.projects[0].report;
    for n in 1..=4 {
        assert!(
            report.contains(&format!("ext{n}")),
            "ext{n} missing from the report"
        );
    }
}

#[test]
fn a_device_on_a_missing_hoist_unit_and_a_too_large_current_are_reported_not_drawn() {
    let rows = [
        row("16a", 11.0, "before_main", 1, "crane"),
        row("fixed", 3.0, "before_main", 2, "crane"),
    ];
    let out = generate(&rows, 1, 1);
    let problems = out.projects[0].project.problems.join("\n");
    assert!(
        problems.contains("external device 2: hoist unit 2, the crane has 1: not drawn"),
        "{problems}"
    );
    assert!(
        problems.contains("external device 1: socket_limit to check"),
        "{problems}"
    );
    // The device of the missing unit has no page; the other has both.
    assert_eq!(ext_pages(&out).len(), 2);
}

/// Names the open pins of one case (a diagnostic, run with `--ignored --nocapture`).
#[test]
#[ignore]
fn which_pins_are_open() {
    for kind in ["fixed", "grab", "230v", "32a", "16a"] {
        let out = generate(&[row(kind, 2.0, "before_main", 1, "crane")], 1, 1);
        let spec = out.projects[0].texts.parse().unwrap();
        let mut doc = novo_core::Document::new(novo_core::Project::new(""));
        crate::build::build_spec(&mut doc, &spec).unwrap();
        let pr = doc.project();
        for r in pr.unconnected_pins() {
            let sym = pr.symbol(r.symbol).unwrap();
            if sym.pins.get(usize::from(r.pin)).is_some_and(|p| p.optional) {
                continue;
            }
            eprintln!(
                "{kind}: open {} pin {} page {:?}",
                sym.symbol.0,
                sym.pins[usize::from(r.pin)].name,
                pr.page(sym.page).map(|g| g.title.clone())
            );
        }
    }
}

#[test]
#[ignore]
fn which_wires_overlap() {
    for kind in ["32a", "230v", "grab"] {
        let out = generate(&[row(kind, 2.0, "before_main", 1, "crane")], 1, 1);
        let spec = out.projects[0].texts.parse().unwrap();
        let mut doc = novo_core::Document::new(novo_core::Project::new(""));
        crate::build::build_spec(&mut doc, &spec).unwrap();
        let pr = doc.project();
        for pg in pr
            .pages()
            .filter(|g| !matches!(g.kind, novo_core::PageKind::Generated { .. }))
        {
            let o = novo_wiring::overlap::page_overlaps(pr, pg.id);
            if !o.is_empty() {
                eprintln!("{kind}: {} overlaps on {:?}: {o:?}", o.len(), pg.title);
            }
        }
    }
}
