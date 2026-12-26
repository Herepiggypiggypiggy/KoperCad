//! Runs the core-template reference cases against the builder.
//!
//! Opt-in: set `CRANE_TEMPLATES_DIR` to the folder that holds `core/` and `options/`. The test is
//! skipped when the variable is unset, so no template file is embedded in the crate.

use super::assemble::{Answers, CraneAnswers, generate};
use super::condition::{Context, Val};
use super::emit::{EmitInfo, SymbolMap, emit};
use super::module_set::ModuleSet;
use super::profile::StandardProfile;
use super::run::{KitFiles, run};
use novo_drive::sizing::drive_design::{Catalogue, MotorData, Rotor, RuleSet};
use std::collections::BTreeMap;
use std::path::Path;

const PROFILE: &str = include_str!("data/neutral-crane-basic.standard.toml");

/// The profile of the cases: the embedded one, or the file named by `CRANE_PROFILE_FILE`.
fn profile_text() -> String {
    std::env::var("CRANE_PROFILE_FILE")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| PROFILE.to_owned())
}

fn read_all(dir: &Path) -> Vec<String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    files
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with(".module-set.toml"))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect()
}

fn val(v: &toml::Value) -> Val {
    match v {
        toml::Value::Boolean(b) => Val::Bool(*b),
        toml::Value::Integer(i) => Val::Int(*i),
        other => Val::Text(other.as_str().unwrap_or_default().to_owned()),
    }
}

fn counts(t: Option<&toml::Value>) -> BTreeMap<String, i64> {
    t.and_then(|v| v.as_table())
        .map(|t| {
            t.iter()
                .map(|(k, v)| (k.clone(), v.as_integer().unwrap_or(-1)))
                .collect()
        })
        .unwrap_or_default()
}

/// Symbols and terminals that would be drawn over the title block (the bottom right corner).
fn in_title_block(drawing: &str) -> Vec<String> {
    let t: toml::Table = drawing.parse().expect("drawing");
    let at = |e: &toml::Value, i: usize| e.get("at").and_then(|a| a.get(i)?.as_float());
    t.get("element")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| e.get("kind").and_then(toml::Value::as_str) != Some("text"))
        .filter(|e| at(e, 0).is_some_and(|x| x >= 268.0) && at(e, 1).is_some_and(|y| y >= 236.0))
        .map(|e| format!("page {} {:?}", e["page"], e.get("id")))
        .collect()
}

