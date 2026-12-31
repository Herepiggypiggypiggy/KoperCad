//! Build progress: where the workshop stands on this job, on one page.
//!
//! Read from the ticks the project already keeps: the kitting pick list, the wire-by-wire
//! sequence and the routine verification records of each unit. A stage with nothing to do is
//! left out, and nothing is inferred from anything else: an unticked line counts as not done.

use novo_checks::assembly::{analysis::routine_rows, routine::unit_complete, store};
use novo_core::Project;

use crate::kitting::{KitSettings, kit_plan, picked};
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};
use crate::wireit::{self, WireClass};

/// The build progress report (`progress`).
pub struct BuildProgress;

impl BuildProgress {
    pub const ID: &'static str = "progress";
}

struct Stage {
    name: String,
    done: usize,
    total: usize,
    note: String,
}

impl Report for BuildProgress {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Build progress".into()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs().with_info()
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let mut stages = Vec::new();
        kitting_stages(project, &mut stages);
        wiring_stages(project, &mut stages);
        verification_stages(project, &mut stages);

        let mut s = Section::new(
            "progress",
            "Build progress",
            vec![
                Column::new("stage", "Stage", 34.0),
                Column::new("done", "Done", 12.0).right(),
                Column::new("total", "Of", 12.0).right(),
                Column::new("percent", "%", 10.0).right(),
                Column::new("note", "Note", 40.0),
            ],
        );
        for stage in stages.into_iter().filter(|s| s.total > 0) {
            s.push(
                vec![
                    Cell::Text(stage.name),
                    Cell::Int(stage.done as i64),
                    Cell::Int(stage.total as i64),
                    Cell::Int((stage.done * 100 / stage.total) as i64),
                    Cell::text(stage.note),
                ],
                vec![],
            );
        }
        let sections = if s.rows.is_empty() {
            Vec::new()
        } else {
            vec![s]
        };
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

fn kitting_stages(project: &Project, stages: &mut Vec<Stage>) {
    let plan = kit_plan(project, &KitSettings::of(project));
    let ticked = picked(project);
    let total = plan.picks.len();
    let done = plan
        .picks
        .iter()
        .filter(|p| ticked.contains(&p.key()))
        .count();
    stages.push(Stage {
        name: "Kitting: pick list".into(),
        done,
        total,
        note: "Bench output > Kitting".into(),
    });
}

fn wiring_stages(project: &Project, stages: &mut Vec<Stage>) {
    let plan = wireit::wire_it_plan(project);
    for class in [
        WireClass::Earth,
        WireClass::Power,
        WireClass::Supply,
        WireClass::Signal,
    ] {
        let steps: Vec<_> = plan.of_class(class).collect();
        let done = steps.iter().filter(|s| wireit::is_done(project, s)).count();
        stages.push(Stage {
            name: format!("Wiring: {}", class.name()),
            done,
            total: steps.len(),
            note: String::new(),
        });
    }
}

fn verification_stages(project: &Project, stages: &mut Vec<Stage>) {
    for unit in store::routine_units(project) {
        let rows = routine_rows(project, &unit);
        let (done, total, failed) = unit_complete(&rows);
        stages.push(Stage {
            name: format!("Routine verification: unit {unit}"),
            done,
            total,
            note: if failed {
                "a check failed".into()
            } else {
                String::new()
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project with nothing to build has no rows.
    #[test]
    fn an_empty_project_has_no_stages() {
        let out = BuildProgress.generate(&Project::new("t"));
        assert!(out.sections.is_empty(), "{:?}", out.sections);
    }
}
