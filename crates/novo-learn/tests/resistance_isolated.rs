//! B7-508: a resistance or continuity reading is only taken on a dead circuit, so no lesson step
//! may tick on one taken with the supply on.

use std::path::Path;

fn check_value(value: &toml::Value, lesson: &str, step: &str, bad: &mut Vec<String>) {
    match value {
        toml::Value::Table(table) => {
            if let Some(m) = table.get("measured") {
                let kind = m.get("kind").and_then(toml::Value::as_str);
                if matches!(kind, Some("resistance" | "continuity"))
                    && m.get("supply_off").and_then(toml::Value::as_bool) != Some(true)
                {
                    bad.push(format!("{lesson}: {step}"));
                }
            }
            for v in table.values() {
                check_value(v, lesson, step, bad);
            }
        }
        toml::Value::Array(list) => {
            for v in list {
                check_value(v, lesson, step, bad);
            }
        }
        _ => {}
    }
}

#[test]
fn every_resistance_step_needs_the_supply_off() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let mut bad = Vec::new();
    let mut seen = 0;
    for dir in std::fs::read_dir(root).expect("the lessons").flatten() {
        let Ok(text) = std::fs::read_to_string(dir.path().join("lesson.toml")) else {
            continue;
        };
        let lesson: toml::Table = text.parse().expect("the lesson is TOML");
        seen += 1;
        let name = dir.file_name().to_string_lossy().into_owned();
        for step in lesson
            .get("step")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let id = step.get("id").and_then(toml::Value::as_str).unwrap_or("?");
            if let Some(expect) = step.get("expect") {
                check_value(expect, &name, id, &mut bad);
            }
        }
    }
    assert!(seen > 100, "only {seen} lessons read");
    assert!(bad.is_empty(), "these tick on a live circuit: {bad:?}");
}
