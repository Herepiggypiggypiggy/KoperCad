//! The audit report and summary written from `results.json`.

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Value, json};

/// The merge-gate view: one row per scenario, one column per window size,
/// then only the blocking findings (S1 to S3). Short enough for a PR comment.
pub(crate) fn render_summary(v: &Value) -> String {
    let sizes: Vec<String> = v["sizes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    let rows = v["scenarios"].as_array().cloned().unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for r in &rows {
        let n = r["name"].as_str().unwrap_or("").to_string();
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let sum = &v["summary"];
    let ok = sum["failed"].as_u64().unwrap_or(0) == 0 && sum["blocking"].as_u64().unwrap_or(0) == 0;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "**QA gate: {}** ({} run(s), {} failed, {} blocking finding(s))\n",
        if ok { "PASS" } else { "FAIL" },
        sum["runs"],
        sum["failed"],
        sum["blocking"]
    );
    let _ = writeln!(s, "| Scenario | {} |", sizes.join(" | "));
    let _ = writeln!(s, "|---|{}", "---|".repeat(sizes.len()));
    for n in &names {
        let mut cells = Vec::new();
        for z in &sizes {
            let hit = rows
                .iter()
                .find(|r| r["name"].as_str() == Some(n) && r["size"].as_str() == Some(z));
            cells.push(match hit {
                None => "-".to_string(),
                Some(r) if r["status"].as_str() == Some("pass") => "pass".to_string(),
                Some(r) => {
                    let ids = r["findings"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    format!("FAIL {ids}")
                }
            });
        }
        let _ = writeln!(s, "| {} | {} |", n, cells.join(" | "));
    }
    let mut any = false;
    for f in v["findings"].as_array().into_iter().flatten() {
        if matches!(f["severity"].as_str(), Some("S1" | "S2" | "S3")) {
            if !any {
                let _ = writeln!(s, "\nBlocking findings:\n");
                any = true;
            }
            let _ = writeln!(
                s,
                "- {} {} ({}, {}): {}",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["area"].as_str().unwrap_or(""),
                f["size"].as_str().unwrap_or(""),
                f["title"].as_str().unwrap_or("")
            );
        }
    }
    s
}

/// Which program the run used and whether it can be older than the code it is
/// meant to show: path, build time, git HEAD and a warning when stale.
pub(crate) fn binary_provenance(app: &Path, root: &Path) -> Value {
    let secs = |t: std::time::SystemTime| {
        t.duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    };
    let built = std::fs::metadata(app)
        .and_then(|m| m.modified())
        .ok()
        .map(secs);
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let head = git(&["rev-parse", "--short=10", "HEAD"]);
    // Only what the build really uses counts: tests, examples and docs never rebuild the program.
    let head_time = git(&[
        "log",
        "-1",
        "--format=%ct",
        "--",
        ":(glob)crates/*/src/**",
        ":(glob)crates/*/build.rs",
        ":(glob)crates/*/Cargo.toml",
        "assets/lessons",
        "Cargo.lock",
    ])
    .and_then(|t| t.parse::<i64>().ok());
    let mtime = |p: &Path| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .map(secs)
    };
    let mut newest = 0;
    // cargo's own list of the files the program was built from (the `.d` file beside it).
    match std::fs::read_to_string(app.with_extension("d")) {
        Ok(d) => {
            let deps = d.replace("\\\n", " ");
            let deps = deps.split_once(": ").map_or("", |x| x.1);
            for f in deps.split_whitespace() {
                newest = newest.max(
                    mtime(&root.join(f))
                        .or_else(|| mtime(Path::new(f)))
                        .unwrap_or(0),
                );
            }
        }
        Err(_) => {
            for dir in ["crates", "assets/lessons"] {
                newest = newest.max(newest_source(&root.join(dir)));
            }
        }
    }
    for f in ["Cargo.lock", "assets/lessons"] {
        newest = newest.max(mtime(&root.join(f)).unwrap_or(0));
    }
    let warning = judge(
        recorded(root, app),
        stale_reason(built, (newest > 0).then_some(newest), head_time),
    );
    json!({
        "path": std::fs::canonicalize(app).unwrap_or_else(|_| app.to_path_buf()).display().to_string(),
        "built": built.map(|t| format!("{t} (unix time)")),
        "git_head": head,
        "warning": warning,
    })
}

