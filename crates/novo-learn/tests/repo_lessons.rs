//! Every lesson in `assets/lessons` must parse and resolve its files. This
//! is the part of the lint that needs no running application, so a content
//! pull request fails here, in plain `cargo test`, when it breaks the
//! format. The checks that need this build's commands and anchors run in
//! `novo-app` (docs/design/learning-modules.md §7).

use std::path::PathBuf;

use novo_core::Project;
use novo_learn::catalog::{self, Catalog, ProjectRef};

fn lessons_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons")
}

fn catalog() -> (Catalog, catalog::Files) {
    let (files, notes) = catalog::read_dir(&lessons_dir()).expect("assets/lessons is readable");
    assert!(notes.is_empty(), "files skipped: {notes:?}");
    (Catalog::from_files(&files), files)
}

#[test]
fn tracks_and_glossary_parse() {
    let (catalog, _) = catalog();
    assert!(catalog.notes.is_empty(), "{:?}", catalog.notes);
    let tracks: Vec<_> = catalog.tracks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        tracks,
        [
            "start",
            "circuits",
            "terminals",
            "outputs",
            "cabinet",
            "data",
            "machines",
            "fault-finding",
            "aluminium",
            "koper",
            "installation"
        ]
    );
    assert!(catalog.glossary.contains_key("pin"));
}

#[test]
fn every_lesson_parses_and_names_files_that_exist() {
    let (catalog, files) = catalog();
    let rejected: Vec<_> = catalog
        .rejected
        .iter()
        .map(|(path, e)| format!("{path}: {e}"))
        .collect();
    assert!(rejected.is_empty(), "{rejected:#?}");
    for entry in &catalog.entries {
        let id = &entry.lesson.id;
        assert!(
            catalog.tracks.iter().any(|t| t.id == entry.lesson.track),
            "{id}: track `{}` is not in tracks.toml",
            entry.lesson.track
        );
        let project = entry.project.as_ref().unwrap_or_else(|| {
            panic!(
                "{id}: project `{}` is not among the files",
                entry.lesson.project
            )
        });
        // A core JSON format bump would break every lesson at once; this
        // names the file and the fix (assets/lessons/README.md).
        let mut sample = Vec::new();
        if let ProjectRef::File(path) = project {
            sample.push(path.as_str());
        }
        sample.extend(entry.finished.as_deref());
        for path in sample {
            Project::from_json(&files[path]).unwrap_or_else(|e| {
                panic!(
                    "{id}: {path} does not load ({e}); regenerate it, see assets/lessons/README.md"
                )
            });
        }
    }
}

#[test]
fn paths_teach_prerequisites_first_and_cover_every_lesson() {
    let (catalog, _) = catalog();
    let notes = novo_learn::lint::path_notes(&catalog);
    assert!(notes.is_empty(), "{notes:#?}");
}