#[test]
fn core_cases_match_the_reference_counts() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    // The cases count the core pages only: the optional modules are not loaded, only the shared
    // parameters and part slots of the common options file.
    let mut texts = read_all(&dir.join("core"));
    texts.extend(std::fs::read_to_string(
        dir.join("options/options-common.module-set.toml"),
    ));
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).expect("core files parse");
    let profile = StandardProfile::parse(&profile_text()).unwrap();
    let cases: toml::Table = std::fs::read_to_string(dir.join("core/cases/core-cases.toml"))
        .expect("cases file")
        .parse()
        .unwrap();
    let mut failures = Vec::new();
    for case in cases["case"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let ctx: Context = case["input"]
            .as_table()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), val(v)))
            .collect();
        let motor = MotorData {
            current_fast_a: 12.0,
            current_slow_a: Some(4.0),
            rotor: Rotor::Conical,
        };
        let answers = Answers {
            values: Context::new(),
            first_crane: 0,
            cranes: vec![CraneAnswers {
                values: ctx,
                motors: ["bridge", "crab", "hoist"]
                    .iter()
                    .map(|m| ((*m).to_owned(), motor))
                    .collect(),
            }],
        };
        let rules = RuleSet::default();
        let cat = Catalogue::from_ladders(&rules);
        let project = match generate(&set, &profile, &rules, &cat, &answers) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{id}: {e}"));
                continue;
            }
        };
        let pages = project.pages.clone();
        let exp = &case["expect"];
        if let Some(n) = exp.get("pages").and_then(|v| v.as_integer())
            && pages.len() as i64 != n
        {
            failures.push(format!("{id}: pages {} != {n}", pages.len()));
        }
        let mut page_ids: BTreeMap<String, i64> = BTreeMap::new();
        let mut terms: BTreeMap<String, i64> = BTreeMap::new();
        let mut cables: BTreeMap<String, i64> = BTreeMap::new();
        let mut devs: BTreeMap<String, i64> = BTreeMap::new();
        for p in &pages {
            *page_ids.entry(p.template.clone()).or_default() += 1;
            for d in &p.devices {
                *devs
                    .entry(format!("{}.{}.{}", p.module, p.template, d.id))
                    .or_default() += 1;
            }
        }
        for t in &project.terminals {
            *terms.entry(t.strip.clone()).or_default() += 1;
        }
        for c in &project.cables {
            *cables.entry(c.class.clone()).or_default() += 1;
        }
        let hoist_designed = project.decisions.iter().any(|d| d.motion == "hoist");
        let own = case["input"]
            .get("drive.hoist.kind")
            .and_then(|v| v.as_str())
            == Some("feed_only");
        if hoist_designed == own {
            failures.push(format!(
                "{id}: hoist design present {hoist_designed}, own controller {own}"
            ));
        }
        for (kind, want, have) in [
            ("page_ids", counts(exp.get("page_ids")), &page_ids),
            ("terminals", counts(exp.get("terminals")), &terms),
            ("cables", counts(exp.get("cables")), &cables),
            ("devices", counts(exp.get("devices")), &devs),
        ] {
            for (k, n) in want {
                let got = have.get(&k).copied().unwrap_or(0);
                if got != n {
                    failures.push(format!("{id}: {kind} {k}: {got} != {n}"));
                }
            }
        }
        if let Some(a) = exp.get("absent_pages").and_then(|v| v.as_array()) {
            for k in a.iter().filter_map(|v| v.as_str()) {
                if page_ids.contains_key(k) {
                    failures.push(format!("{id}: page {k} should be absent"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn core_and_option_files_load_together() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    texts.extend(read_all(&dir.join("options")));
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).expect("all files parse");
    let profile = StandardProfile::parse(&profile_text()).unwrap();
    let mut problems = set.check_references();
    problems.extend(set.check_against_profile(&profile));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The default crane drawn through the kit's symbol map must parse as a spec.
#[test]
fn the_default_crane_is_emitted_as_a_spec_that_parses() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let Ok(map_text) = std::env::var("CRANE_SYMBOL_MAP").map(std::fs::read_to_string) else {
        return;
    };
    let mut map = SymbolMap::parse(&map_text.expect("symbol map file")).unwrap();
    let lib = novo_symbols::Library::builtin().unwrap();
    assert_eq!(map.check_library(&lib), Vec::<String>::new());
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    // The default crane is what the wizard makes: every module loaded, the defaults answer.
    texts.extend(read_all(&dir.join("options")));
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).unwrap();
    let profile = StandardProfile::parse(&profile_text()).unwrap();
    let rules = RuleSet::default();
    let motor = MotorData {
        current_fast_a: 12.0,
        current_slow_a: Some(4.0),
        rotor: Rotor::Conical,
    };
    let answers = Answers {
        values: Context::new(),
        first_crane: 0,
        cranes: vec![CraneAnswers {
            values: Context::new(),
            motors: ["bridge", "crab", "hoist"]
                .iter()
                .map(|m| ((*m).to_owned(), motor))
                .collect(),
        }],
    };
    let project = generate(
        &set,
        &profile,
        &rules,
        &Catalogue::from_ladders(&rules),
        &answers,
    )
    .unwrap();
    let info = EmitInfo {
        id: "default-crane".into(),
        name: "Default crane (generated)".into(),
        description: "A bridge crane with one hoist, every motion two-speed, generated from the default answers of the crane generator through the neutral standard profile. Illustration only: sizes are planning values and every article is a generic planning article, not a verified design.".into(),
        plant: "=CRN".into(),
        cabinet: "+A1".into(),
        supply_v: 400.0,
 properties: Default::default(),
    };
    let e = emit(&project, &profile, &map, &info);
    eprintln!("unmapped: {:?}", e.unmapped);
    eprintln!("skipped wires: {}", e.skipped_wires.len());
    eprintln!("bad pins: {:?}", e.bad_pins);
    assert!(e.skipped_wires.is_empty(), "{:?}", e.skipped_wires);
    assert!(e.bad_pins.is_empty(), "{:?}", e.bad_pins);
    for w in e.skipped_wires.iter().take(15) {
        eprintln!("  {w}");
    }
    let t = e.texts.unwrap();
    assert_eq!(in_title_block(&t.drawing), Vec::<String>::new());
    // A control sheet reads from the supply down: every coil below the contacts that switch it.
    let drawn: toml::Table = t.drawing.parse().unwrap();
    let rows = |part: &str, page: &str| -> Vec<f64> {
        drawn["element"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|el| el.get("page").and_then(toml::Value::as_str) == Some(page))
            .filter(|el| {
                let symbol = el.get("symbol").and_then(toml::Value::as_str);
                symbol.is_some_and(|s| s.contains(part))
            })
            .filter_map(|el| el["at"][1].as_float())
            .collect()
    };
    let hoist_control = drawn["element"]
        .as_array()
        .unwrap()
        .iter()
        .find(|el| {
            let text = el.get("text").and_then(toml::Value::as_str);
            text.is_some_and(|t| t.starts_with("Up needs the temperature relay"))
        })
        .and_then(|el| el.get("page")?.as_str())
        .expect("the hoist control sheet");
    let coils = rows("/coils/", hoist_control);
    let contacts = rows("/contacts/", hoist_control);
    let lowest_contact = contacts.iter().copied().fold(0.0_f64, f64::max);
    assert!(!coils.is_empty() && !contacts.is_empty());
    assert!(coils.iter().all(|y| *y > lowest_contact));
    if let Ok(out) = std::env::var("CRANE_EMIT_DIR") {
        let out = Path::new(&out);
        std::fs::create_dir_all(out).unwrap();
        for (n, s) in [
            ("example.toml", &t.example),
            ("devices.toml", &t.devices),
            ("drawing.toml", &t.drawing),
            ("wiring.toml", &t.wiring),
            ("cabinet.toml", &t.cabinet),
        ] {
            std::fs::write(out.join(n), s).unwrap();
        }
    }
    let spec = t.parse().unwrap_or_else(|e| panic!("{e}"));
    let problems = crate::spec_validate::validate(&spec);
    for p in problems.iter().take(30) {
        eprintln!("problem: {} {}", p.file, p.message);
    }
    eprintln!("{} problems", problems.len());
    assert!(problems.is_empty());
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    if let Err(e) = crate::build::build_spec(&mut doc, &spec) {
        panic!("build: {e:?}");
    }
    let p = doc.project();
    let with = |key: &str| p.texts().filter(|t| t.properties.contains_key(key)).count();
    let pages = spec.example.pages.len();
    // The height index and column titles are kept on each page, not drawn on it.
    let on_page = |key: &str| p.pages().filter(|g| g.properties.contains_key(key)).count();
    assert_eq!(on_page("crane.guides"), pages);
    assert_eq!(on_page("crane.column_titles"), pages);
    assert_eq!(with("crane.guide"), 0);
    assert!(with("crane.explanation") > 0);
    // The open points page is there exactly when the generator has something to say.
    let has_open_points = p
        .pages()
        .any(|g| g.title == "Open points" && g.name == "OP");
    assert_eq!(has_open_points, !project.problems.is_empty());
    assert!(
        p.pages()
            .any(|g| matches!(g.kind, novo_core::PageKind::Generated { .. }))
    );
}

/// Every core case drawn through the symbol map builds as a document.
#[test]
fn every_core_case_emits_a_spec_that_builds() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let Ok(map_text) = std::env::var("CRANE_SYMBOL_MAP").map(std::fs::read_to_string) else {
        return;
    };
    let mut map = SymbolMap::parse(&map_text.expect("symbol map file")).unwrap();
    let lib = novo_symbols::Library::builtin().unwrap();
    assert_eq!(map.check_library(&lib), Vec::<String>::new());
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    for f in ["options-common", "controller-pendant", "controller-radio"] {
        texts.extend(std::fs::read_to_string(
            dir.join(format!("options/{f}.module-set.toml")),
        ));
    }
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).unwrap();
    let profile = StandardProfile::parse(&profile_text()).unwrap();
    let cases: toml::Table = std::fs::read_to_string(dir.join("core/cases/core-cases.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let rules = RuleSet::default();
    let motor = MotorData {
        current_fast_a: 12.0,
        current_slow_a: Some(4.0),
        rotor: Rotor::Conical,
    };
    let mut failures = Vec::new();
    for (case, kind) in cases["case"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| [(c, "pendant"), (c, "radio")])
    {
        let id = &format!("{}-{kind}", case["id"].as_str().unwrap());
        let mut ctx: Context = case["input"]
            .as_table()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), val(v)))
            .collect();
        // A controller module is in the set: the emergency-stop points pair only then.
        ctx.entry("controller.kind".to_owned())
            .or_insert_with(|| Val::Text(kind.into()));
        let answers = Answers {
            values: Context::new(),
            first_crane: 0,
            cranes: vec![CraneAnswers {
                values: ctx,
                motors: ["bridge", "crab", "hoist"]
                    .iter()
                    .map(|m| ((*m).to_owned(), motor))
                    .collect(),
            }],
        };
        let project = match generate(
            &set,
            &profile,
            &rules,
            &Catalogue::from_ladders(&rules),
            &answers,
        ) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{id}: generate: {e}"));
                continue;
            }
        };
        let info = EmitInfo {
            id: id.to_lowercase(),
            name: format!("Core case {id}"),
            description: "Synthetic".into(),
            plant: "=CRN".into(),
            cabinet: "+A1".into(),
            supply_v: 400.0,
            properties: Default::default(),
        };
        let e = emit(&project, &profile, &map, &info);
        eprintln!(
            "{id}: skipped wires {}, unmapped pins {}",
            e.skipped_wires.len(),
            e.bad_pins.len()
        );
        eprintln!("  bad pins: {:?}", e.bad_pins);
        for w in e.skipped_wires.iter().take(40) {
            eprintln!("  skipped: {w}");
        }
        if !e.unmapped.is_empty() {
            failures.push(format!(
                "{id}: symbol kinds without a map entry: {:?}",
                e.unmapped
            ));
        }
        let texts = e.texts.expect("texts");
        for over in in_title_block(&texts.drawing) {
            failures.push(format!("{id}: over the title block: {over}"));
        }
        if let Ok(out) = std::env::var("CRANE_CASES_DIR") {
            let out = Path::new(&out).join(id.to_lowercase());
            std::fs::create_dir_all(&out).unwrap();
            for (n, s) in [
                ("example.toml", &texts.example),
                ("devices.toml", &texts.devices),
                ("drawing.toml", &texts.drawing),
                ("wiring.toml", &texts.wiring),
                ("cabinet.toml", &texts.cabinet),
            ] {
                std::fs::write(out.join(n), s).unwrap();
            }
        }
        let spec = match texts.parse() {
            Ok(s) => s,
            Err(err) => {
                failures.push(format!("{id}: parse: {err}"));
                continue;
            }
        };
        let problems = crate::spec_validate::validate(&spec);
        if !problems.is_empty() {
            failures.push(format!(
                "{id}: {} problems, first: {}",
                problems.len(),
                problems[0]
            ));
            continue;
        }
        let built = std::panic::catch_unwind(|| {
            let mut doc = novo_core::Document::new(novo_core::Project::new(""));
            crate::build::build_spec(&mut doc, &spec).map(|_| ())
        });
        match built {
            Ok(Ok(())) => {}
            Ok(Err(err)) => failures.push(format!("{id}: build: {err:?}")),
            Err(_) => failures.push(format!("{id}: build panicked")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Two cranes (a tandem) through the run entry point, in both project layouts, with the core
/// templates and the common options: every project validates and builds.
#[test]
fn a_tandem_runs_in_both_layouts() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let Ok(map_text) = std::env::var("CRANE_SYMBOL_MAP").map(std::fs::read_to_string) else {
        return;
    };
    let map_text = map_text.expect("symbol map file");
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    texts.extend(std::fs::read_to_string(
        dir.join("options/options-common.module-set.toml"),
    ));
    let rules = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../novo-drive/tests/data/crane-drive.rules.toml"),
    )
    .unwrap();
    let profile = profile_text();
    let kit = KitFiles {
        module_sets: texts.iter().map(String::as_str).collect(),
        profile: &profile,
        rules: &rules,
        symbol_map: &map_text,
        parts: vec![],
    };
    let lib = novo_symbols::Library::builtin().unwrap();
    let motors = serde_json::json!({
        "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0 },
        "crab": { "current_fast_a": 6.0, "current_slow_a": 2.0 },
        "hoist": { "current_fast_a": 20.0, "current_slow_a": 6.0 }
    });
    let crane = serde_json::json!({ "values": { "tandem.active": true }, "motors": motors });
    for (layout, count) in [("one_project", 1), ("per_crane", 2)] {
        let a = serde_json::json!({ "layout": layout, "name": "Tandem", "cranes": [crane, crane] });
        let out = run(&kit, &lib, &a).unwrap_or_else(|e| panic!("{layout}: {e}"));
        assert_eq!(out.projects.len(), count, "{layout}");
        for p in &out.projects {
            let spec = p
                .texts
                .parse()
                .unwrap_or_else(|e| panic!("{layout} {}: {e}", p.id));
            let problems = crate::spec_validate::validate(&spec);
            assert!(problems.is_empty(), "{layout} {}: {}", p.id, problems[0]);
            let mut doc = novo_core::Document::new(novo_core::Project::new(""));
            crate::build::build_spec(&mut doc, &spec)
                .unwrap_or_else(|e| panic!("{layout} {}: {e:?}", p.id));
            assert!(!p.report.is_empty());
            assert!(p.undrawn.is_empty(), "{layout} {}: {:?}", p.id, p.undrawn);
            eprintln!("{layout} {}: {} pages", p.id, p.project.pages.len());
        }
    }
}

