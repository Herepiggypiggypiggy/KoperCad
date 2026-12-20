//! The crane checks over every project the crane generator makes from the core cases.
//!
//! Opt-in like the generator's own case tests: set `CRANE_TEMPLATES_DIR` to the folder with `core/` and
//! `options/`. Each case is generated, drawn through the kit's symbol map, built, read by the adapter and
//! run through all groups. Set `CRANE_CHECKS_SUMMARY` to a file to get one line per case.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use novo_checks::crane::adapter::{Extras, from_project_with};
use novo_checks::crane::{CATALOGUE, Settings, run};
use novo_drive::sizing::drive_design::{Catalogue, MotorData, Rotor, RuleSet};
use novo_examples::crane_profile::assemble::{Answers, CraneAnswers, generate};
use novo_examples::crane_profile::condition::{Context, Val};
use novo_examples::crane_profile::emit::{EmitInfo, SymbolMap, emit};
use novo_examples::crane_profile::module_set::ModuleSet;
use novo_examples::crane_profile::profile::StandardProfile;

const PROFILE: &str = include_str!("../src/crane_profile/data/neutral-crane-basic.standard.toml");

fn read_all(dir: &Path) -> Vec<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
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

#[test]
fn every_generated_case_runs_through_all_groups_deterministically() {
    let Ok(dir) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let map_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/symbols/crane-basic.symbols.toml");
    let mut map = SymbolMap::parse(&std::fs::read_to_string(map_path).unwrap()).unwrap();
    let lib = novo_symbols::Library::builtin().unwrap();
    assert_eq!(map.check_library(&lib), Vec::<String>::new());
    let dir = Path::new(&dir);
    let mut texts = read_all(&dir.join("core"));
    // The documentation module is its own scenario: loaded with the others it changes every case.
    let option_texts = read_all(&dir.join("options"));
    let (docs, others): (Vec<&String>, Vec<&String>) = option_texts
        .iter()
        .partition(|t| t.contains("id = \"documentation-reports\""));
    texts.extend(others.into_iter().cloned());
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).unwrap();
    let mut doc_texts = texts.clone();
    doc_texts.extend(docs.into_iter().cloned());
    let doc_refs: Vec<&str> = doc_texts.iter().map(String::as_str).collect();
    let doc_set = ModuleSet::parse_many(&doc_refs).unwrap();
    let profile = StandardProfile::parse(PROFILE).unwrap();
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
    let extras = Extras {
        documentation: Some((true, true)),
        ..Extras::default()
    };
    let mut summary = String::new();
    let mut detail = String::new();
    let mut failures = Vec::new();
    let all: Vec<_> = cases["case"].as_array().unwrap().iter().collect();
    // Option scenarios on the default crane, one per option module input of the option reference cases.
    let t = |v: &str| Val::Text(v.to_owned());
    let scenarios: Vec<(&str, Vec<(&str, Val)>)> = vec![
        (
            "OPT-floodlight",
            vec![
                ("lighting.kind", t("floodlight_400")),
                ("lighting.power_kw", Val::Int(2)),
            ],
        ),
        (
            "OPT-group230",
            vec![
                ("lighting.kind", t("group_230")),
                ("lighting.power_kw", Val::Int(1)),
            ],
        ),
        (
            "OPT-two-hoists-together",
            vec![
                ("hoist_units", Val::Int(2)),
                ("hoist.pairing", t("together")),
            ],
        ),
        (
            "OPT-two-hoists-selectable",
            vec![
                ("hoist_units", Val::Int(2)),
                ("hoist.pairing", t("selectable")),
            ],
        ),
        ("OPT-load-display", vec![("display.load", Val::Bool(true))]),
        (
            "OPT-tandem-relay",
            vec![
                ("stages.any", Val::Bool(true)),
                ("tandem.active", Val::Bool(true)),
                ("plc.sensors", Val::Bool(false)),
                ("crane.kind", t("tandem")),
                ("tandem.technique", t("relay_interface")),
                ("tandem.project_split", t("both_cranes_one_project")),
                ("tandem.crab_interface", Val::Bool(true)),
            ],
        ),
        (
            "OPT-sensors-plc",
            vec![
                ("stages.any", Val::Bool(true)),
                ("plc.sensors", Val::Bool(true)),
                ("plc.bypass_travel", Val::Bool(true)),
            ],
        ),
        (
            "OPT-safety-plc",
            vec![
                ("crane.kind", t("safety_plc")),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(true)),
                ("safety.feedback_overload", Val::Bool(true)),
            ],
        ),
        (
            "OPT-sockets",
            vec![
                ("socket.230v.count", Val::Int(2)),
                ("supply.neutral", Val::Bool(true)),
            ],
        ),
        (
            "OPT-reports-full",
            vec![
                ("doc.report_set", t("full")),
                ("doc.cabinet_layout", Val::Bool(true)),
            ],
        ),
        (
            "OPT-c13-tandem-sensors",
            vec![
                ("stages.any", Val::Bool(true)),
                ("tandem.active", Val::Bool(true)),
                ("crane.kind", t("tandem")),
                ("tandem.technique", t("relay_interface")),
                ("tandem.project_split", t("both_cranes_one_project")),
                ("tandem.crab_interface", Val::Bool(true)),
                ("plc.sensors", Val::Bool(true)),
                ("plc.bypass_travel", Val::Bool(true)),
            ],
        ),
        (
            "OPT-c25-safety",
            vec![
                ("crane.kind", t("safety_plc")),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(true)),
                ("safety.feedback_overload", Val::Bool(true)),
            ],
        ),
        (
            "OPT-c25-safety-feedback-off",
            vec![
                ("crane.kind", t("safety_plc")),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(false)),
                ("safety.feedback_overload", Val::Bool(false)),
            ],
        ),
        (
            "OPT-safety-plc-feedback-off",
            vec![
                ("crane.kind", t("safety_plc")),
                ("safety.hoist_stop", Val::Bool(true)),
                ("feedback.contacts", Val::Bool(true)),
                ("safety.feedback_contactors", Val::Bool(false)),
                ("safety.feedback_overload", Val::Bool(false)),
            ],
        ),
    ];
    let mut runs: Vec<(String, Context, &str)> = Vec::new();
    for case in &all {
        for controller in ["pendant", "radio"] {
            let ctx: Context = case["input"]
                .as_table()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), val(v)))
                .collect();
            let id = format!("{}/{controller}", case["id"].as_str().unwrap());
            runs.push((id, ctx, controller));
        }
    }
    for (name, extra) in scenarios {
        let mut ctx: Context = Context::new();
        // A scenario named after a core case starts from that case's answers.
        let base = name.strip_prefix("OPT-").and_then(|n| n.split('-').next());
        if let Some(case) = all.iter().find(|c| {
            base.is_some_and(|b| c["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(b)))
        }) {
            for (k, v) in case["input"].as_table().unwrap() {
                ctx.insert(k.clone(), val(v));
            }
        }
        ctx.extend(extra.into_iter().map(|(k, v)| (k.to_owned(), v)));
        runs.push((name.to_owned(), ctx, "pendant"));
    }
    for (id, mut ctx, controller) in runs {
        let id = &id;
        ctx.entry("controller.kind".to_owned())
            .or_insert_with(|| Val::Text(controller.to_owned()));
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
            if id.contains("reports") {
                &doc_set
            } else {
                &set
            },
            &profile,
            &rules,
            &Catalogue::from_ladders(&rules),
            &answers,
        ) {
            Ok(p) => p,
            Err(err) => {
                failures.push(format!("{id}: generate: {err:?}"));
                continue;
            }
        };
        let info = EmitInfo {
            id: id.replace('/', "-"),
            name: id.clone(),
            description: "case".into(),
            plant: "=CRN".into(),
            cabinet: "+A1".into(),
            supply_v: 400.0,
            properties: Default::default(),
        };
        let e = emit(&project, &profile, &map, &info);
        for w in e.skipped_wires.iter().take(3) {
            failures.push(format!("{id}: skipped wire {w}"));
        }
        let Some(t) = e.texts else {
            failures.push(format!("{id}: no spec emitted"));
            continue;
        };
        if let Some(line) = t
            .drawing
            .lines()
            .find(|l| l.starts_with("tag") && l.contains('?'))
        {
            failures.push(format!("{id}: unresolved tag {line}"));
        }
        if let Ok(out) = std::env::var("CRANE_CHECKS_EMIT") {
            let out = Path::new(&out).join(id.replace('/', "-"));
            std::fs::create_dir_all(&out).unwrap();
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
        let spec = match t.parse() {
            Ok(s) => s,
            Err(err) => {
                failures.push(format!("{id}: spec does not parse: {err}"));
                continue;
            }
        };
        let mut doc = novo_core::Document::new(novo_core::Project::new(""));
        // A generated tag the model refuses panics inside the example builder: report it as a failure.
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            novo_examples::build::build_spec(&mut doc, &spec)
        }));
        match built {
            Ok(Ok(_)) => {}
            Ok(Err(err)) => {
                failures.push(format!("{id}: build: {err:?}"));
                continue;
            }
            Err(_) => {
                failures.push(format!("{id}: build panicked (invalid generated tag)"));
                continue;
            }
        }
        let m = from_project_with(doc.project(), &extras);
        let a = run(&m, &Settings::default());
        if a != run(
            &from_project_with(doc.project(), &extras),
            &Settings::default(),
        ) {
            failures.push(format!("{id}: findings differ between runs"));
        }
        let mut per: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &a {
            if !CATALOGUE.iter().any(|c| c.id == f.check) {
                failures.push(format!("{id}: {} not in the catalogue", f.check));
            }
            *per.entry(f.check).or_default() += 1;
        }
        summary.push_str(&format!("{id}: {} findings {per:?}\n", a.len()));
        for f in &a {
            detail.push_str(&format!(
                "{id} {} {:?} {}: {}\n",
                f.check, f.severity, f.subject, f.message
            ));
        }
    }
    if let Ok(path) = std::env::var("CRANE_CHECKS_SUMMARY") {
        std::fs::write(path, &summary).unwrap();
    }
    if let Ok(path) = std::env::var("CRANE_CHECKS_DETAIL") {
        std::fs::write(path, &detail).unwrap();
    }
    eprintln!("{summary}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
