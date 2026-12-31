//! Tests of the scenario format, the checks and the report.

use std::path::Path;

use serde_json::json;

use super::checks::*;
use super::report::*;
use super::scenario::*;
use super::steps::*;

#[test]
fn pointer_words_set_button_unit_and_held_keys() {
    let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut args = serde_json::json!({});
    pointer_words(&words(&["middle", "shift", "line", "alt"]), &mut args).unwrap();
    assert_eq!(args["button"], "middle");
    assert_eq!(args["unit"], "line");
    assert_eq!(args["modifiers"], serde_json::json!(["shift", "alt"]));
    let mut none = serde_json::json!({});
    pointer_words(&[], &mut none).unwrap();
    assert!(none.get("button").is_none() && none.get("modifiers").is_none());
    let err = pointer_words(&words(&["left"]), &mut none).unwrap_err();
    assert!(err.contains("`left`"));
}

#[test]
fn text_check_skips_table_cells_but_not_sentences() {
    let long = "TeSys D contactor, 3 pole, AC-3 9 A / 4 kW at 400 V, coil 24 V DC, 1 NO";
    let node = |label: &str, x0: f64, x1: f64, y: f64| serde_json::json!({"role": "Label", "label": label, "rect": [x0, y, x1, y + 16.0]});
    let row = vec![
        node("Schneider Electric", 49.0, 200.0, 100.0),
        node("LC1D09BD", 269.0, 400.0, 100.0),
        node(long, 566.0, 1050.0, 100.0),
        node("Not imported", 1360.0, 1440.0, 100.0),
    ];
    assert!(text_hits(&row, 8, true).is_empty());
    // Not opted in: the long cell is flagged.
    assert_eq!(text_hits(&row, 8, false).len(), 1);
    let alone = vec![node(long, 566.0, 1050.0, 100.0)];
    assert_eq!(text_hits(&alone, 8, true).len(), 1);
    // Explanation sentences next to short labels or to each other are still flagged.
    let note = "Pick a part from the list, then press Place to put it on the page and wire it up";
    let beside = vec![
        node("Parts", 10.0, 60.0, 200.0),
        node("Close", 70.0, 120.0, 200.0),
        node(note, 130.0, 700.0, 200.0),
    ];
    assert_eq!(text_hits(&beside, 8, true).len(), 1);
    let beside = vec![
        node("Hint", 10.0, 60.0, 200.0),
        node(note, 70.0, 700.0, 200.0),
    ];
    assert_eq!(text_hits(&beside, 8, true).len(), 1);
    let two_notes = vec![
        node(note, 10.0, 500.0, 300.0),
        node(
            "Then save the project with ctrl+s and reopen it from the start screen later",
            510.0,
            1000.0,
            300.0,
        ),
        node("OK", 1010.0, 1050.0, 300.0),
    ];
    assert_eq!(text_hits(&two_notes, 8, true).len(), 1);
}