/// Whether the program was built from the sources as they are now, by the record
/// `scripts/build-inputs.sh build` leaves beside it. `None`: nothing recorded.
pub(crate) fn recorded(root: &Path, program: &Path) -> Option<bool> {
    // The script runs in the repository, so a relative path needs to be made whole.
    let program = std::fs::canonicalize(program).ok()?;
    let status = std::process::Command::new("bash")
        .arg("scripts/build-inputs.sh")
        .arg("check")
        .arg(program)
        .current_dir(root)
        .status()
        .ok()?;
    match status.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

/// The record decides where there is one; without one the times do, as before.
pub(crate) fn judge(recorded: Option<bool>, by_time: Option<String>) -> Option<String> {
    match recorded {
        Some(true) => None,
        Some(false) => Some(
            "the program is older than the source: it was built from other content, rebuild before testing"
                .into(),
        ),
        None => by_time,
    }
}

/// Newest modification time (unix seconds) of a source file below `dir`.
pub(crate) fn newest_source(dir: &Path) -> i64 {
    let mut newest = 0;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        if matches!(
            name.to_str(),
            Some("target" | ".git" | "tests" | "examples" | "benches")
        ) || p.extension().is_some_and(|x| x == "md")
        {
            continue;
        }
        if p.is_dir() {
            newest = newest.max(newest_source(&p));
        } else if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
            newest = newest.max(
                t.duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64),
            );
        }
    }
    newest
}

/// A warning text when the program is missing or older than the newest source
/// file or the HEAD commit, else `None`. All times are unix seconds.
pub(crate) fn stale_reason(
    built: Option<i64>,
    newest_source: Option<i64>,
    head_commit: Option<i64>,
) -> Option<String> {
    let Some(built) = built else {
        return Some("the program to test cannot be read, its build time is unknown".into());
    };
    if let Some(n) = newest_source.filter(|&n| n > built) {
        return Some(format!(
            "the program is older than the newest source file by {} s, it was built before the latest change",
            n - built
        ));
    }
    head_commit.filter(|&h| h > built).map(|h| {
        format!(
            "the program is older than the HEAD commit by {} s, rebuild before testing",
            h - built
        )
    })
}

