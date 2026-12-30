//! `kopercad-cli lesson list | scorecard | queue | baseline | lint | steps | preview | new | retire | drift`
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
            if update {
                let n = scorecard::write_baseline(&dir, &rows).map_err(|e| {
                    Failure::new(
                        exit::WRITE,
                        format!("cannot write the baselines in {}: {e}", dir.display()),
                    )
                })?;
                writeln!(
                    out,
                    "wrote {n} lesson baseline.txt files in {}",
                    dir.display()
                )
                .map_err(write_error)?;
                return Ok(exit::OK);
            }
            let old = scorecard::read_baseline(&dir);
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
        Lesson::Lint {
            dir,
            registry,
            warnings,
        } => lint(&dir, registry.as_deref(), warnings, out),
        Lesson::Quality {
            dir,
            strict,
            update,
            lesson,
        } => quality(&dir, strict, update, lesson.as_deref(), out),
        Lesson::Steps { id, dir } => {
            let cat = load(&dir)?;
            let entry = cat
                .get(&id)
                .ok_or_else(|| Failure::new(exit::USAGE, format!("no lesson \"{id}\"")))?;
            for line in step_lines(&entry.lesson) {
                writeln!(out, "{line}").map_err(write_error)?;
            }
            Ok(exit::OK)
        }
        Lesson::Preview {
            id,
            dir,
            app,
            dry_run,
        } => {
            let cat = load(&dir)?;
            if cat.get(&id).is_none() {
                return Err(Failure::new(exit::USAGE, format!("no lesson \"{id}\"")));
            }
            let dir = std::path::absolute(&dir).unwrap_or(dir);
            let app = app.unwrap_or_else(default_app);
            let mut command = preview_command(&app, &dir, &id);
            if dry_run {
                writeln!(
                    out,
                    "KOPERCAD_LESSONS={} {} --lesson {id}",
                    dir.display(),
                    app.display()
                )
                .map_err(write_error)?;
                return Ok(exit::OK);
            }
            let status = command.status().map_err(|e| {
                Failure::new(
                    exit::USAGE,
                    format!(
                        "cannot start {}: {e} (build it with `cargo build -p novo-app`, or pass --app)",
                        app.display()
                    ),
                )
            })?;
            Ok(if status.success() {
                exit::OK
            } else {
                exit::PROBLEMS
            })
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
            for g in &walk.unwalked {
                writeln!(out, "  HOW LINE NOT WALKED: {g}").map_err(write_error)?;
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
        let tight = id == novo_examples::gallery::TIGHT_DOOR_ID;
        let id = if tight { "motor-starter" } else { id };
        let spec = novo_examples::registry()
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("no shipped example `{id}`"))?;
        let mut doc = Document::new(Project::new(""));
        (spec.build)(&mut doc)?;
        if tight {
            novo_examples::gallery::crowd_the_door(&mut doc).map_err(|e| format!("{e:?}"))?;
        }
        Ok(doc.project().clone())
    };
    match reference {
        ProjectRef::Example => from_spec("motor-starter"),
        ProjectRef::Gallery(id) if id == "roller-door-terminals" => {
            let mut project = from_spec("roller-door")?;
            novo_examples::terminal_sample::add_to(&mut project).map_err(|e| e.to_string())?;
            Ok(project)
        }
        ProjectRef::Gallery(id) => from_spec(id),
        // The app opens a blank lesson on one empty page named "1".
        ProjectRef::Blank => {
            let mut doc = Document::new(Project::new(""));
            doc.transact("blank page", |tx| tx.add_page("1"))
                .map_err(|e| format!("{e:?}"))?;
            Ok(doc.project().clone())
        }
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

/// The example `id` of the add-on whose lessons are in `dir` (`pack/data/lessons` beside
/// `pack/data/examples`).
fn kit_example(dir: &Path, id: &str) -> Result<novo_core::Project, String> {
    let spec = dir.join("../examples").join(id);
    let spec = novo_examples::spec::Spec::load(&spec).map_err(|e| e.to_string())?;
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
    Ok(doc.project().clone())
}

/// Stack of each thread that builds a shipped example: the usual size of a main thread.
const BUILD_STACK: usize = 8 * 1024 * 1024;

/// The quality checks of every lesson in `dir` against the ratchet file.
fn quality(
    dir: &Path,
    strict: bool,
    update: bool,
    only: Option<&str>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let cat = load(dir)?;
    let (mut files, _) = catalog::read_dir(dir).map_err(|e| {
        Failure::new(
            exit::USAGE,
            format!("cannot read lessons in {}: {e}", dir.display()),
        )
    })?;
    // The shipped examples lessons start from, built from their specs, so the checks read what is
    // drawn (a push button holds, an emergency stop is clicked). Many lessons share an example,
    // so each is built once, side by side.
    let ids: std::collections::BTreeSet<&String> = cat
        .entries
        .iter()
        .filter_map(|e| match &e.project {
            Some(ProjectRef::Gallery(id)) => Some(id),
            _ => None,
        })
        .collect();
    let built: Vec<(String, String)> = std::thread::scope(|scope| {
        let running: Vec<_> = ids
            .iter()
            .map(|&id| {
                let files = &files;
                // Building a shipped example recurses deeper than the 2 MiB a new thread gets
                // by default, so give it what the main thread has.
                let build = move || {
                    let project = base_project(&ProjectRef::Gallery(id.clone()), files)
                        .or_else(|_| kit_example(dir, id))
                        .ok()?;
                    Some((format!("@example:{id}"), project.to_json()))
                };
                std::thread::Builder::new()
                    .stack_size(BUILD_STACK)
                    .spawn_scoped(scope, build)
                    .expect("start a thread to build an example")
            })
            .collect();
        running
            .into_iter()
            .filter_map(|t| t.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    files.extend(built);
    let example = example_project();
    let mut found = novo_learn::quality::quality(&cat, &files, example.as_ref());
    if let Some(id) = only {
        found.retain(|f| f.lesson == id);
    }
    if update {
        let mut keys: Vec<String> = found.iter().map(novo_learn::quality::key).collect();
        keys.sort();
        keys.dedup();
        novo_learn::quality::write_baseline_dir(dir, &keys, only).map_err(|e| {
            Failure::new(
                exit::WRITE,
                format!("cannot write in {}: {e}", dir.display()),
            )
        })?;
        writeln!(
            out,
            "wrote the quality-allow.txt files in {}",
            dir.display()
        )
        .map_err(write_error)?;
        return Ok(exit::OK);
    }
    let allowed = if strict {
        Default::default()
    } else {
        novo_learn::quality::parse_baseline(&novo_learn::quality::read_baseline_dir(dir))
    };
    let mut bad = 0;
    for f in &found {
        // A warning is printed and never fails the check.
        let new = f.severity == novo_learn::Severity::Error
            && !allowed.contains(&novo_learn::quality::key(f));
        bad += usize::from(new);
        writeln!(out, "{}{f}", if new { "" } else { "(allowed) " }).map_err(write_error)?;
    }
    writeln!(out, "{} findings, {bad} not allowed", found.len()).map_err(write_error)?;
    Ok(if bad == 0 { exit::OK } else { exit::PROBLEMS })
}

/// The lint of every lesson in `dir`, as the app's own test runs it, with the registry the app
/// exported to a file so no window or GPU is needed.
fn lint(
    dir: &Path,
    registry: Option<&Path>,
    warnings: bool,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let (files, notes) = catalog::read_dir(dir).map_err(|e| {
        Failure::new(
            exit::USAGE,
            format!("cannot read lessons in {}: {e}", dir.display()),
        )
    })?;
    let registry_path = registry.map_or_else(|| dir.join("registry.json"), Path::to_path_buf);
    let text = std::fs::read_to_string(&registry_path).map_err(|e| {
        Failure::new(
            exit::USAGE,
            format!(
                "cannot read the registry {}: {e}. Write it with `UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app the_lesson_registry_file_is_current` or `kopercad --dump-lesson-registry <file>`",
                registry_path.display()
            ),
        )
    })?;
    let registry = novo_learn::Registry::from_json(&text).map_err(|e| {
        Failure::new(
            exit::USAGE,
            format!("{} is not a registry: {e}", registry_path.display()),
        )
    })?;
    let cat = Catalog::from_files(&files);
    let example = example_project();
    let mut report = novo_learn::lint(&cat, &files, &registry, example.as_ref());
    for note in notes {
        report.findings.push(novo_learn::Finding {
            severity: novo_learn::Severity::Error,
            lesson: "catalog".into(),
            step: None,
            message: format!("skipped: {note}"),
        });
    }
    let errors = report.errors().count();
    let warns = report.findings.len() - errors;
    for f in &report.findings {
        if warnings || f.severity == novo_learn::Severity::Error {
            writeln!(out, "{f}").map_err(write_error)?;
        }
    }
    writeln!(
        out,
        "{} lessons: {errors} errors, {warns} warnings, {} steps without Dutch text",
        cat.entries.len(),
        report.missing_nl
    )
    .map_err(write_error)?;
    Ok(if errors == 0 {
        exit::OK
    } else {
        exit::PROBLEMS
    })
}

/// The built-in motor starter, which lessons with `project = "@example"` start from.
fn example_project() -> Option<novo_core::Project> {
    let mut project = novo_core::Project::new("Example");
    project
        .transact("New project", |tx| tx.add_page("1"))
        .ok()?;
    let mut doc = novo_core::Document::new(project);
    novo_examples::gallery::build_example(&mut doc).ok()?;
    Some(doc.into_project())
}

/// One line per step: `id  kind  check  scripted`.
fn step_lines(lesson: &novo_learn::Lesson) -> Vec<String> {
    lesson
        .steps
        .iter()
        .map(|s| {
            let kind = if s.predict.is_some() {
                "predict"
            } else if s.expect.is_some() {
                "action"
            } else {
                "read"
            };
            let check = s
                .expect
                .as_ref()
                .map_or_else(|| "-".to_owned(), |c| format!("{c:?}"));
            let script = if !s.solve.is_empty() {
                format!("solve x{}", s.solve.len())
            } else if let Some(why) = &s.manual {
                format!("manual: {why}")
            } else if s.expect.is_some() {
                "NOT SCRIPTED".to_owned()
            } else {
                "-".to_owned()
            };
            format!("{:<28} {kind:<8} {check:<40} {script}", s.id)
        })
        .collect()
}

/// `kopercad` beside this tool when it is there, else the name for the path to find.
fn default_app() -> std::path::PathBuf {
    let name = if cfg!(windows) {
        "kopercad.exe"
    } else {
        "kopercad"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(name)))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| name.into())
}

/// The program started on lesson `id`, reading the lessons from `dir` (the folder being
/// written wins over the lessons built into the program).
fn preview_command(app: &Path, dir: &Path, id: &str) -> std::process::Command {
    let mut command = std::process::Command::new(app);
    command.env("KOPERCAD_LESSONS", dir).arg("--lesson").arg(id);
    command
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

    /// The quality ratchet: no shipped lesson gains a finding of `kopercad-cli lesson quality`.
    /// Fix the lesson; remove a line from `quality-baseline.txt` once it is fixed. Never add one.
    #[test]
    fn no_shipped_lesson_gains_a_quality_finding() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
        let mut out = Vec::new();
        let code = quality(&dir, false, false, None, &mut out).unwrap_or(exit::USAGE);
        let text = String::from_utf8_lossy(&out);
        assert!(code == exit::OK, "{text}");
    }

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
    fn preview_starts_the_app_on_the_lesson_with_the_folder_named() {
        let c = preview_command(Path::new("kopercad"), Path::new("/w/lessons"), "pump");
        assert_eq!(c.get_program(), "kopercad");
        let args: Vec<_> = c.get_args().collect();
        assert_eq!(args, ["--lesson", "pump"]);
        let env: Vec<_> = c.get_envs().collect();
        assert_eq!(env.len(), 1);
        assert_eq!(env[0].0, "KOPERCAD_LESSONS");
        assert_eq!(env[0].1, Some(std::ffi::OsStr::new("/w/lessons")));
    }

    #[test]
    fn steps_list_one_line_per_step_and_name_the_gaps() {
        let mut files = catalog::Files::new();
        files.insert(
            "x/lesson.toml".into(),
            skeleton("x", "start", "motor-starter"),
        );
        let cat = Catalog::from_files(&files);
        let lines = step_lines(&cat.get("x").unwrap().lesson);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("intro"));
        assert!(lines[1].contains("action") && !lines[1].contains("solve x"));
        assert!(lines[1].contains("NOT SCRIPTED"));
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