#[test]
fn match_paths_expands_a_star_in_any_folder_or_file_name() {
    let dir = std::env::temp_dir().join(format!("qa-match-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("run-7/out dir")).unwrap();
    std::fs::create_dir_all(dir.join("run-8/out dir")).unwrap();
    std::fs::write(dir.join("run-7/out dir/a plate.pdf"), b"1234").unwrap();
    std::fs::write(dir.join("run-8/out dir/b plate.pdf"), b"12").unwrap();
    std::fs::write(dir.join("run-8/out dir/b.txt"), b"1").unwrap();
    let both = match_paths(&dir.join("run-*/out dir/*plate.pdf"));
    assert_eq!(both.len(), 2);
    assert_eq!(biggest_match(&dir.join("run-*/out dir/*plate.pdf")), 4);
    // One name, no star: only that file.
    assert_eq!(match_paths(&dir.join("run-8/out dir/b.txt")).len(), 1);
    // Nothing matches: empty, size 0.
    assert!(match_paths(&dir.join("run-*/out dir/*.dxf")).is_empty());
    assert_eq!(biggest_match(&dir.join("run-9/none.pdf")), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scenario_parses_headers_quotes_and_comments() {
    let s = parse_scenario(
        "x",
        "# c\n@title Hello there\n@area Cabinet\n@sizes 1366x768\nclick_text \"Open example\"\nshot a\n",
    )
    .unwrap();
    assert_eq!(s.title, "Hello there");
    assert_eq!(s.area, "Cabinet");
    assert_eq!(s.sizes, ["1366x768"]);
    assert_eq!(s.steps.len(), 2);
    assert_eq!(s.steps[0].words, ["click_text", "Open example"]);
}

/// A scenario number (the digits and an optional letter before the first `-`) names one
/// scenario for evidence, reports and PR notes, so every number is used once. The old shared
/// numbers were renamed in the restructure lane 7; `qa/scenarios/numbers-alias.txt` maps each
/// old file name to its new one and every new name in it must exist.
#[test]
fn scenario_numbers_are_unique() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut seen: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for e in std::fs::read_dir(root.join("qa/scenarios")).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().to_string();
        if !name.ends_with(".qa") {
            continue;
        }
        let key: String = name.split('-').next().unwrap_or("").to_string();
        seen.entry(key).or_default().push(name);
    }
    for (key, files) in &seen {
        assert!(
            files.len() < 2,
            "scenario number {key} is used by {files:?}: give the newer one an unused number"
        );
    }
    let alias = std::fs::read_to_string(root.join("qa/scenarios/numbers-alias.txt")).unwrap();
    for line in alias
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let (old, new) = line.split_once(' ').expect("old name, space, new name");
        assert!(
            root.join("qa/scenarios").join(new.trim()).exists(),
            "numbers-alias.txt: {new} (was {old}) does not exist"
        );
    }
}

#[test]
fn sizes_must_be_width_x_height() {
    assert!(valid_size("1366x768"));
    assert!(valid_size("8192x8192"));
    for bad in [
        "foo",
        "1366",
        "x768",
        "0x768",
        "1366x",
        "13.5x7",
        "-1x5",
        "100000x100000",
        "8193x768",
        "1366x8193",
    ] {
        assert!(!valid_size(bad), "{bad}");
    }
    assert!(parse_scenario("t", "@sizes 1366x768 foo\nshot a\n").is_err());
    assert!(parse_scenario("t", "@sizes 100000x100000\nshot a\n").is_err());
    assert!(parse_scenario("t", "@sizes 1366x768 1920x1080\nshot a\n").is_ok());
}

#[test]
fn one_bad_scenario_file_does_not_stop_the_others() {
    let dir = std::env::temp_dir().join(format!("qa-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.qa"), "@title A\nshot x\n").unwrap();
    std::fs::write(dir.join("b.qa"), "@bogus 1\nshot x\n").unwrap();
    let (ok, bad) = load_all(std::slice::from_ref(&dir), None).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(ok.len(), 1);
    assert_eq!(bad.len(), 1);
    assert!(
        bad[0].contains("b.qa") && bad[0].contains("@bogus"),
        "{bad:?}"
    );
}

#[test]
fn shipped_scenarios_all_parse_and_fixtures_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (all, bad) = load_all(&[root.join("qa/scenarios")], None).unwrap();
    assert!(bad.is_empty(), "scenario files that do not load: {bad:?}");
    assert!(all.len() >= 7);
    for sc in &all {
        for st in &sc.steps {
            if matches!(
                st.words[0].as_str(),
                "open" | "answer_dialog" | "import_table"
            )
                && !st.words[1].starts_with("~/")
                // Generated on demand (scale_bench --save-project), not shipped.
                && !st.words[1].starts_with("target/")
            {
                let f = root.join(&st.words[1]);
                assert!(f.exists(), "{}: {} missing", sc.file, f.display());
            }
        }
    }
    assert!(!lesson_titles(&root).is_empty());
}

#[test]
fn unknown_step_and_open_quote_are_errors() {
    assert!(parse_scenario("x", "frobnicate\n").is_err());
    assert!(parse_scenario("x", "key \"ctrl+k\n").is_err());
    assert!(parse_scenario("x", "@bogus 1\n").is_err());
    let s = parse_scenario("x", "@env A=b=c\nshot a\n").unwrap();
    assert_eq!(s.env, vec![("A".to_string(), "b=c".to_string())]);
    assert!(parse_scenario("x", "@env nonsense\n").is_err());
    assert!(parse_scenario("x", "@env =x\n").is_err());
}

