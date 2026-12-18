//! The outlets (external devices on a cable reel) of the real crane kit: every kind, protection
//! choice, feed, hoist unit and panel, one to four devices, through the whole generator.

use std::path::{Path, PathBuf};

use novo_examples::crane_profile::run::{KitFiles, RunProject, run};
use serde_json::{Value, json};

fn kit_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data")
}

fn read(p: PathBuf) -> String {
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn generate(answers: Value) -> Result<RunProject, String> {
    let d = kit_dir();
    let mut files: Vec<PathBuf> = std::fs::read_dir(d.join("modules"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".module-set.toml"))
        .collect();
    files.sort();
    let texts: Vec<String> = files.into_iter().map(read).collect();
    let profile = read(d.join("standards/neutral-crane-basic.standard.toml"));
    let rules = read(d.join("rules/crane-drive.rules.toml"));
    let map = read(d.join("symbols/crane-basic.symbols.toml"));
    let kit = KitFiles {
        module_sets: texts.iter().map(String::as_str).collect(),
        profile: &profile,
        rules: &rules,
        symbol_map: &map,
    };
    let lib = novo_symbols::Library::builtin().unwrap();
    let mut out = run(&kit, &lib, &answers).map_err(|e| e.to_string())?;
    Ok(out.projects.remove(0))
}

fn answers(rows: Vec<Value>) -> Value {
    let mut values = serde_json::Map::new();
    values.insert("ext.count".into(), json!(rows.len()));
    for (i, row) in rows.iter().enumerate() {
        for (col, v) in row.as_object().unwrap() {
            values.insert(format!("ext.{}.{col}", i + 1), v.clone());
        }
    }
    let motors = json!({
        "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0 },
        "crab": { "current_fast_a": 6.0, "current_slow_a": 2.0 },
        "hoist": { "current_fast_a": 20.0, "current_slow_a": 6.0 }
    });
    json!({ "name": "Outlets", "values": values, "cranes": [{ "motors": motors }] })
}

fn row(kind: &str, kw: Value, feed: &str, unit: i64, panel: &str, rcd: &str) -> Value {
    json!({ "kind": kind, "power_kw": kw, "feed": feed, "unit": unit, "panel": panel, "rcd": rcd })
}

fn decision<'a>(p: &'a RunProject, motion: &str) -> &'a novo_drive::sizing::drive_design::Decision {
    &p.project
        .decisions
        .iter()
        .find(|d| d.motion == motion)
        .unwrap_or_else(|| panic!("no decision {motion}"))
        .decision
}

#[test]
fn each_kind_is_sized_in_the_design() {
    let p = generate(answers(vec![
        row("16a", json!(3.0), "before_main", 1, "crane", "auto"),
        row("32a", json!(7.5), "after_main", 1, "crane", "auto"),
        row("230v", json!(2.0), "before_main", 1, "crab", "auto"),
    ]))
    .unwrap();
    let n = |m: &str, k: &str| decision(&p, m).get(k).unwrap().number.unwrap();
    assert_eq!(n("ext1", "breaker"), 10.0);
    assert_eq!(n("ext2", "breaker"), 20.0);
    assert_eq!(n("ext2", "cabinet_breaker"), 25.0);
    assert_eq!(n("ext3", "transformer_va"), 4000.0);
    assert!(p.report.contains("ext2"), "{}", p.report);
}

#[test]
fn a_load_above_the_socket_is_a_problem_line() {
    let p = generate(answers(vec![row(
        "32a",
        json!(15.0),
        "before_main",
        1,
        "crane",
        "auto",
    )]))
    .unwrap();
    assert!(
        p.project
            .problems
            .iter()
            .any(|t| t.contains("external device 1") && t.contains("socket_overload")),
        "{:?}",
        p.project.problems
    );
}

