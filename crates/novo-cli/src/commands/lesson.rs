//! `kopercad-cli lesson list | scorecard | queue | baseline | new | retire | drift`
//! (docs/learning/PIPELINE.md).
use std::io::Write;
use std::path::Path;

use novo_learn::catalog::{self, Catalog, ProjectRef};
use novo_learn::scorecard;

use crate::cli::Lesson;
use crate::{Failure, exit};

fn write_error(e: std::io::Error) -> Failure {
    Failure::new(exit::WRITE, format!("cannot write output: {e}"))
}

fn claims(dir: &Path) -> Result<scorecard::Claims, Failure> {
    scorecard::Claims::from_dir(dir)
        .map_err(|e| Failure::new(exit::PROBLEMS, format!("claims.toml: {e}")))
}

fn load(dir: &Path) -> Result<Catalog, Failure> {
    let (files, notes) = catalog::read_dir(dir).map_err(|e| {
        Failure::new(
            exit::USAGE,
            format!("cannot read lessons in {}: {e}", dir.display()),
        )
    })?;
    if let Some(n) = notes.first() {
        return Err(Failure::new(exit::PROBLEMS, format!("skipped: {n}")));
    }
    let cat = Catalog::from_files(&files);
    if let Some((path, e)) = cat.rejected.first() {
        return Err(Failure::new(exit::PROBLEMS, format!("{path}: {e}")));
    }
    Ok(cat)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub(crate) fn run(command: Lesson, out: &mut dyn Write) -> Result<i32, Failure> {
    match command {
        Lesson::List { dir } => {
            let rows = scorecard::scorecard(&load(&dir)?, &claims(&dir)?);
            for r in rows {
                writeln!(
                    out,
                    "{:<30} {:<8} {:>3} steps  grade {:>3}",
                    r.id,
                    format!("{:?}", r.status).to_lowercase(),
                    r.steps,
                    r.grade()
                )
                .map_err(write_error)?;
            }
            Ok(exit::OK)
        }
        Lesson::Scorecard { dir, output } => {
            let text = scorecard::markdown(&scorecard::scorecard(&load(&dir)?, &claims(&dir)?));
            match output {
                Some(path) => std::fs::write(&path, text).map_err(|e| {
                    Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
                })?,
                None => write!(out, "{text}").map_err(write_error)?,
            }
            Ok(exit::OK)
        }
        Lesson::Queue { dir } => {
            for (i, (id, grade, gaps)) in
                scorecard::rewrite_queue(&scorecard::scorecard(&load(&dir)?, &claims(&dir)?))
                    .iter()
                    .enumerate()
            {
                writeln!(
                    out,
                    "{:>3}. {id:<30} {grade:>3}  {}",
                    i + 1,
                    gaps.join(", ")
                )
                .map_err(write_error)?;
            }
            Ok(exit::OK)
        }
        Lesson::Baseline { dir, update } => {
            let rows = scorecard::scorecard(&load(&dir)?, &claims(&dir)?);
            let path = dir.join("baseline.txt");
            if update {
                std::fs::write(&path, scorecard::baseline_text(&rows)).map_err(|e| {
                    Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
                })?;
                writeln!(out, "wrote {}", path.display()).map_err(write_error)?;
                return Ok(exit::OK);
            }
            let old = std::fs::read_to_string(&path).unwrap_or_default();
            let worse = scorecard::regressions(&old, &rows);
            for line in &worse {
                writeln!(out, "worse: {line}").map_err(write_error)?;
            }
            if worse.is_empty() {
                writeln!(out, "no lesson is worse than the baseline").map_err(write_error)?;
                Ok(exit::OK)
            } else {
                Ok(exit::PROBLEMS)
            }
        }
        Lesson::New {
            id,
            track,
            example,
            dir,
        } => {
            if !valid_id(&id) {
                return Err(Failure::new(
                    exit::USAGE,
                    "the id uses lowercase letters, digits and hyphens",
                ));
            }
            let folder = dir.join(&id);
            if folder.exists() {
                return Err(Failure::new(
                    exit::USAGE,
                    format!("{} exists; nothing was written", folder.display()),
                ));
            }
            std::fs::create_dir_all(&folder).map_err(|e| {
                Failure::new(
                    exit::WRITE,
                    format!("cannot make {}: {e}", folder.display()),
                )
            })?;
            let toml = skeleton(&id, &track, &example);
            std::fs::write(folder.join("lesson.toml"), toml)
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write lesson.toml: {e}")))?;
            writeln!(
                out,
                "wrote {}/lesson.toml (status draft). Next: fill the steps, run `kopercad-cli lesson scorecard`, then `cargo test -p novo-app every_shipped_lesson_replays`",
                folder.display()
            )
            .map_err(write_error)?;
            Ok(exit::OK)
        }
        Lesson::Qa {
            id,
            number,
            dir,
            out: scenarios,
        } => {
            let cat = load(&dir)?;
            let lesson = cat
                .get(&id)
                .ok_or_else(|| Failure::new(exit::USAGE, format!("no lesson \"{id}\"")))?;
            let taken = std::fs::read_dir(&scenarios)
                .map(|d| {
                    d.flatten().any(|e| {
                        let name = e.file_name().to_string_lossy().into_owned();
                        let head = name.split('-').next().unwrap_or("");
                        head.trim_end_matches(|c: char| c.is_ascii_lowercase())
                            == number.to_string()
                            && !name.ends_with(&format!("-lesson-{id}.qa"))
                    })
                })
                .unwrap_or(false);
            if taken {
                return Err(Failure::new(
                    exit::USAGE,
                    format!("scenario number {number} is used by another scenario"),
                ));
            }
            let walk = super::lesson_qa::walk(
                &lesson.lesson,
                novo_symbols::Library::shared(novo_symbols::Pack::Iec),
            );
            let path = scenarios.join(format!("{number}-lesson-{id}.qa"));
            std::fs::write(&path, &walk.text).map_err(|e| {
                Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
            })?;
            writeln!(
                out,
                "wrote {}: {} of {} steps by real input",
                path.display(),
                walk.real,
                lesson.lesson.steps.len()
            )
            .map_err(write_error)?;
            for g in &walk.gaps {
                writeln!(out, "  not by real input: {g}").map_err(write_error)?;
            }
            Ok(exit::OK)
        }
        Lesson::Drift { id, dir } => drift(id.as_deref(), &dir, out),
        Lesson::Retire {
            id,
            by,
            reason,
            dir,
        } => {
            let cat = load(&dir)?;
            if cat.get(&by).is_none() {
                return Err(Failure::new(
                    exit::USAGE,
                    format!("no lesson \"{by}\" to replace it"),
                ));
            }
            if cat.get(&id).is_none() {
                return Err(Failure::new(exit::USAGE, format!("no lesson \"{id}\"")));
            }
            let path = dir.join(&id).join("lesson.toml");
            let text = std::fs::read_to_string(&path).map_err(|e| {
                Failure::new(exit::USAGE, format!("cannot read {}: {e}", path.display()))
            })?;
            let new = retire_text(&text, &by, &reason)
                .ok_or_else(|| Failure::new(exit::PROBLEMS, "no `status = ...` line found"))?;
            std::fs::write(&path, new).map_err(|e| {
                Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
            })?;
            writeln!(
                out,
                "{id} is retired, replaced by {by}. Run `lesson baseline --update`."
            )
            .map_err(write_error)?;
            Ok(exit::OK)
        }
    }
}

/// The project a lesson opens, built without the app.
fn base_project(
    reference: &ProjectRef,
    files: &catalog::Files,
) -> Result<novo_core::Project, String> {
    use novo_core::{Document, Project};
    let from_spec = |id: &str| -> Result<Project, String> {
        let spec = novo_examples::registry()
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("no shipped example `{id}`"))?;
        let mut doc = Document::new(Project::new(""));
        (spec.build)(&mut doc)?;
        Ok(doc.project().clone())
    };
    match reference {
        ProjectRef::Example => from_spec("motor-starter"),
        ProjectRef::Gallery(id) => from_spec(id),
        ProjectRef::Blank => Ok(Project::new("")),
        ProjectRef::File(path) => {
            let text = files
                .get(path)
                .ok_or_else(|| format!("{path} is missing"))?;
            Project::from_json(text).map_err(|e| format!("{path}: {e}"))
        }
    }
}

