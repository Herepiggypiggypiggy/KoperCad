//! `kopercad-cli qa`: the test and screenshot suite. Runs scenario files
//! (`qa/scenarios/*.qa`) against the real app through the control harness,
//! saves labelled screenshots, runs cheap layout checks and writes a
//! machine-readable `results.json` plus an audit `report.md`.
//!
//! See `docs/testing/qa-suite.md` for the scenario format and the workflow.

use std::io::Write;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde_json::Value;

use crate::{Failure, exit};

mod checks;
mod report;
mod runner;
pub(crate) mod scenario;
mod steps;
#[cfg(test)]
mod tests;

use runner::run_scenarios;
use scenario::load_all;

// The checks and the report are also used by `test-user` (the MCP server).
pub(crate) use checks::{TEXT_WORDS, layout_hits, text_hits};
pub(crate) use report::render_report;

#[derive(Debug, Subcommand)]
pub(crate) enum Qa {
    /// Run scenario files (or every `.qa` file in a folder) and write the
    /// results, screenshots and an audit report.
    Run(Run),
    /// List the scenarios and what each one does.
    List {
        /// Scenario files or folders (default: `qa/scenarios`).
        paths: Vec<PathBuf>,
    },
    /// Turn a `results.json` back into the Markdown report.
    Report {
        /// The results file written by `qa run`.
        results: PathBuf,
    },
}

#[derive(Debug, Args)]
pub(crate) struct Run {
    /// Scenario files or folders (default: `qa/scenarios`).
    paths: Vec<PathBuf>,
    /// Window sizes in points; repeat for several. Default: 1366x768 and 1920x1080.
    #[arg(long = "size")]
    sizes: Vec<String>,
    /// Output folder (default: `target/qa/<time>`). For a report other threads
    /// read, use `/mnt/project-files/qa/<name>`.
    #[arg(long)]
    out: Option<PathBuf>,
    /// The KoperCAD program to start (default: `kopercad` beside this tool).
    #[arg(long)]
    app: Option<PathBuf>,
    /// Only scenarios whose file name or title contains this text.
    #[arg(long)]
    only: Option<String>,
    /// Include the long sweeps (every command, every lesson).
    #[arg(long)]
    slow: bool,
    /// Run only part of the list: `N/M` is shard N of M (1 to M). The scenarios, in name order,
    /// are dealt out like cards, so M machines together run each scenario once.
    #[arg(long)]
    shard: Option<String>,
    /// Folder that scenario paths such as `crates/...` are relative to
    /// (default: the repository root found from the current folder).
    #[arg(long)]
    root: Option<PathBuf>,
}

pub(crate) fn run(cmd: Qa, out: &mut dyn Write) -> Result<i32, Failure> {
    match cmd {
        Qa::List { paths } => {
            let (found, bad) = load_all(&paths, None).map_err(usage)?;
            for b in &bad {
                eprintln!("qa: skipped scenario file {b}");
            }
            for s in found {
                writeln!(
                    out,
                    "{:<28} {:<14} {:>3} steps  {}{}",
                    s.file,
                    s.area,
                    s.steps.len(),
                    s.title,
                    if s.slow { "  [slow: --slow]" } else { "" }
                )
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            }
            Ok(exit::OK)
        }
        Qa::Report { results } => {
            let text = std::fs::read_to_string(&results)
                .map_err(|e| Failure::new(exit::READ, e.to_string()))?;
            let v: Value =
                serde_json::from_str(&text).map_err(|e| Failure::new(exit::READ, e.to_string()))?;
            let md = render_report(&v);
            let path = results.with_file_name("report.md");
            std::fs::write(&path, md).map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            writeln!(out, "wrote {}", path.display())
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            Ok(exit::OK)
        }
        Qa::Run(r) => run_scenarios(r, out),
    }
}

fn usage(e: String) -> Failure {
    Failure::new(exit::USAGE, e.to_string())
}
