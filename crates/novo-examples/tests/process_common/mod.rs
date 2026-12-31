//! What the tests of the process generators share.
#![allow(dead_code)]

use novo_core::Document;
use novo_examples::lineup::SpecTexts;
use novo_examples::spec_validate::validate;
use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};

/// Writes the five spec files to `$DUMP_SPEC/<name>` for a look at the drawing.
pub fn dump(texts: &SpecTexts, name: &str) {
    let Some(root) = std::env::var_os("DUMP_SPEC") else {
        return;
    };
    let dir = std::path::Path::new(&root).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in [
        ("example.toml", &texts.example),
        ("devices.toml", &texts.devices),
        ("drawing.toml", &texts.drawing),
        ("wiring.toml", &texts.wiring),
        ("cabinet.toml", &texts.cabinet),
    ] {
        std::fs::write(dir.join(file), text).unwrap();
    }
}

pub fn build(texts: &SpecTexts) -> Document {
    let spec = texts.parse().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{e}"));
    doc
}

/// Wires without a route or with a slanted segment.
pub fn crooked(doc: &Document) -> Vec<String> {
    let p = doc.project();
    let mut bad = Vec::new();
    for w in p.wires() {
        let Some(pts) = novo_wiring::geometry::wire_points(p, w.id) else {
            bad.push(format!("wire {:?} has no route", w.id));
            continue;
        };
        for s in pts.windows(2) {
            if (s[0].x - s[1].x).abs() > 1e-6 && (s[0].y - s[1].y).abs() > 1e-6 {
                bad.push(format!(
                    "page {:?}: ({}, {}) to ({}, {})",
                    w.page, s[0].x, s[0].y, s[1].x, s[1].y
                ));
            }
        }
    }
    bad
}

/// The design check's errors and warnings.
pub fn findings(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|f| f.severity != novo_checks::Severity::Info)
        .map(|f| format!("{:?} {:?} {}", f.severity, f.kind, f.message))
        .collect()
}

pub fn cabinet_is_clean(doc: &Document, what: &str) {
    let rules = novo_layout::rules::RuleSet::standard();
    let project = doc.project();
    for s in project.structures().filter(|s| s.plate.is_some()) {
        let layout = novo_layout::model::load(project, s.id).expect("a plate");
        let specs = novo_layout::rules::model::specs(project, s.id);
        let ducts = novo_layout::model::ducts(project, s.id);
        let tag = |id: u64| {
            project
                .device(novo_core::DeviceId::from(id))
                .map_or_else(String::new, |d| d.tag.to_string())
        };
        let text: Vec<String> = novo_layout::check::check_surfaces(&layout, &ducts, &specs, &rules)
            .iter()
            .map(|v| v.describe(&rules, &tag))
            .collect();
        assert!(text.is_empty(), "{what}: {text:#?}");
        assert!(layout.report().opening_conflicts.is_empty(), "{what}");
        assert!(
            layout.opening_problems.is_empty(),
            "{what}: {:?}",
            layout.opening_problems
        );
    }
}

pub fn op(t: f64, device: &str, operated: bool) -> Step {
    Step {
        t,
        action: Action::Operate {
            device: device.into(),
            pin: None,
            operated,
        },
        note: String::new(),
    }
}

pub fn coil(t: f64, device: &str, on: bool, note: &str) -> Step {
    Step {
        t,
        action: Action::Expect {
            check: Check::Coil {
                device: device.into(),
                on,
            },
        },
        note: note.into(),
    }
}

/// Runs `steps` one second after the emergency stop relay was reset and Start pressed. The Start
/// also latches hand running, which needs the release of the plant: see [`start`].
pub fn walk(doc: &Document, steps: Vec<Step>) {
    let cab = |button: &str| {
        let plant = doc
            .project()
            .devices()
            .map(|d| d.tag.to_string())
            .find(|t| t.ends_with("-S60"))
            .expect("a reset button");
        plant.replace("-S60", button)
    };
    let mut all = vec![
        op(0.0, &cab("-S60"), true),
        op(0.1, &cab("-S60"), false),
        op(0.2, &cab("-S61"), true),
        op(0.3, &cab("-S61"), false),
    ];
    all.extend(steps.into_iter().map(|mut s| {
        s.t += 1.0;
        s
    }));
    let w = Walkthrough {
        format: 1,
        name: "process".into(),
        description: String::new(),
        tail: 0.5,
        steps: all,
    };
    let report = run(doc.project(), &w);
    let failed: Vec<String> = report
        .steps
        .iter()
        .filter(|s| s.verdict == Verdict::Fail)
        .map(|s| format!("t={} {} ({}): {}", s.t, s.label, s.note, s.detail))
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// No relay is drawn with more contacts than its four, and no timer with more than one.
pub fn relays_have_the_contacts(texts: &SpecTexts, what: &str) {
    let drawing: toml::Value = toml::from_str(&texts.drawing).unwrap();
    let devices: toml::Value = toml::from_str(&texts.devices).unwrap();
    let text = |v: &toml::Value, key: &str| -> String {
        v.get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let mut seen = 0;
    for d in devices["device"].as_array().unwrap() {
        let article = text(d, "article");
        let most = match article.as_str() {
            "RELAY-4CO-24VDC" => 4,
            "TIMER-ON-24VDC" | "TIMER-OFF-24VDC" => 1,
            _ => continue,
        };
        seen += 1;
        let tag = text(d, "tag");
        let drawn = drawing["element"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| text(s, "tag") == tag && text(s, "symbol").contains("/contacts/"))
            .count();
        assert!(
            (1..=most).contains(&drawn),
            "{what}: {tag} is drawn with {drawn} contacts, {article} has {most}"
        );
    }
    assert!(seen > 0, "{what}: no relays found");
}
