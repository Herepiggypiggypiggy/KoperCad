//! `kopercad-cli example list | build | verify | inventory | scorecard`.
use std::io::Write;

use novo_core::{Document, Project};
use novo_examples::gates::{
    self, ExampleReport, ExampleSpec, Group, Roots, scorecard_json, scorecard_markdown, verify_text,
};
use novo_storage::ProjectFile;

use crate::cli::{Example, ExampleOptions};
use crate::{Failure, exit};

fn find(id: &str) -> Result<ExampleSpec, Failure> {
    let all = novo_examples::registry();
    all.iter().find(|s| s.id == id).cloned().ok_or_else(|| {
        let ids: Vec<_> = all.iter().map(|s| s.id).collect();
        Failure::new(
            exit::USAGE,
            format!("no example \"{id}\"; the ids are: {}", ids.join(", ")),
        )
    })
}

fn roots(opts: &ExampleOptions) -> Roots {
    Roots {
        repo: opts.repo.clone(),
        evidence: opts.evidence.clone(),
    }
}

fn write_error(e: std::io::Error) -> Failure {
    Failure::new(exit::WRITE, format!("cannot write output: {e}"))
}

pub(crate) fn run(command: Example, out: &mut dyn Write) -> Result<i32, Failure> {
    match command {
        Example::List => {
            for s in novo_examples::registry() {
                let kind = match s.kind {
                    gates::Kind::Example => "example ",
                    gates::Kind::Template => "template",
                };
                writeln!(out, "{:<30} {kind} {}", s.id, s.name).map_err(write_error)?;
            }
            Ok(exit::OK)
        }
        Example::Build { id, output } => {
            let spec = find(&id)?;
            let mut doc = Document::new(Project::new(""));
            (spec.build)(&mut doc)
                .map_err(|e| Failure::new(exit::PROBLEMS, format!("{id}: {e}")))?;
            ProjectFile::create(&output, doc.project())
                .and_then(ProjectFile::close)
                .map_err(|e| {
                    Failure::new(
                        exit::WRITE,
                        format!("cannot write {}: {e}", output.display()),
                    )
                })?;
            writeln!(out, "wrote {}", output.display()).map_err(write_error)?;
            Ok(exit::OK)
        }
        Example::Verify { id, opts } => {
            let report = gates::run(&find(&id)?, &roots(&opts));
            let text = if opts.json {
                scorecard_json(std::slice::from_ref(&report))
            } else {
                verify_text(&report)
            };
            writeln!(out, "{text}").map_err(write_error)?;
            Ok(if opts.report || report.all_pass() {
                exit::OK
            } else {
                exit::PROBLEMS
            })
        }
        Example::Inventory { id, opts } => {
            let report = gates::run(&find(&id)?, &roots(&opts));
            if opts.json {
                writeln!(out, "{}", scorecard_json(std::slice::from_ref(&report)))
                    .map_err(write_error)?;
            } else {
                writeln!(out, "{} ({})", report.name, report.id).map_err(write_error)?;
                for (g, c) in &report.groups {
                    writeln!(
                        out,
                        "  {:<26} {:<8} {}",
                        Group::title(*g),
                        c.status.word(),
                        c.detail
                    )
                    .map_err(write_error)?;
                }
            }
            Ok(exit::OK)
        }
        Example::UpdateGolden { id, opts } => {
            let spec = find(&id)?;
            let mut doc = Document::new(Project::new(""));
            (spec.build)(&mut doc)
                .map_err(|e| Failure::new(exit::PROBLEMS, format!("{id}: {e}")))?;
            let names =
                gates::write_golden(&spec, &roots(&opts), doc.project()).map_err(write_error)?;
            writeln!(
                out,
                "wrote {} files to examples/{id}/golden: {}",
                names.len(),
                names.join(", ")
            )
            .map_err(write_error)?;
            Ok(exit::OK)
        }
        Example::Scenario { id, number } => {
            let spec = find(&id)?;
            let label = spec.palette.ok_or_else(|| {
                Failure::new(
                    exit::USAGE,
                    format!("{id} has no opening command, so no scenario"),
                )
            })?;
            write!(out, "{}", gates::scenario(&spec, label)).map_err(write_error)?;
            eprintln!(
                "save as qa/scenarios/{}",
                gates::scenario_file_name(&spec, number)
            );
            Ok(exit::OK)
        }
        Example::Baseline { opts, update } => {
            let reports: Vec<ExampleReport> = novo_examples::registry()
                .iter()
                .map(|s| gates::run(s, &roots(&opts)))
                .collect();
            let path = opts.repo.join("examples").join("baseline.txt");
            if update {
                std::fs::create_dir_all(path.parent().expect("has a parent"))
                    .map_err(write_error)?;
                std::fs::write(&path, gates::baseline::render(&reports)).map_err(write_error)?;
                writeln!(out, "wrote {}", path.display()).map_err(write_error)?;
                return Ok(exit::OK);
            }
            let text = std::fs::read_to_string(&path).map_err(|e| {
                Failure::new(exit::READ, format!("cannot read {}: {e}", path.display()))
            })?;
            let worse = gates::baseline::regressions(&text, &reports);
            if worse.is_empty() {
                writeln!(out, "scorecard: no cell is worse than the baseline")
                    .map_err(write_error)?;
                Ok(exit::OK)
            } else {
                for w in &worse {
                    writeln!(out, "{w}").map_err(write_error)?;
                }
                Ok(exit::PROBLEMS)
            }
        }
        Example::Scorecard { opts, output } => {
            let reports: Vec<ExampleReport> = novo_examples::registry()
                .iter()
                .map(|s| gates::run(s, &roots(&opts)))
                .collect();
            let text = if opts.json {
                scorecard_json(&reports)
            } else {
                scorecard_markdown(&reports)
            };
            match output {
                Some(path) => std::fs::write(&path, text).map_err(write_error)?,
                None => writeln!(out, "{text}").map_err(write_error)?,
            }
            Ok(exit::OK)
        }
    }
}