/// Option scenarios the core cases do not switch on: each builds as a document.
/// Opt-in like the core cases: it runs when the templates folder and symbol map are given.
#[test]
fn option_scenarios_emit_a_spec_that_builds() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let Ok(map_text) = std::env::var("CRANE_SYMBOL_MAP").map(std::fs::read_to_string) else {
        return;
    };
    let map = SymbolMap::parse(&map_text.expect("symbol map file")).unwrap();
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    texts.extend(read_all(&dir.join("options")));
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).unwrap();
    let profile = StandardProfile::parse(&profile_text()).unwrap();
    let rules = RuleSet::default();
    let motor = MotorData {
        current_fast_a: 12.0,
        current_slow_a: Some(4.0),
        rotor: Rotor::Conical,
    };
    let scenarios: [(&str, Vec<(&str, Val)>); 9] = [
        (
            "floodlight",
            vec![("lighting.kind", Val::Text("floodlight_400".into()))],
        ),
        (
            "group230",
            vec![
                ("lighting.kind", Val::Text("group_230".into())),
                ("lighting.groups", Val::Int(2)),
            ],
        ),
        (
            "tandem-relay",
            vec![
                ("stages.any", Val::Bool(true)),
                ("tandem.active", Val::Bool(true)),
                ("plc.sensors", Val::Bool(false)),
                ("crane.kind", Val::Text("tandem".into())),
                ("tandem.technique", Val::Text("relay_interface".into())),
                (
                    "tandem.project_split",
                    Val::Text("both_cranes_one_project".into()),
                ),
                ("tandem.crab_interface", Val::Bool(true)),
            ],
        ),
        (
            "sensors-plc",
            vec![
                ("stages.any", Val::Bool(true)),
                ("plc.sensors", Val::Bool(true)),
                ("plc.bypass_travel", Val::Bool(true)),
            ],
        ),
        (
            "safety-plc",
            vec![
                ("crane.kind", Val::Text("safety_plc".into())),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(true)),
                ("safety.feedback_overload", Val::Bool(true)),
            ],
        ),
        // Core cases C13 and C25 with the option sets their partner points live on.
        (
            "c13-tandem-sensors",
            vec![
                ("stages.any", Val::Bool(true)),
                ("tandem.active", Val::Bool(true)),
                ("crane.kind", Val::Text("tandem".into())),
                ("tandem.technique", Val::Text("relay_interface".into())),
                (
                    "tandem.project_split",
                    Val::Text("both_cranes_one_project".into()),
                ),
                ("tandem.crab_interface", Val::Bool(true)),
                ("plc.sensors", Val::Bool(true)),
                ("plc.bypass_travel", Val::Bool(true)),
            ],
        ),
        (
            "c25-safety",
            vec![
                ("crane.kind", Val::Text("safety_plc".into())),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(true)),
                ("safety.feedback_overload", Val::Bool(true)),
            ],
        ),
        (
            "safety-plc-feedback-off",
            vec![
                ("crane.kind", Val::Text("safety_plc".into())),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(false)),
                ("safety.feedback_overload", Val::Bool(false)),
            ],
        ),
        (
            "c25-safety-feedback-off",
            vec![
                ("crane.kind", Val::Text("safety_plc".into())),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(false)),
                ("safety.feedback_overload", Val::Bool(false)),
            ],
        ),
    ];
    let core_cases: toml::Table = std::fs::read_to_string(dir.join("core/cases/core-cases.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let mut failures = Vec::new();
    for (id, extra) in scenarios {
        let mut ctx: Context = Context::new();
        // A scenario named after a core case starts from that case's answers.
        let base = id.split('-').next().unwrap_or("").to_uppercase();
        if let Some(case) = core_cases["case"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"].as_str() == Some(base.as_str()))
        {
            for (k, v) in case["input"].as_table().unwrap() {
                ctx.insert(k.clone(), val(v));
            }
        }
        ctx.insert("controller.kind".into(), Val::Text("pendant".into()));
        for (k, v) in extra {
            ctx.insert(k.to_owned(), v);
        }
        let answers = Answers {
            values: Context::new(),
            first_crane: 0,
            cranes: vec![CraneAnswers {
                values: ctx,
                motors: ["bridge", "crab", "hoist"]
                    .iter()
                    .map(|m| ((*m).to_owned(), motor))
                    .collect(),
            }],
        };
        let project = match generate(
            &set,
            &profile,
            &rules,
            &Catalogue::from_ladders(&rules),
            &answers,
        ) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{id}: generate: {e}"));
                continue;
            }
        };
        let info = EmitInfo {
            id: id.into(),
            name: id.into(),
            description: "Synthetic".into(),
            plant: "=CRN".into(),
            cabinet: "+A1".into(),
            supply_v: 400.0,
            properties: Default::default(),
        };
        let e = emit(&project, &profile, &map, &info);
        for w in e.skipped_wires.iter().take(5) {
            failures.push(format!("{id}: skipped wire {w}"));
        }
        let texts = e.texts.expect("texts");
        for over in in_title_block(&texts.drawing) {
            failures.push(format!("{id}: over the title block: {over}"));
        }
        if let Ok(out) = std::env::var("CRANE_CASES_DIR") {
            let out = Path::new(&out).join(id);
            std::fs::create_dir_all(&out).unwrap();
            std::fs::write(out.join("drawing.toml"), &texts.drawing).unwrap();
        }
        let spec = match texts.parse() {
            Ok(s) => s,
            Err(err) => {
                failures.push(format!("{id}: parse: {err}"));
                continue;
            }
        };
        let built = std::panic::catch_unwind(|| {
            let mut doc = novo_core::Document::new(novo_core::Project::new(""));
            crate::build::build_spec(&mut doc, &spec).map(|_| ())
        });
        match built {
            Ok(Ok(())) => {}
            Ok(Err(err)) => failures.push(format!("{id}: build: {err:?}")),
            Err(_) => failures.push(format!("{id}: build panicked")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The wizard's route: default answers through `run()` with every core and option module loaded,
/// so the documentation pages (cabinet layout, installation overview) are on.
#[test]
fn default_answers_run_with_every_module_loaded() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let Ok(map_text) = std::env::var("CRANE_SYMBOL_MAP").map(std::fs::read_to_string) else {
        return;
    };
    let map_text = map_text.expect("symbol map file");
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    texts.extend(read_all(&dir.join("options")));
    let rules = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../novo-drive/tests/data/crane-drive.rules.toml"),
    )
    .unwrap();
    let profile = profile_text();
    let kit = KitFiles {
        module_sets: texts.iter().map(String::as_str).collect(),
        profile: &profile,
        rules: &rules,
        symbol_map: &map_text,
        parts: vec![],
    };
    let lib = novo_symbols::Library::builtin().unwrap();
    let motors = serde_json::json!({
        "bridge": { "current_fast_a": 12.0, "current_slow_a": 4.0 },
        "crab": { "current_fast_a": 6.0, "current_slow_a": 2.0 },
        "hoist": { "current_fast_a": 20.0, "current_slow_a": 6.0 }
    });
    let a = serde_json::json!({ "name": "Default", "cranes": [{ "motors": motors }] });
    let out = run(&kit, &lib, &a).unwrap_or_else(|e| panic!("{e}"));
    let p = &out.projects[0];
    let titles: Vec<String> = p
        .project
        .pages
        .iter()
        .map(|g| g.title.to_lowercase())
        .collect();
    for want in ["cabinet layout", "installation"] {
        assert!(
            titles.iter().any(|t| t.contains(want)),
            "no page about `{want}`: {titles:?}"
        );
    }
    let spec = p.texts.parse().unwrap();
    assert!(crate::spec_validate::validate(&spec).is_empty());
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    crate::build::build_spec(&mut doc, &spec).unwrap();
    assert!(p.undrawn.is_empty(), "{:?}", p.undrawn);
}