#[test]
fn layout_flags_clipped_overlap_and_unlabelled() {
    let n = |role: &str, label: &str, r: [f64; 4]| json!({"role": role, "label": label, "rect": r});
    let nodes = vec![
        n("Button", "Fine", [10.0, 10.0, 80.0, 30.0]),
        n("Button", "Off", [1300.0, 10.0, 1400.0, 30.0]),
        n("Button", "A", [200.0, 200.0, 300.0, 230.0]),
        n("Button", "B", [210.0, 205.0, 310.0, 235.0]),
        n("Button", "", [10.0, 100.0, 40.0, 130.0]),
    ];
    let hits = layout_hits(&nodes, (1366.0, 768.0));
    let kinds: Vec<_> = hits.iter().map(|h| h.2.as_str()).collect();
    assert!(kinds.iter().any(|t| t.contains("cut off")), "{kinds:?}");
    assert!(kinds.iter().any(|t| t.contains("overlap")), "{kinds:?}");
    assert!(kinds.iter().any(|t| t.contains("icon-only")), "{kinds:?}");
    assert!(layout_hits(&nodes[..1], (1366.0, 768.0)).is_empty());
}

#[test]
fn log_trouble_finds_panics_only() {
    assert!(log_trouble("all fine\nwarn: slow\n").is_empty());
    assert_eq!(
        log_trouble("thread 'main' panicked at src/x.rs:1:1:\nboom").len(),
        1
    );
}

#[test]
fn home_paths_cannot_leave_the_home_folder() {
    assert!(app_home_path("Documents/KoperCAD/*.pdf").is_ok());
    assert!(app_home_path("../x").is_err());
    assert!(app_home_path("Documents/../../x/y").is_err());
    assert!(app_home_path("/etc/passwd").is_err());
}

#[test]
fn a_program_older_than_the_code_is_flagged() {
    assert!(stale_reason(Some(100), Some(90), Some(80)).is_none());
    assert!(
        stale_reason(Some(100), Some(160), Some(80))
            .unwrap()
            .contains("60 s")
    );
    assert!(
        stale_reason(Some(100), None, Some(130))
            .unwrap()
            .contains("HEAD")
    );
    assert!(stale_reason(None, Some(1), None).is_some());
}

