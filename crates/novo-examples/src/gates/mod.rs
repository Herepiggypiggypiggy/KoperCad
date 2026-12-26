//! The example gate runner: measures a built example against the twelve gates of
//! `docs/examples/PIPELINE.md` and counts what it contains per component group.
//!
//! Pure: the caller supplies the builder (`ExampleSpec::build`), so this crate needs no editor
//! and no UI. `kopercad-cli example verify | inventory | scorecard` drives it.

pub mod baseline;
pub mod cabinet;
pub mod crane;
mod golden;
mod inventory;
mod measure;
mod render;
mod report;
mod scenario;
mod visual;

use std::path::PathBuf;

use novo_core::{Document, Project};

pub use golden::{files as golden_files, write as write_golden};
pub use inventory::{Group, GroupCell, inventory};
pub use render::{scorecard_json, scorecard_markdown, verify_text};
pub use report::{Finding, Level, Report};
pub use scenario::{scenario, scenario_file_name};

/// Whether an example is a gallery example or a project template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Example,
    Template,
}

/// How to build and find one example. The registry in `novo-app` fills these in.
#[derive(Clone)]
pub struct ExampleSpec {
    /// Stable id for the CLI (`roller-door`).
    pub id: &'static str,
    /// The project name it opens as.
    pub name: &'static str,
    pub kind: Kind,
    /// The cabinet structure tag (`+CAB`), when the example has a panel.
    pub cabinet: Option<&'static str>,
    /// The command that opens it, for the docs gate (`None` when there is no entry).
    pub command: Option<&'static str>,
    /// What to type in the command palette to open it (a prefix of its label); `None` for the
    /// templates, which open an options window first.
    pub palette: Option<&'static str>,
    /// A phrase that QA scenarios use for it (`roller door`), to find its screenshots.
    pub keyword: &'static str,
    /// Builds it into an empty document, deterministically.
    pub build: BuildFn,
    /// The folder with its `golden/`, `walkthroughs/`, `cabinet.toml` and `README.md`, when it is
    /// not `examples/<id>/` of the repository (an example an add-on carries: `external_registry`).
    pub dir: Option<PathBuf>,
}

/// How an example builds itself: a plain function, or a closure over a loaded spec.
pub type BuildFn = std::sync::Arc<dyn Fn(&mut Document) -> Result<(), String> + Send + Sync>;

impl ExampleSpec {
    /// Where the files of this example live: its own folder, else `examples/<id>/` of the repository.
    pub fn folder(&self, roots: &Roots) -> PathBuf {
        match &self.dir {
            Some(d) => d.clone(),
            None => roots.repo.join("examples").join(self.id),
        }
    }
}

/// The twelve gates (design section 3, plus the build gate the design lists first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gate {
    Build,
    Checks,
    Wiring,
    Parts,
    Cabinet,
    Heat,
    Sim,
    Plc,
    Golden,
    Outputs,
    Visual,
    Docs,
}

impl Gate {
    pub const ALL: [Gate; 12] = [
        Gate::Build,
        Gate::Checks,
        Gate::Wiring,
        Gate::Parts,
        Gate::Cabinet,
        Gate::Heat,
        Gate::Sim,
        Gate::Plc,
        Gate::Golden,
        Gate::Outputs,
        Gate::Visual,
        Gate::Docs,
    ];

    /// The name used in reports, `G-build` ...
    pub fn name(self) -> &'static str {
        match self {
            Gate::Build => "G-build",
            Gate::Checks => "G-checks",
            Gate::Wiring => "G-wiring",
            Gate::Parts => "G-parts",
            Gate::Cabinet => "G-cabinet",
            Gate::Heat => "G-heat",
            Gate::Sim => "G-sim",
            Gate::Plc => "G-plc",
            Gate::Golden => "G-golden",
            Gate::Outputs => "G-outputs",
            Gate::Visual => "G-visual",
            Gate::Docs => "G-docs",
        }
    }
}

/// The result of one gate or one component group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Done,
    Partial,
    Missing,
    /// Does not apply to this example; the detail says why.
    NotApplicable,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::Partial => "partial",
            Status::Missing => "missing",
            Status::NotApplicable => "n/a",
        }
    }
}

/// One cell of the scorecard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub status: Status,
    pub detail: String,
}

impl Cell {
    pub(crate) fn new(status: Status, detail: impl Into<String>) -> Cell {
        Cell {
            status,
            detail: detail.into(),
        }
    }
}

/// Where the repository files the gates look for live.
#[derive(Debug, Clone)]
pub struct Roots {
    /// The repository root (for `examples/<id>/`, `qa/scenarios`, `docs`).
    pub repo: PathBuf,
    /// A QA run's folder (or its `results.json`), for G-visual: `scripts/qa.sh` output kept on the
    /// project mount. Without it the screenshot gate can only say a scenario exists.
    pub evidence: Option<PathBuf>,
}

/// Everything measured about one example.
#[derive(Debug, Clone)]
pub struct ExampleReport {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub gates: Vec<(Gate, Cell)>,
    pub groups: Vec<(Group, GroupCell)>,
}

impl ExampleReport {
    pub fn gate(&self, gate: Gate) -> &Cell {
        &self
            .gates
            .iter()
            .find(|(g, _)| *g == gate)
            .expect("every gate is measured")
            .1
    }

    /// Gates that are `Done` or `NotApplicable`.
    pub fn passed(&self) -> usize {
        self.gates
            .iter()
            .filter(|(_, c)| matches!(c.status, Status::Done | Status::NotApplicable))
            .count()
    }

    pub fn all_pass(&self) -> bool {
        self.passed() == self.gates.len()
    }
}

/// A gate measured outside this crate (for example G-cabinet in `novo-app`, which needs the routing
/// engine). It replaces the built-in measurement of the same gate.
pub type Override = (Gate, fn(&ExampleSpec, &Project) -> Cell);

/// Builds the example twice and measures every gate (report mode: nothing here fails the run).
pub fn run(spec: &ExampleSpec, roots: &Roots) -> ExampleReport {
    run_with(spec, roots, &[])
}

/// [`run`] with some gates measured by the caller.
pub fn run_with(spec: &ExampleSpec, roots: &Roots, overrides: &[Override]) -> ExampleReport {
    let first = build(spec);
    let second = build(spec);
    let mut gates = Vec::new();
    let project = match &first {
        Ok(doc) => Some(doc.project()),
        Err(_) => None,
    };
    gates.push((Gate::Build, measure::build(&first, &second)));
    for gate in &Gate::ALL[1..] {
        let cell = match project {
            Some(p) => match overrides.iter().find(|(g, _)| g == gate) {
                Some((_, f)) => f(spec, p),
                None => measure::gate(*gate, spec, p, roots),
            },
            None => Cell::new(Status::Missing, "the example does not build"),
        };
        gates.push((*gate, cell));
    }
    let groups = project.map_or_else(Vec::new, |p| inventory(spec, p, roots));
    ExampleReport {
        id: spec.id,
        name: spec.name,
        kind: spec.kind,
        gates,
        groups,
    }
}

/// Only the G-golden gate of one example: builds it once and compares its golden files. Used by a
/// test that covers the add-on examples too, which the scorecard baseline does not list.
pub fn check_golden(spec: &ExampleSpec, roots: &Roots) -> Cell {
    match build(spec) {
        Ok(doc) => golden::gate(spec, doc.project(), roots),
        Err(e) => Cell::new(Status::Missing, format!("the example does not build: {e}")),
    }
}

fn build(spec: &ExampleSpec) -> Result<Document, String> {
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc)?;
    Ok(doc)
}