#[test]
fn every_option_of_one_to_four_devices_generates_and_draws() {
    let mut runs = 0;
    for kind in ["16a", "32a", "230v"] {
        for rcd in ["auto", "none", "30ma"] {
            for (feed, unit, panel) in [
                ("before_main", 1, "crane"),
                ("after_main", 1, "crane"),
                ("before_main", 1, "crab"),
                ("after_main", 1, "crab"),
            ] {
                for count in 1..=4 {
                    let rows = (0..count)
                        .map(|i| row(kind, json!(1.5 + i as f64), feed, unit, panel, rcd))
                        .collect();
                    let p = generate(answers(rows))
                        .unwrap_or_else(|e| panic!("{kind} {rcd} {feed} {panel} x{count}: {e}"));
                    assert!(
                        p.undrawn.is_empty(),
                        "{kind} {rcd} {feed} {panel} x{count}: {:?}",
                        p.undrawn
                    );
                    assert_eq!(
                        p.project
                            .decisions
                            .iter()
                            .filter(|d| d.motion.starts_with("ext"))
                            .count(),
                        count
                    );
                    runs += 1;
                }
            }
        }
    }
    assert_eq!(runs, 144);
}

fn with(extra: &[(&str, Value)]) -> Value {
    let mut a = answers(Vec::new());
    for (k, v) in extra {
        a["values"][*k] = v.clone();
    }
    a
}

fn open_ends(p: &RunProject) -> Vec<&String> {
    p.project
        .problems
        .iter()
        .filter(|t| t.contains("no partner") || t.contains("one page"))
        .collect()
}

#[test]
fn selector_relay_sheet_for_every_way_to_select_a_hoist_unit() {
    let setups: [(&str, Vec<(&str, Value)>); 6] = [
        (
            "pendant with selector",
            vec![
                ("controller.kind", json!("pendant")),
                ("pendant.selector", json!(true)),
            ],
        ),
        (
            "pendant without selector",
            vec![
                ("controller.kind", json!("pendant")),
                ("pendant.selector", json!(false)),
            ],
        ),
        (
            "radio 6x2",
            vec![
                ("controller.kind", json!("radio")),
                ("radio.profile", json!("radio_6x2")),
            ],
        ),
        (
            "radio 10",
            vec![
                ("controller.kind", json!("radio")),
                ("radio.profile", json!("radio_10")),
            ],
        ),
        (
            "radio multi hoist",
            vec![
                ("controller.kind", json!("radio")),
                ("radio.profile", json!("radio_multi_hoist")),
            ],
        ),
        (
            "radio 4x1",
            vec![
                ("controller.kind", json!("radio")),
                ("radio.profile", json!("radio_4x1")),
            ],
        ),
    ];
    for pairing in ["selectable", "together"] {
        for (name, extra) in &setups {
            let mut v = vec![("hoist_units", json!(2)), ("hoist.pairing", json!(pairing))];
            v.extend(extra.iter().cloned());
            let label = format!("{pairing} / {name}");
            let p = generate(with(&v)).unwrap_or_else(|e| panic!("{label}: {e}"));
            assert!(p.undrawn.is_empty(), "{label}: {:?}", p.undrawn);
            assert!(open_ends(&p).is_empty(), "{label}: {:?}", open_ends(&p));
            let relay = p
                .project
                .pages
                .iter()
                .any(|g| g.title.to_lowercase() == "hoist selection");
            assert_eq!(relay, pairing == "selectable", "{label}");
        }
    }
}

const ADDITIONS: [&str; 9] = [
    "addon.end_limits",
    "addon.anticollision",
    "addon.photocells",
    "addon.lamps",
    "addon.radio",
    "addon.cable_reel",
    "addon.estop_adapt",
    "addon.load_display",
    "addon.plc",
];

#[test]
fn every_subset_of_the_additions_draws_without_open_ends() {
    for mask in 1u32..(1 << ADDITIONS.len()) {
        let mut v = vec![("crane.kind", json!("addon"))];
        for (i, k) in ADDITIONS.iter().enumerate() {
            v.push((*k, json!(mask & (1 << i) != 0)));
        }
        let p = generate(with(&v)).unwrap_or_else(|e| panic!("mask {mask:#b}: {e}"));
        assert!(p.undrawn.is_empty(), "mask {mask:#b}: {:?}", p.undrawn);
        assert!(
            open_ends(&p).is_empty(),
            "mask {mask:#b}: {:?}",
            open_ends(&p)
        );
        assert!(
            p.project
                .decisions
                .iter()
                .all(|d| !d.motion.starts_with("bridge")),
            "an addition must not design a drive"
        );
    }
}

#[test]
fn choosing_no_addition_is_reported() {
    let p = generate(with(&[("crane.kind", json!("addon"))])).unwrap();
    assert!(
        p.project
            .problems
            .iter()
            .any(|t| t.contains("no addition chosen")),
        "{:?}",
        p.project.problems
    );
}