#[test]
fn every_ui_key_the_program_asks_for_has_words() {
    use novo_learn::lesson::Lang;
    let text = std::fs::read_to_string(lessons_dir().join("ui.toml")).unwrap();
    let ui = novo_learn::UiStrings::parse(&text).expect("ui.toml parses");
    // A missing key would show on screen as the key itself ("learn_menu").
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../novo-app/src");
    let mut missing = Vec::new();
    let mut seen = 0;
    let mut stack = vec![src];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !path.to_string_lossy().contains("_tests")
            {
                let code = std::fs::read_to_string(&path).unwrap();
                for call in ["say(\"", "say_with(\""] {
                    for part in code.split(call).skip(1) {
                        let key: String = part
                            .chars()
                            .take_while(|c| {
                                c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_'
                            })
                            .collect();
                        if part[key.len()..].starts_with('"') {
                            seen += 1;
                            if ui.get(&key, Lang::En) == key {
                                missing.push(format!("{}: {key}", path.display()));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(seen > 20, "the scan found the program's keys ({seen})");
    assert!(missing.is_empty(), "ui keys without words: {missing:#?}");
    assert_eq!(ui.get("learn_menu", Lang::En), "Learn…");
}

/// The scorecard ratchet (docs/learning/PIPELINE.md): no lesson may get worse than its own
/// `assets/lessons/<id>/baseline.txt`, and a new lesson must have one. Improve a
/// lesson, then run `kopercad-cli lesson baseline --update` to keep the better state.
#[test]
fn the_lesson_scorecard_is_not_worse_than_the_baseline() {
    let (catalog, _) = catalog();
    let claims = novo_learn::scorecard::Claims::from_dir(&lessons_dir()).expect("claims.toml");
    let rows = novo_learn::scorecard::scorecard(&catalog, &claims);
    let baseline = novo_learn::scorecard::read_baseline(&lessons_dir());
    let worse = novo_learn::scorecard::regressions(&baseline, &rows);
    assert!(worse.is_empty(), "{worse:#?}");
}

#[test]
fn a_retired_lesson_names_its_replacement_and_is_never_listed() {
    let (catalog, _) = catalog();
    for e in catalog
        .entries
        .iter()
        .filter(|e| e.lesson.status == novo_learn::Status::Retired)
    {
        let by = e.lesson.replaced_by.as_deref().expect("replaced_by");
        assert!(catalog.get(by).is_some(), "{} -> {by}", e.lesson.id);
        assert!(catalog.visible(true).all(|v| v.lesson.id != e.lesson.id));
    }
}

/// Each `assets/lessons/<id>/claims.toml` names only lessons that exist and tests that exist
/// (`<path from the repository root>::<test function>`).
#[test]
fn every_claims_entry_names_a_real_lesson_and_a_real_test() {
    let (catalog, _) = catalog();
    let claims = novo_learn::scorecard::Claims::from_dir(&lessons_dir()).expect("claims.toml");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut problems = Vec::new();
    for (id, tests) in &claims.tests {
        if catalog.get(id).is_none() {
            problems.push(format!("{id}: no such lesson"));
        }
        if tests.is_empty() {
            problems.push(format!("{id}: lists no test"));
        }
        for t in tests {
            let Some((file, name)) = t.split_once("::") else {
                problems.push(format!("{id}: `{t}` is not <file>::<test>"));
                continue;
            };
            match std::fs::read_to_string(root.join(file)) {
                Err(_) => problems.push(format!("{id}: no file {file}")),
                Ok(text) => {
                    if !text.contains(&format!("fn {name}(")) {
                        problems.push(format!("{id}: no test `{name}` in {file}"));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Everything about one lesson lives in its own folder (docs/learning/PIPELINE.md, "Files a
/// lesson owns"). A shared list that every lesson PR appends to makes every open lesson PR
/// conflict with every merge, so the old lists must not come back.
#[test]
fn no_shared_list_names_lessons_one_by_one() {
    for gone in [
        "claims.toml",
        "baseline.txt",
        "quality-baseline.txt",
        "paths.toml",
        "programmes.toml",
    ] {
        assert!(
            !lessons_dir().join(gone).exists(),
            "assets/lessons/{gone} is a shared per-lesson list: put the entry in the lesson's own folder (see docs/learning/PIPELINE.md)"
        );
    }
}

/// Every lesson has its own baseline row, so a new lesson cannot skip the ratchet, and a
/// lesson's own files name that lesson.
#[test]
fn every_lesson_has_its_own_baseline_and_only_its_own_rows() {
    let (catalog, _) = catalog();
    for e in &catalog.entries {
        let own = lessons_dir().join(&e.lesson.id).join("baseline.txt");
        let text = std::fs::read_to_string(&own).unwrap_or_else(|_| {
            panic!(
                "{}: no baseline.txt: run `kopercad-cli lesson baseline --update`",
                e.lesson.id
            )
        });
        for line in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            assert_eq!(
                line.split_whitespace().next(),
                Some(e.lesson.id.as_str()),
                "{}: a row of another lesson",
                e.lesson.id
            );
        }
        let allow = lessons_dir().join(&e.lesson.id).join("quality-allow.txt");
        if let Ok(text) = std::fs::read_to_string(allow) {
            for key in novo_learn::quality::parse_baseline(&text) {
                assert_eq!(
                    novo_learn::quality::key_lesson(&key),
                    e.lesson.id,
                    "{}: quality-allow.txt allows `{key}` of another lesson",
                    e.lesson.id
                );
            }
        }
    }
}

/// The catalog notes (unknown path or programme, a capstone named twice...) are empty.
#[test]
fn the_shipped_catalog_has_no_notes() {
    let (catalog, _) = catalog();
    assert!(catalog.notes.is_empty(), "{:#?}", catalog.notes);
}

#[test]
fn the_level_rows_of_the_progress_page_add_up_to_the_lessons() {
    let (catalog, _) = catalog();
    let progress = novo_learn::Progress::default();
    for drafts in [false, true] {
        let rows = catalog.level_rows(&progress, drafts);
        let in_rows: usize = rows.iter().map(|(_, lessons)| lessons.len()).sum();
        // The total above the rows is the sum over the topics.
        let in_topics: usize = catalog
            .tracks
            .iter()
            .map(|t| catalog.track_summary(&progress, &t.id, drafts).total)
            .sum();
        assert_eq!(in_rows, in_topics, "drafts: {drafts}");
        assert_eq!(in_rows, catalog.visible(drafts).count(), "drafts: {drafts}");
        // A capstone and a self-check count in their level, not outside it.
        for (programme, lessons) in &rows {
            if let Some(p) = programme {
                let own = p.capstone.iter().chain(&p.selfcheck).count();
                assert!(lessons.len() >= own, "{}", p.id);
            }
        }
        let placed: std::collections::BTreeSet<&str> = catalog
            .programmes
            .iter()
            .flat_map(|p| {
                let courses = p
                    .courses
                    .iter()
                    .filter_map(|c| c.path.as_deref())
                    .filter_map(|id| catalog.paths.iter().find(|path| path.id == id))
                    .flat_map(|path| &path.lessons);
                courses.chain(&p.capstone).chain(&p.selfcheck)
            })
            .map(String::as_str)
            .collect();
        let outside = catalog
            .visible(drafts)
            .filter(|e| !placed.contains(e.lesson.id.as_str()))
            .count();
        let shown = rows
            .iter()
            .find(|(p, _)| p.is_none())
            .map_or(0, |(_, lessons)| lessons.len());
        assert_eq!(shown, outside, "drafts: {drafts}");
    }
}

#[test]
fn a_level_certificate_asks_for_the_capstone_and_self_checks_and_no_drafts() {
    let (catalog, _) = catalog();
    for p in &catalog.programmes {
        let lessons = catalog.level_lessons(p);
        for id in p.capstone.iter().chain(&p.selfcheck) {
            let draft = catalog.visible(false).all(|e| &e.lesson.id != id);
            assert!(draft || lessons.iter().any(|e| &e.lesson.id == id), "{id}");
        }
        let ids: std::collections::BTreeSet<_> = lessons.iter().map(|e| &e.lesson.id).collect();
        assert_eq!(ids.len(), lessons.len(), "{}: a lesson twice", p.id);
    }
}
