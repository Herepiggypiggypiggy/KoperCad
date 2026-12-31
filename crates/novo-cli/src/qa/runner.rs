//! `qa run`: start the app per scenario and size, run the steps, write `results.json`.

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::testuser::{Server, TestUser, default_app};
use crate::{Failure, exit};

use super::checks::*;
use super::report::*;
use super::scenario::*;
use super::steps::*;
use super::{Run, usage};

pub(crate) fn run_scenarios(r: Run, out: &mut dyn Write) -> Result<i32, Failure> {
    let root = match &r.root {
        Some(p) => p.clone(),
        None => repo_root().unwrap_or_else(|| PathBuf::from(".")),
    };
    let paths: Vec<PathBuf> = r
        .paths
        .iter()
        .map(|p| if p.exists() { p.clone() } else { root.join(p) })
        .collect();
    let paths = if paths.is_empty() {
        vec![root.join("qa/scenarios")]
    } else {
        paths
    };
    let (mut scenarios, unreadable) = load_all(&paths, r.only.as_deref()).map_err(usage)?;
    for b in &unreadable {
        eprintln!("qa: skipped scenario file {b}");
    }
    if !r.slow {
        scenarios.retain(|s| !s.slow);
    }
    if let Some(shard) = r.shard.as_deref() {
        let (n, m) = parse_shard(shard).map_err(usage)?;
        scenarios = take_shard(scenarios, n, m);
    }
    if scenarios.is_empty() {
        return Err(usage("no scenario to run (the sweeps need --slow)".into()));
    }
    if let Some(bad) = r.sizes.iter().find(|z| !valid_size(z)) {
        return Err(usage(format!(
            "`{bad}` is not a size (write WIDTHxHEIGHT, like 1366x768, each side 1 to {MAX_SIZE})"
        )));
    }
    let sizes = if r.sizes.is_empty() {
        vec!["1366x768".to_owned(), "1920x1080".to_owned()]
    } else {
        r.sizes.clone()
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let out_dir = r
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("target/qa/{stamp}")));
    std::fs::create_dir_all(out_dir.join("logs"))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;

    let binary = binary_provenance(&r.app.clone().unwrap_or_else(default_app), &root);
    if let Some(w) = binary["warning"].as_str() {
        eprintln!("\n!!! WARNING: {w}\n!!! The pictures may not show the current code.\n");
        writeln!(out, "WARNING: {w}").ok();
    }
    let mut findings: Vec<Finding> = Vec::new();
    let mut runs: Vec<ScenarioRun> = Vec::new();
    let mut sweeps: Vec<Value> = Vec::new();
    let mut info = Value::Null;
    for sc in &scenarios {
        let these: &[String] = if sc.sizes.is_empty() {
            &sizes
        } else {
            &sc.sizes
        };
        for size in these {
            let started = Instant::now();
            let opts = TestUser::for_qa(r.app.clone(), size, out_dir.join("shots"), sc.env.clone());
            let mut ctx = Ctx {
                srv: Server::new(opts),
                out: &out_dir,
                root: &root,
                scenario: sc,
                size: size.clone(),
                shot_n: 0,
                tree_n: 0,
                held_at: None,
                notes: Vec::new(),
                sweeps: &mut sweeps,
                shots: Vec::new(),
                files: Vec::new(),
                done: Vec::new(),
                findings: &mut findings,
                mine: Vec::new(),
                last_shot: None,
            };
            writeln!(out, "== {} @ {}: {}", sc.file, size, sc.title).ok();
            let mut steps = Vec::new();
            let mut aborted = false;
            // Findings already printed: each is printed when it happens, so a run that is cut off keeps them.
            let mut printed = 0;
            // The app starts on the first step, with a fresh profile.
            if let Err(e) = ctx.srv.ensure() {
                ctx.add(
                    "S1",
                    "crash",
                    "the app did not start".into(),
                    "a window and a control port",
                    e.clone(),
                );
                aborted = true;
            } else if let Ok(i) = ctx.srv.send(json!({"cmd": "info"})) {
                let want = size
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse::<f64>().ok()?, h.parse::<f64>().ok()?]));
                let got = [i["size"][0].as_f64(), i["size"][1].as_f64()];
                if want.is_some_and(|w| got != [Some(w[0]), Some(w[1])]) {
                    ctx.add(
                        "S3",
                        "harness",
                        format!("the window is not {size}"),
                        &format!("a {size} window"),
                        format!(
                            "the window is {:?} points; shots at this size are not what was asked",
                            i["size"]
                        ),
                    );
                }
                if info.is_null() {
                    info = i;
                }
            }
            for (n, st) in sc.steps.iter().enumerate() {
                if aborted {
                    steps.push(StepResult {
                        n: n + 1,
                        text: st.text.clone(),
                        status: "skipped",
                        ms: 0,
                        error: None,
                        note: None,
                    });
                    continue;
                }
                let t = Instant::now();
                ctx.done.push(st.text.clone());
                let res = if sc.auto_next {
                    ctx.press_card_next(&st.words)
                        .and_then(|()| ctx.step(&st.words))
                } else {
                    ctx.step(&st.words)
                };
                let (status, error) = match res {
                    Ok(()) => ("ok", None),
                    Err(e) => {
                        // A step error: the app died or the step could not run.
                        let gone = e.contains("app gone") || e.contains("app closed");
                        let (sev, kind, title) = if gone {
                            (
                                "S1",
                                "crash",
                                "the app stopped responding or exited".to_owned(),
                            )
                        } else {
                            ("S3", "step", format!("step failed: {}", st.text))
                        };
                        let saw = e.clone();
                        ctx.add(sev, kind, title, "the step runs", saw);
                        aborted = true;
                        ("failed", Some(format!("line {}: {e}", st.line)))
                    }
                };
                writeln!(out, "  {:<7} {}", status, st.text).ok();
                for &i in &ctx.mine[printed..] {
                    writeln!(out, "{}", finding_line(&ctx.findings[i])).ok();
                }
                printed = ctx.mine.len();
                steps.push(StepResult {
                    n: n + 1,
                    text: st.text.clone(),
                    status,
                    ms: t.elapsed().as_millis(),
                    error,
                    note: ctx.notes.pop().filter(|_| st.words[0] == "frame_stats"),
                });
            }
            // A lesson walk that stopped part way must not pass, whatever its steps said.
            if !aborted && sc.must_finish_its_lesson() {
                ctx.expect_lesson_finished();
            }
            // The app's own log: panics and GPU validation errors count.
            let log_path = ctx.srv.app_log();
            let _ = ctx.srv.send(json!({"cmd": "quit"}));
            std::thread::sleep(Duration::from_millis(300));
            ctx.srv.stop();
            if let Ok(log) = std::fs::read_to_string(&log_path) {
                let trouble = log_trouble(&log);
                if !trouble.is_empty() {
                    let mut f = Finding {
                        severity: "S1",
                        kind: "log",
                        area: sc.area.clone(),
                        title: "the app log reports a panic or GPU error".into(),
                        scenario: sc.file.clone(),
                        size: size.clone(),
                        steps: ctx.done.clone(),
                        expected: "a clean log".into(),
                        saw: trouble.join(" | "),
                        screenshot: ctx.last_shot.clone(),
                    };
                    if !trouble.iter().any(|l| l.contains("panicked")) {
                        f.severity = "S3";
                    }
                    ctx.findings.push(f);
                    ctx.mine.push(ctx.findings.len() - 1);
                }
                let _ = std::fs::copy(
                    &log_path,
                    out_dir.join(format!("logs/{}-{}.log", sc.file, size)),
                );
            }
            // What came after the last step: an unfinished lesson, the app's log, or an app that did not start.
            for &i in &ctx.mine[printed..] {
                writeln!(out, "{}", finding_line(&ctx.findings[i])).ok();
            }
            let failed = steps.iter().any(|s| s.status == "failed")
                || ctx.mine.iter().any(|&i| ctx.findings[i].severity != "S4");
            let status = if failed { "fail" } else { "pass" };
            runs.push(ScenarioRun {
                name: sc.file.clone(),
                title: sc.title.clone(),
                area: sc.area.clone(),
                size: size.clone(),
                status,
                steps,
                shots: ctx.shots.clone(),
                files: ctx.files.clone(),
                findings: ctx.mine.clone(),
                seconds: started.elapsed().as_secs_f64(),
            });
        }
    }

    let failing = runs.iter().filter(|r| r.status == "fail").count();
    let results = json!({
        "tool": "kopercad-cli qa run",
        "generated": stamp,
        "platform": std::env::consts::OS,
        "app_info": info,
        "binary": binary,
        "sizes": sizes,
        "summary": {
            "runs": runs.len(),
            "passed": runs.len() - failing,
            "failed": failing,
            "findings": findings.len(),
            "blocking": findings.iter().filter(|f| f.severity != "S4").count(),
        },
        "scenarios": runs.iter().map(|r| json!({
            "name": r.name, "title": r.title, "area": r.area, "size": r.size,
            "status": r.status, "seconds": (r.seconds * 10.0).round() / 10.0,
            "shots": r.shots,
            "files": r.files,
            "findings": r.findings.iter().map(|i| format!("F-{:03}", i + 1)).collect::<Vec<_>>(),
            "steps": r.steps.iter().map(|s| json!({
                "n": s.n, "step": s.text, "status": s.status, "ms": s.ms, "error": s.error, "note": s.note,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "findings": findings.iter().enumerate().map(|(i, f)| f.json(i + 1)).collect::<Vec<_>>(),
        "sweeps": sweeps,
    });
    let rjson = serde_json::to_string_pretty(&results)
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    std::fs::write(out_dir.join("results.json"), rjson)
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    std::fs::write(out_dir.join("report.md"), render_report(&results))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    std::fs::write(out_dir.join("summary.md"), render_summary(&results))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    writeln!(
        out,
        "\n{} run(s), {} failed, {} finding(s). Report: {}",
        runs.len(),
        failing,
        findings.len(),
        out_dir.join("report.md").display()
    )
    .ok();
    if !unreadable.is_empty() {
        writeln!(
            out,
            "{} scenario file(s) skipped (not run):\n  {}",
            unreadable.len(),
            unreadable.join("\n  ")
        )
        .ok();
    }
    // The run's profile and the copies of committed projects it opened.
    let pid = std::process::id();
    for d in [
        format!("kopercad-test-user-{pid}"),
        format!("kopercad-qa-open-{pid}"),
    ] {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(d));
    }
    Ok(if failing > 0 {
        exit::PROBLEMS
    } else if !unreadable.is_empty() {
        exit::USAGE
    } else {
        exit::OK
    })
}

pub(crate) fn repo_root() -> Option<PathBuf> {
    let mut d = std::env::current_dir().ok()?;
    loop {
        if d.join("Cargo.toml").exists() && d.join("crates").is_dir() {
            return Some(d);
        }
        if !d.pop() {
            return None;
        }
    }
}

/// `N/M` with 1 <= N <= M.
fn parse_shard(text: &str) -> Result<(usize, usize), String> {
    let bad = || format!("`{text}` is not a shard (write N/M, like 2/4, with N from 1 to M)");
    let (n, m) = text.split_once('/').ok_or_else(bad)?;
    let (n, m): (usize, usize) = (
        n.trim().parse().map_err(|_| bad())?,
        m.trim().parse().map_err(|_| bad())?,
    );
    if n == 0 || m == 0 || n > m {
        return Err(bad());
    }
    Ok((n, m))
}

/// One line for the run's output; the report at the end has the rest.
fn finding_line(f: &Finding) -> String {
    let text = format!("{} {}: {} (saw: {})", f.severity, f.kind, f.title, f.saw);
    let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = line.chars().take(400).collect();
    if short.len() < line.len() {
        short.push('…');
    }
    format!("  finding {short}")
}

/// Every M-th scenario starting at the N-th, so slow neighbours spread over the shards.
fn take_shard<T>(list: Vec<T>, n: usize, m: usize) -> Vec<T> {
    list.into_iter()
        .enumerate()
        .filter(|(i, _)| i % m == n - 1)
        .map(|(_, s)| s)
        .collect()
}

#[cfg(test)]
mod shard_tests {
    use super::*;

    #[test]
    fn shards_cover_the_list_once() {
        let all: Vec<u32> = (0..10).collect();
        let mut got: Vec<u32> = (1..=3)
            .flat_map(|n| take_shard(all.clone(), n, 3))
            .collect();
        got.sort_unstable();
        assert_eq!(got, all);
        assert_eq!(take_shard(all, 2, 3), vec![1, 4, 7]);
    }

    #[test]
    fn bad_shards_are_refused() {
        for t in ["", "2", "0/3", "4/3", "a/b", "1/0"] {
            assert!(parse_shard(t).is_err(), "{t}");
        }
        assert_eq!(parse_shard("2/4"), Ok((2, 4)));
    }
}

#[cfg(test)]
mod finding_line_tests {
    use super::*;

    fn finding(saw: &str) -> Finding {
        Finding {
            severity: "S3",
            kind: "expect",
            area: "Area".into(),
            title: "the text is missing".into(),
            scenario: "1-x".into(),
            size: "1366x768".into(),
            steps: Vec::new(),
            expected: "the text".into(),
            saw: saw.to_owned(),
            screenshot: None,
        }
    }

    #[test]
    fn a_finding_is_one_line_with_what_was_seen() {
        assert_eq!(
            finding_line(&finding("first\nsecond")),
            "  finding S3 expect: the text is missing (saw: first second)"
        );
    }

    #[test]
    fn a_long_finding_is_cut_short() {
        let line = finding_line(&finding(&"x".repeat(1000)));
        assert!(line.ends_with('…'), "{line}");
        assert_eq!(line.chars().count(), "  finding ".len() + 401);
    }
}