/// The audit report: summary, scenario table, then every finding with the
/// steps that led to it, what was expected, what was seen and the picture.
pub(crate) fn render_report(v: &Value) -> String {
    let mut s = String::new();
    let sum = &v["summary"];
    let _ = writeln!(s, "# KoperCAD QA run\n");
    let _ = writeln!(
        s,
        "Platform {}, window sizes {}. {} run(s): {} passed, {} failed; {} finding(s) ({} blocking, S1 to S3).\n",
        v["platform"].as_str().unwrap_or("?"),
        v["sizes"].as_array().map_or(String::new(), |a| a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")),
        sum["runs"],
        sum["passed"],
        sum["failed"],
        sum["findings"],
        sum["blocking"]
    );
    if let Some(b) = v["binary"].as_object() {
        let _ = writeln!(
            s,
            "Program: `{}`, built {}, source at git {}.\n",
            b.get("path").and_then(Value::as_str).unwrap_or("?"),
            b.get("built").and_then(Value::as_str).unwrap_or("unknown"),
            b.get("git_head")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
        );
        if let Some(w) = b.get("warning").and_then(Value::as_str) {
            let _ = writeln!(
                s,
                "> **WARNING: {w}** The pictures may not show the current code.\n"
            );
        }
    }
    if let Some(i) = v["app_info"].as_object() {
        let _ = writeln!(
            s,
            "App: {}x{} points at scale {}.\n",
            i.get("size").map_or(Value::Null, |x| x[0].clone()),
            i.get("size").map_or(Value::Null, |x| x[1].clone()),
            i.get("pixels_per_point").cloned().unwrap_or(Value::Null)
        );
    }
    let _ = writeln!(
        s,
        "## Scenarios\n\n| Scenario | Area | Size | Result | Findings | Pictures |\n|---|---|---|---|---|---|"
    );
    for r in v["scenarios"].as_array().into_iter().flatten() {
        let f = r["findings"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let _ = writeln!(
            s,
            "| {} ({}) | {} | {} | {} | {} | {} |",
            r["title"].as_str().unwrap_or(""),
            r["name"].as_str().unwrap_or(""),
            r["area"].as_str().unwrap_or(""),
            r["size"].as_str().unwrap_or(""),
            r["status"].as_str().unwrap_or(""),
            if f.is_empty() { "-".into() } else { f },
            r["shots"].as_array().map_or(0, Vec::len),
        );
    }
    let kept: Vec<String> = v["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|r| r["files"].as_array().into_iter().flatten())
        .filter_map(|f| f.as_str().map(|f| format!("- `{f}`")))
        .collect();
    if !kept.is_empty() {
        let _ = writeln!(
            s,
            "\n## Files kept\n\nExports the run wrote, copied next to this report:\n"
        );
        for k in kept {
            let _ = writeln!(s, "{k}");
        }
    }
    let measured: Vec<(String, String, String)> = v["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|r| {
            let (name, size) = (
                r["name"].as_str().unwrap_or("").to_owned(),
                r["size"].as_str().unwrap_or("").to_owned(),
            );
            r["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(move |st| {
                    Some((
                        format!("{name} @ {size}"),
                        st["step"].as_str()?.to_owned(),
                        st["note"].as_str()?.to_owned(),
                    ))
                })
        })
        .collect();
    if !measured.is_empty() {
        let _ = writeln!(
            s,
            "\n## Measurements\n\n| Scenario | Step | Result |\n|---|---|---|"
        );
        for (scenario, step, note) in &measured {
            let _ = writeln!(s, "| {scenario} | {step} | {note} |");
        }
    }
    let sweeps = v["sweeps"].as_array().cloned().unwrap_or_default();
    if !sweeps.is_empty() {
        let _ = writeln!(
            s,
            "\n## Sweeps\n\n| Scenario | Size | Kind | Total | Ran | Unavailable | Not found | Crashed |\n|---|---|---|---|---|---|---|---|"
        );
        for w in &sweeps {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} | {} | {} |",
                w["scenario"].as_str().unwrap_or(""),
                w["size"].as_str().unwrap_or(""),
                w["kind"].as_str().unwrap_or(""),
                w["total"],
                w["ran"],
                w["unavailable"],
                w["not_found"],
                w["crashed"]
            );
        }
        let _ = writeln!(
            s,
            "\nPer-item results are in `results.json` under `sweeps`."
        );
    }
    let _ = writeln!(s, "\n## Findings\n");
    let findings = v["findings"].as_array().cloned().unwrap_or_default();
    if findings.is_empty() {
        let _ = writeln!(s, "None.\n");
    } else {
        let _ = writeln!(
            s,
            "| # | Sev | Area | Size | Title | Evidence |\n|---|---|---|---|---|---|"
        );
        for f in &findings {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} |",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["area"].as_str().unwrap_or(""),
                f["size"].as_str().unwrap_or(""),
                f["title"].as_str().unwrap_or(""),
                f["screenshot"].as_str().unwrap_or("-"),
            );
        }
        for f in &findings {
            let _ = writeln!(
                s,
                "\n### {} {} {}\n",
                f["id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["title"].as_str().unwrap_or("")
            );
            let _ = writeln!(
                s,
                "Scenario `{}` at {}. Kind: {}.\n",
                f["scenario"].as_str().unwrap_or(""),
                f["size"].as_str().unwrap_or(""),
                f["kind"].as_str().unwrap_or("")
            );
            let steps = f["steps"].as_array().cloned().unwrap_or_default();
            if !steps.is_empty() {
                let _ = writeln!(s, "Steps:\n");
                for (i, st) in steps.iter().enumerate() {
                    let _ = writeln!(s, "{}. `{}`", i + 1, st.as_str().unwrap_or(""));
                }
                let _ = writeln!(s);
            }
            let _ = writeln!(s, "- Expected: {}", f["expected"].as_str().unwrap_or(""));
            let _ = writeln!(s, "- Saw: {}", f["saw"].as_str().unwrap_or(""));
            if let Some(p) = f["screenshot"].as_str() {
                let _ = writeln!(s, "\n![{}]({p})", f["id"].as_str().unwrap_or("shot"));
            }
        }
    }
    let _ = writeln!(
        s,
        "\nSeverity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility."
    );
    s
}
