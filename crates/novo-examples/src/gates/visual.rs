//! G-visual: the QA scenarios of an example, from the scenario files and, when a QA run is given,
//! from that run's `results.json` (kept on the project mount, never in the repository).
//!
//! With a run: the scenarios that mention the example (by title or name) must have passed at both
//! 1366x768 and 1920x1080 with no blocking finding (S1 to S3), and among their screenshots there
//! must be one of the cabinet and one of the 3D view. Without a run the gate is at best `partial`.

use std::path::Path;

use serde_json::Value;

use super::{Cell, ExampleSpec, Roots, Status};

const SIZES: [&str; 2] = ["1366x768", "1920x1080"];

pub(super) fn gate(spec: &ExampleSpec, roots: &Roots) -> Cell {
    let (with_key, with_layout) = scan_scenarios(spec, &roots.repo.join("qa").join("scenarios"));
    if with_key == 0 {
        return Cell::new(
            Status::Missing,
            format!("no QA scenario mentions \"{}\"", spec.keyword),
        );
    }
    let scenarios = format!("{with_key} scenarios mention it, {with_layout} with check_layout");
    match &roots.evidence {
        None => Cell::new(
            Status::Partial,
            format!("{scenarios}; no QA run given (--evidence)"),
        ),
        Some(path) => match from_run(spec, path) {
            Ok(cell) => Cell::new(cell.status, format!("{scenarios}; {}", cell.detail)),
            Err(e) => Cell::new(Status::Partial, format!("{scenarios}; {e}")),
        },
    }
}

fn scan_scenarios(spec: &ExampleSpec, dir: &Path) -> (usize, usize) {
    let key = spec.keyword.to_lowercase();
    let (mut with_key, mut with_layout) = (0, 0);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.filter_map(Result::ok) {
            if e.path().extension().is_none_or(|x| x != "qa") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            if text.to_lowercase().contains(&key) {
                with_key += 1;
                if text.contains("check_layout") {
                    with_layout += 1;
                }
            }
        }
    }
    (with_key, with_layout)
}

fn from_run(spec: &ExampleSpec, path: &Path) -> Result<Cell, String> {
    let file = if path.is_dir() {
        path.join("results.json")
    } else {
        path.to_path_buf()
    };
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let run: Value = serde_json::from_str(&text).map_err(|e| format!("not a QA run: {e}"))?;
    Ok(judge(spec, &run))
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The verdict on one run's `results.json`.
fn judge(spec: &ExampleSpec, run: &Value) -> Cell {
    let key = spec.keyword.to_lowercase();
    let empty = Vec::new();
    let scenarios = run
        .get("scenarios")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let findings = run
        .get("findings")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mine: Vec<&Value> = scenarios
        .iter()
        .filter(|s| {
            format!("{} {}", text(s, "title"), text(s, "name"))
                .to_lowercase()
                .contains(&key)
        })
        .collect();
    if mine.is_empty() {
        return Cell::new(Status::Partial, "the QA run has no scenario of it");
    }
    let failed: Vec<String> = mine
        .iter()
        .filter(|s| text(s, "status") != "pass")
        .map(|s| format!("{} {}", text(s, "name"), text(s, "size")))
        .collect();
    let blocking: Vec<String> = findings
        .iter()
        .filter(|f| {
            matches!(text(f, "severity"), "S1" | "S2" | "S3")
                && mine.iter().any(|s| {
                    text(s, "name") == text(f, "scenario") && text(s, "size") == text(f, "size")
                })
        })
        .map(|f| format!("{} {}", text(f, "scenario"), text(f, "title")))
        .collect();
    let missing_size: Vec<&str> = SIZES
        .iter()
        .copied()
        .filter(|z| !mine.iter().any(|s| text(s, "size") == *z))
        .collect();
    let shots: Vec<String> = mine
        .iter()
        .flat_map(|s| {
            s.get("shots")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .filter_map(|v| v.as_str().map(str::to_lowercase))
        .collect();
    let has = |word: &str| shots.iter().any(|s| s.contains(word));
    let mut missing_views = Vec::new();
    if !has("cabinet") {
        missing_views.push("cabinet");
    }
    if !has("3d") {
        missing_views.push("3D");
    }
    let detail = format!("QA run: {} runs", mine.len());
    if !failed.is_empty() || !blocking.is_empty() {
        let mut why = failed;
        why.extend(blocking);
        return Cell::new(
            Status::Missing,
            format!("{detail}, failing: {}", why.join("; ")),
        );
    }
    if !missing_size.is_empty() || !missing_views.is_empty() {
        return Cell::new(
            Status::Partial,
            format!(
                "{detail}, all pass; missing sizes [{}], missing pictures [{}]",
                missing_size.join(", "),
                missing_views.join(", ")
            ),
        );
    }
    Cell::new(
        Status::Done,
        format!("{detail} at both sizes, 0 blocking findings, cabinet and 3D pictures"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::Kind;
    use novo_core::Document;

    fn spec() -> ExampleSpec {
        ExampleSpec {
            id: "x",
            name: "X",
            kind: Kind::Example,
            cabinet: None,
            command: None,
            palette: None,
            keyword: "roller door",
            build: std::sync::Arc::new(|_: &mut Document| Ok(())),
            dir: None,
        }
    }

    fn run(extra: &str) -> Value {
        serde_json::from_str(&format!(
            r#"{{"scenarios":[
              {{"name":"2440-gallery-door","title":"Example gallery: roller door","size":"1366x768","status":"pass","shots":["shots/a-cabinet.png","shots/a-3d.png"]}},
              {{"name":"2440-gallery-door","title":"Example gallery: roller door","size":"1920x1080","status":"{status}","shots":[]}}],
              "findings":[{extra}]}}"#,
            status = "pass"
        ))
        .unwrap()
    }

    #[test]
    fn a_run_with_both_sizes_and_the_pictures_is_done() {
        assert_eq!(judge(&spec(), &run("")).status, Status::Done);
    }

    #[test]
    fn a_blocking_finding_or_a_failed_run_is_missing() {
        let f = r#"{"scenario":"2440-gallery-door","size":"1920x1080","severity":"S2","title":"clipped"}"#;
        let c = judge(&spec(), &run(f));
        assert_eq!(c.status, Status::Missing);
        assert!(c.detail.contains("clipped"), "{}", c.detail);
        // A cosmetic finding (S4) does not block.
        let f4 =
            r#"{"scenario":"2440-gallery-door","size":"1920x1080","severity":"S4","title":"x"}"#;
        assert_eq!(judge(&spec(), &run(f4)).status, Status::Done);
        let mut failed = run("");
        failed["scenarios"][1]["status"] = Value::String("fail".into());
        assert_eq!(judge(&spec(), &failed).status, Status::Missing);
    }

    #[test]
    fn one_size_or_no_run_of_the_example_is_partial() {
        let mut one = run("");
        one["scenarios"].as_array_mut().unwrap().pop();
        assert_eq!(judge(&spec(), &one).status, Status::Partial);
        let mut other = spec();
        other.keyword = "pump station";
        assert_eq!(judge(&other, &run("")).status, Status::Partial);
    }
}