fn drift(id: Option<&str>, dir: &Path, out: &mut dyn Write) -> Result<i32, Failure> {
    let (files, _) = catalog::read_dir(dir).map_err(|e| {
        Failure::new(
            exit::USAGE,
            format!("cannot read lessons in {}: {e}", dir.display()),
        )
    })?;
    let cat = load(dir)?;
    let entries: Vec<_> = match id {
        Some(id) => vec![
            cat.get(id)
                .ok_or_else(|| Failure::new(exit::USAGE, format!("no lesson \"{id}\"")))?,
        ],
        None => cat.entries.iter().collect(),
    };
    let mut cache: std::collections::BTreeMap<String, Result<novo_core::Project, String>> =
        Default::default();
    let mut found = 0;
    for entry in entries {
        let Some(reference) = &entry.project else {
            writeln!(out, "{}: its sample project is missing", entry.lesson.id)
                .map_err(write_error)?;
            found += 1;
            continue;
        };
        let key = format!("{reference:?}");
        let project = cache
            .entry(key)
            .or_insert_with(|| base_project(reference, &files));
        let project = match project {
            Ok(p) => p,
            Err(e) => {
                writeln!(out, "{}: cannot build its project: {e}", entry.lesson.id)
                    .map_err(write_error)?;
                found += 1;
                continue;
            }
        };
        let source = match reference {
            ProjectRef::Gallery(id) => format!("example `{id}`"),
            ProjectRef::Example => "example `motor-starter`".to_owned(),
            ProjectRef::Blank => "a blank project".to_owned(),
            ProjectRef::File(path) => format!("`{path}`"),
        };
        for d in novo_learn::drift::drift(&entry.lesson, project) {
            writeln!(out, "{} (in {source})", d.sentence(&entry.lesson.id)).map_err(write_error)?;
            found += 1;
        }
    }
    if found == 0 {
        writeln!(out, "no lesson names anything its project lacks").map_err(write_error)?;
        Ok(exit::OK)
    } else {
        Ok(exit::PROBLEMS)
    }
}

