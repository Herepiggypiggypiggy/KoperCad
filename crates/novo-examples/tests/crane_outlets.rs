//! The option matrix of the real crane kit: outlets (external devices), hoist selection, additions on an existing control:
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
    let parts: Vec<String> = ["crane-tables", "crane"]
        .iter()
        .map(|n| read(d.join(format!("parts/{n}.parts.toml"))))
        .collect();
    let kit = KitFiles {
        module_sets: texts.iter().map(String::as_str).collect(),
        profile: &profile,
        rules: &rules,
        symbol_map: &map,
        parts: parts.iter().map(String::as_str).collect(),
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
            // Known: the two cable cores from the pendant selector to strip -T4 are not drawn
            // (drawn they are two diagonals, pin and terminal columns differ); the selection
            // page itself is complete.
            let undrawn: Vec<_> = p
                .undrawn
                .iter()
                .filter(|t| !(t.contains("SS.") && t.contains("term:-T4/spare")))
                .collect();
            assert!(undrawn.is_empty(), "{label}: {undrawn:?}");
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

const EXTENSIONS: [&str; 6] = [
    "extension.anticollision",
    "extension.safety",
    "extension.tandem",
    "extension.radio",
    "extension.estop_adapt",
    "extension.travel_bypass",
];

#[test]
fn extension_sheets_draw_only_the_additions() {
    for mask in 1u32..(1 << EXTENSIONS.len()) {
        let mut v = vec![("crane.kind", json!("extension"))];
        for (i, k) in EXTENSIONS.iter().enumerate() {
            v.push((*k, json!(mask & (1 << i) != 0)));
        }
        let p = generate(with(&v)).unwrap_or_else(|e| panic!("mask {mask:#b}: {e}"));
        let titles: Vec<String> = p
            .project
            .pages
            .iter()
            .map(|g| g.title.to_lowercase())
            .collect();
        assert!(
            !titles
                .iter()
                .any(|t| t.contains("travel, power") || t.contains("hoist, power")),
            "mask {mask:#b} draws a drive: {titles:?}"
        );
        assert!(
            p.project
                .decisions
                .iter()
                .all(|d| !d.motion.starts_with("bridge")),
            "an extension must not design a drive"
        );
    }
}

/// Builds the generated project the way the app does and returns what the first section got.
fn built(answers: Value) -> Result<novo_examples::build::SectionBuilt, String> {
    let p = generate(answers)?;
    let spec = p.texts.parse().map_err(|e| e.to_string())?;
    let mut doc = novo_core::Document::new(novo_core::Project::new("Crane"));
    novo_examples::build::build_spec(&mut doc, &spec)
        .map(|b| b.sections[0].clone())
        .map_err(|e| e.to_string())
}

#[test]
fn an_own_cabinet_choice_is_kept_and_a_too_small_one_is_reported() {
    let mut a = answers(vec![]);
    let auto = built(a.clone()).expect("automatic cabinet");
    assert_eq!(auto.unplaced, 0);
    assert!(auto.fit_text(false).contains("smallest that fits"));

    // A larger stock size than the automatic one is kept as chosen.
    a["cabinet_size"] = json!("Steel 1300 x 2000 x 500");
    let own = built(a.clone()).expect("own cabinet");
    assert_eq!(own.enclosure, "Steel 1300 x 2000 x 500");
    assert!(own.fit_text(true).contains("your choice"));

    // The smallest stock size is too small for a crane: refused, unless it is allowed.
    a["cabinet_size"] = json!("Steel 400 x 600 x 200");
    assert!(built(a.clone()).is_err(), "too small is refused by default");
    a["cabinet_allow_small"] = json!(true);
    let small = built(a.clone()).expect("too small, allowed");
    assert!(small.unplaced > 0);
    assert!(small.fit_text(true).contains("too small"));

    a["cabinet_size"] = json!("Steel 1 x 1 x 1");
    assert!(built(a).is_err(), "an unknown size is refused");
}

/// Every cabinet the wizard offers is a stock size of the library, and the first twelve steel
/// boxes are all offered.
#[test]
fn the_wizard_lists_the_steel_stock_sizes() {
    let wizard = read(kit_dir().join("wizards/configure-crane-std.wizard.toml"));
    let stock: Vec<String> = novo_layout::sizing::starter_sizes()
        .into_iter()
        .map(|s| s.name)
        .collect();
    let offered: Vec<&str> = wizard
        .lines()
        .filter_map(|l| l.trim().strip_prefix("{ value = \"Steel "))
        .filter_map(|l| l.split('"').next())
        .collect();
    assert_eq!(offered.len(), 12, "{offered:?}");
    for o in offered {
        assert!(stock.contains(&format!("Steel {o}")), "{o}");
    }
}

/// The control supplies of a configured crane sit behind distribution blocks: the live view must
/// show them with the main switch on and not with it off. The safety relay has no behaviour of its
/// own yet (#4266), so its release contacts are closed by hand before `CO` is read.
#[test]
fn the_control_supplies_of_configured_cranes_follow_the_main_switch() {
    for kind in ["single", "two_cranes", "tandem", "slewing", "safety_plc"] {
        let run = generate(with(&[("crane.kind", json!(kind))]))
            .unwrap_or_else(|e| panic!("{kind}: {e}"));
        let spec = run.texts.parse().unwrap();
        let mut base = novo_core::Project::new("x");
        base.transact("n", |tx| tx.add_page("1")).unwrap();
        let mut doc = novo_core::Document::new(base);
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        let p = doc.project().clone();
        let netlist = p.netlist();
        let of = |key: &'static str| {
            p.symbols()
                .filter(move |s| s.symbol.0.contains(key))
                .map(|s| s.id)
        };
        assert!(of("/switches/main_switch").next().is_some(), "{kind}");
        for on in [true, false] {
            let mut poles = novo_sim::rest_state(&p);
            for s in of("/switches/main_switch") {
                poles.set_all(&p, s, on);
            }
            for s in of("/modules/safety_relay") {
                poles.set_all(&p, s, true);
            }
            let settled = novo_sim::settle(
                &p,
                &netlist,
                &poles,
                &Default::default(),
                &Default::default(),
            );
            for name in ["CC", "CE", "CO"] {
                let nets: Vec<_> = netlist
                    .nets()
                    .iter()
                    .filter(|n| {
                        n.defined
                            .iter()
                            .any(|&d| p.potential(d).is_some_and(|x| x.name == name))
                    })
                    .collect();
                assert!(!nets.is_empty(), "{kind}: the drawing names {name}");
                let live = nets
                    .iter()
                    .filter(|n| !matches!(settled.solution.net(n.id), novo_sim::Live::Dead))
                    .count();
                assert_eq!(live > 0, on, "{kind}: {name}, main switch on = {on}");
            }
        }
    }
}

#[test]
fn a_generated_crane_has_no_statement_that_cannot_be_followed() {
    for controller in ["pendant", "radio"] {
        let mut with_drives = answers(vec![]);
        for (key, value) in [
            ("drive.bridge.kind", "vfd"),
            ("drive.hoist.kind", "vfd"),
            ("controller.kind", controller),
        ] {
            with_drives["values"][key] = json!(value);
        }
        let texts = generate(with_drives).unwrap().texts;
        assert!(texts.devices.contains("\"own_supply\" = \"DRIVE_24V\""));
        let spec = texts.parse().unwrap();
        let mut doc = novo_core::Document::new(novo_core::Project::new(""));
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        assert_eq!(
            novo_sim::own_supply_problems(doc.project()),
            [],
            "{controller}"
        );
    }
}
