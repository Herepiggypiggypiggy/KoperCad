//! `kopercad-cli check`.
use std::io::Write;
use std::path::PathBuf;

use novo_checks::{Problem, Severity, Summary};
use novo_core::Project;

use crate::commands::{print, read};
use crate::{Failure, exit};

pub(crate) fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

pub(crate) fn page_name(project: &Project, problem: &Problem) -> Option<String> {
    problem
        .page
        .and_then(|id| project.page(id))
        .map(|p| p.name.clone())
}

pub(crate) fn problem_text(project: &Project, problem: &Problem) -> String {
    let at = page_name(project, problem)
        .map(|name| format!(" (page {name})"))
        .unwrap_or_default();
    format!(
        "{:<8}{}: {}{at}",
        severity_name(problem.severity),
        problem.kind.label(),
        problem.message
    )
}

/// `check`.
pub(crate) fn check(file: PathBuf, json: bool, out: &mut dyn Write) -> Result<i32, Failure> {
    let project = read(&file)?;
    let problems = novo_reports::issues::open(&project);
    let summary = Summary::of(&problems);
    if json {
        print(out, &format!("{:#}", novo_py::problems_json(&project)))?;
    } else {
        for p in &problems {
            print(out, &problem_text(&project, p))?;
        }
        print(out, &summary.pill_text())?;
    }
    Ok(if summary.is_clean() {
        exit::OK
    } else {
        exit::PROBLEMS
    })
}