#[test]
fn files_that_do_not_rebuild_the_program_are_not_counted() {
    let dir = std::env::temp_dir().join(format!("kopercad-newest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("tests/x.rs"), "").unwrap();
    std::fs::write(dir.join("README.md"), "").unwrap();
    assert_eq!(newest_source(&dir), 0);
    std::fs::write(dir.join("src/lib.rs"), "").unwrap();
    assert!(newest_source(&dir) > 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn report_header_names_the_program_and_warns() {
    let v = json!({
        "platform": "linux", "sizes": [], "app_info": null,
        "binary": {"path": "/x/target/debug/kopercad", "built": "5 (unix time)",
                   "git_head": "abc1234567", "warning": "the program is old"},
        "summary": {"runs": 0, "passed": 0, "failed": 0, "findings": 0, "blocking": 0},
        "scenarios": [], "findings": [],
    });
    let md = render_report(&v);
    assert!(md.contains("/x/target/debug/kopercad"));
    assert!(md.contains("abc1234567"));
    assert!(md.contains("WARNING: the program is old"));
}

#[test]
fn report_lists_findings_with_steps_and_picture() {
    let v = json!({
        "platform": "linux", "sizes": ["1366x768"], "app_info": null,
        "summary": {"runs": 1, "passed": 0, "failed": 1, "findings": 1, "blocking": 1},
        "scenarios": [{"title": "T", "name": "t", "area": "A", "size": "1366x768",
                       "status": "fail", "findings": ["F-001"], "shots": ["a.png"]}],
        "findings": [{"id": "F-001", "severity": "S3", "kind": "layout", "area": "A",
                      "title": "cut off", "scenario": "t", "size": "1366x768",
                      "steps": ["click_text X"], "expected": "e", "saw": "s",
                      "screenshot": "a.png"}],
    });
    let md = render_report(&v);
    assert!(md.contains("F-001 S3 cut off"));
    assert!(md.contains("1. `click_text X`"));
    assert!(md.contains("![F-001](a.png)"));
    let sum = render_summary(&v);
    assert!(sum.contains("QA gate: FAIL"));
    assert!(sum.contains("| t | FAIL F-001 |"));
    assert!(sum.contains("- F-001 S3 (A, 1366x768): cut off"));
}

/// A scenario that names a retired or missing lesson cannot pass, so say so in CI instead of on the
/// nightly run: a lesson walk's `@title` ends in `(lesson-id)`, and a walk opens a lesson by typing
/// or clicking its title.
#[test]
fn shipped_scenarios_name_live_lessons() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut live_ids = std::collections::BTreeSet::new();
    let mut retired_ids = std::collections::BTreeSet::new();
    let mut retired_titles = std::collections::BTreeSet::new();
    for e in std::fs::read_dir(root.join("assets/lessons")).unwrap() {
        let Ok(text) = std::fs::read_to_string(e.unwrap().path().join("lesson.toml")) else {
            continue;
        };
        // Lesson fields come before the first table, step fields after it.
        let head = text.split("\n[").next().unwrap_or("");
        let field = |key: &str| {
            head.lines().find_map(|l| {
                let rest = l.strip_prefix(key)?.trim_start().strip_prefix('=')?;
                Some(rest.trim().trim_matches('"').to_owned())
            })
        };
        let Some(id) = field("id") else { continue };
        if field("status").as_deref() == Some("retired") {
            retired_titles.extend(field("title"));
            retired_ids.insert(id);
        } else {
            live_ids.insert(id);
        }
    }
    assert!(!live_ids.is_empty() && !retired_ids.is_empty());

    let (all, _) = load_all(&[root.join("qa/scenarios")], None).unwrap();
    let mut wrong = Vec::new();
    for sc in &all {
        if sc.title.starts_with("Lesson walk by real input") {
            let id = sc
                .title
                .rsplit_once('(')
                .and_then(|(_, rest)| rest.split_once(')'))
                .map(|(id, _)| id);
            // Titles also carry other notes in brackets; only a lesson id is all
            // lower case, digits and hyphens.
            if let Some(id) = id.filter(|id| {
                id.contains('-')
                    && id
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            }) && !live_ids.contains(id)
            {
                wrong.push(format!("{}: lesson `{id}` is retired or missing", sc.file));
            }
        }
        for st in &sc.steps {
            if !st.words.iter().any(|w| w == "text" || w == "click_text") {
                continue;
            }
            for w in &st.words {
                if retired_titles.contains(w) {
                    wrong.push(format!("{}: opens the retired lesson \"{w}\"", sc.file));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_record_decides_over_the_times() {
    let late = Some("the program is older than the HEAD commit by 5 s".to_owned());
    assert_eq!(judge(Some(true), late.clone()), None);
    assert_eq!(judge(None, late.clone()), late);
    assert_eq!(judge(None, None), None);
    // Other content is stale even when the times look fine, in the words the review gate looks for.
    let other = judge(Some(false), None).unwrap();
    assert!(other.contains("the program is older than"), "{other}");
}

/// scripts/build-inputs.sh in a scratch repository: the same content passes before and after a commit,
/// one changed line is caught, and a program nobody recorded is not vouched for.
#[cfg(unix)]
#[test]
fn a_build_record_follows_the_content_not_the_clock() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sh = |cmd: &str| {
        let out = std::process::Command::new("bash")
            .args(["-ec", cmd])
            .current_dir(root)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::create_dir_all(root.join("qa/scenarios")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/build-inputs.sh"),
        root.join("scripts/build-inputs.sh"),
    )
    .unwrap();
    std::fs::write(root.join(".gitignore"), "program*\n").unwrap();
    std::fs::write(root.join("src/a.rs"), "one\ntwo\n").unwrap();
    std::fs::write(root.join("program"), "built").unwrap();
    sh("git init -q && git add -A && git commit -qm base");
    let program = root.join("program");
    assert_eq!(recorded(root, &program), None, "nothing recorded yet");

    // Built from an uncommitted change, committed afterwards.
    std::fs::write(root.join("src/a.rs"), "one\ntwo changed\n").unwrap();
    std::fs::write(root.join("src/new.rs"), "new file\n").unwrap();
    sh(
        "printf '%s\\n%s\\n' \"$(bash scripts/build-inputs.sh hash)\" \"$(sha256sum < program | cut -d' ' -f1)\" > program.inputs",
    );
    assert_eq!(recorded(root, &program), Some(true));
    sh("git add -A && git commit -qm later");
    assert_eq!(recorded(root, &program), Some(true));
    assert_eq!(
        sh("bash scripts/build-inputs.sh head"),
        sh("bash scripts/build-inputs.sh hash")
    );
    // A scenario is not part of the program.
    std::fs::write(root.join("qa/scenarios/x.qa"), "shot x\n").unwrap();
    assert_eq!(recorded(root, &program), Some(true));

    // One changed line, committed or not.
    std::fs::write(root.join("src/a.rs"), "one\ntwo CHANGED\n").unwrap();
    assert_eq!(recorded(root, &program), Some(false));
    sh("git commit -qam other");
    assert_eq!(recorded(root, &program), Some(false));

    // A program rebuilt without recording: the old record says nothing about it.
    std::fs::write(&program, "built again").unwrap();
    assert_eq!(recorded(root, &program), None);
}