fn skeleton(id: &str, track: &str, example: &str) -> String {
    format!(
        r#"format = 1
id = "{id}"
version = 1
status = "draft"
title = "TODO title"
title_nl = "TODO titel"
summary = "TODO one line: what the learner can do afterwards."
summary_nl = "TODO"
track = "{track}"
order = 100
level = "beginner"
minutes = 10
topics = []
needs = []
next = []
# A spec-built example is rebuilt from its recipe, so the lesson never keeps old wiring or layout.
project = "@example:{example}"
finished = "finished.json"

[[step]]
id = "intro"
title = "TODO what you will do"
title_nl = "TODO"
text = "TODO why this matters, two sentences at most."
text_nl = "TODO"
pause = true

[[step]]
id = "act"
title = "TODO one action"
title_nl = "TODO"
text = "TODO."
text_nl = "TODO"
how = ["TODO press {{key:tool.place}} ..."]
how_nl = ["TODO"]
hints = ["TODO a nudge", "TODO the answer"]
hints_nl = ["TODO", "TODO"]
expect = {{ command = "tool.place" }}
solve = []

[[step]]
id = "done"
title = "TODO what you can do now"
title_nl = "TODO"
text = "TODO."
text_nl = "TODO"
pause = true
"#
    )
}

/// Rewrites `status = ...` to retired and adds the two lines after it.
fn retire_text(text: &str, by: &str, reason: &str) -> Option<String> {
    let mut out = String::new();
    let mut done = false;
    let reason = reason.replace('\\', "\\\\").replace('"', "\\\"");
    for line in text.lines() {
        if !done && line.trim_start().starts_with("status") && line.contains('=') {
            out.push_str("status = \"retired\"\n");
            out.push_str(&format!(
                "replaced_by = \"{by}\"\nretired_reason = \"{reason}\"\n"
            ));
            done = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    done.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retiring_rewrites_the_status_line_once() {
        let t = "id = \"a\"\nstatus = \"early\"   # GAP\ntitle = \"x\"\n";
        let r = retire_text(t, "b", "old \"wiring\"").unwrap();
        assert!(r.contains("status = \"retired\"\nreplaced_by = \"b\"\n"));
        assert!(r.contains("retired_reason = \"old \\\"wiring\\\"\""));
        assert!(!r.contains("early"));
    }

    #[test]
    fn drift_names_the_step_and_the_device_that_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("gone-device");
        std::fs::create_dir_all(&folder).unwrap();
        let mut text = skeleton("gone-device", "start", "motor-starter");
        text = text.replace(
            "solve = []",
            "solve = [ { rename = { target = \"-K77\", to = \"-K78\" } } ]",
        );
        std::fs::write(folder.join("lesson.toml"), text).unwrap();
        std::fs::write(
            dir.path().join("tracks.toml"),
            "[[track]]\nid = \"start\"\ntitle = \"Start\"\nsummary = \"S\"\n",
        )
        .unwrap();
        let mut out = Vec::new();
        let Ok(code) = drift(Some("gone-device"), dir.path(), &mut out) else {
            panic!("drift failed");
        };
        let text = String::from_utf8(out).unwrap();
        assert_eq!(code, exit::PROBLEMS, "{text}");
        assert!(
            text.contains("step `act`") && text.contains("`-K77`"),
            "{text}"
        );
        assert!(text.contains("motor-starter"), "{text}");
    }

    #[test]
    fn no_shipped_lesson_names_a_device_or_page_its_project_lacks() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
        let mut out = Vec::new();
        let Ok(code) = drift(None, &dir, &mut out) else {
            panic!("drift failed");
        };
        assert_eq!(code, exit::OK, "{}", String::from_utf8_lossy(&out));
    }

    #[test]
    fn the_skeleton_is_a_draft_lesson_that_parses() {
        let mut files = catalog::Files::new();
        files.insert(
            "x/lesson.toml".into(),
            skeleton("x", "start", "motor-starter"),
        );
        let cat = Catalog::from_files(&files);
        assert!(cat.rejected.is_empty(), "{:?}", cat.rejected);
    }
}
