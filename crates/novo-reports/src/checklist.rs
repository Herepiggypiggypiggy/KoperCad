//! The commissioning checklist of a generated project as a generated page: what to look at and
//! test on the real machine, with a place to tick and sign. The generator keeps the list as
//! Markdown in the project property [`PROPERTY`]; a project without it has none. It is a
//! worksheet, not an inspection record that satisfies a national rule.

use novo_core::{Project, Value};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The project property that holds the checklist.
pub const PROPERTY: &str = "crane.checklist";

#[derive(Debug, Clone, Copy, Default)]
pub struct Checklist;

impl Checklist {
    pub const ID: &'static str = "checklist";

    /// Whether the project carries a checklist.
    #[must_use]
    pub fn present(project: &Project) -> bool {
        matches!(project.info().properties.get(PROPERTY), Some(Value::Text(t)) if !t.is_empty())
    }
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("check", "Check", 70.0),
        Column::new("done", "Done", 8.0),
        Column::new("by", "By and date", 14.0),
        Column::new("remarks", "Remarks", 20.0),
    ]
}

/// One section per `###` heading, one row per `- ` item.
fn sections(markdown: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for line in markdown.lines() {
        if let Some(title) = line.strip_prefix("### ") {
            let mut s = Section::new(&format!("checks{}", out.len()), title, columns());
            s.flow = true;
            out.push(s);
        } else if let (Some(s), Some(item)) = (out.last_mut(), line.strip_prefix("- ")) {
            s.push(
                vec![Cell::text(item), Cell::Empty, Cell::Empty, Cell::Empty],
                Vec::new(),
            );
        }
    }
    out
}

impl Report for Checklist {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Commissioning checklist".into()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::on(&[]).with_info()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let text = match project.info().properties.get(PROPERTY) {
            Some(Value::Text(t)) => t.as_str(),
            _ => "",
        };
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections: sections(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_heading_becomes_a_section_of_rows_to_tick() {
        let s = sections(
            "### Crane 1, hoist\n\n- Brake holds\n- Limit stops\n\n### Crane 1, E-stop\n- Stop cuts\n",
        );
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].rows.len(), 2);
        assert_eq!(s[1].title, "Crane 1, E-stop");
        assert_eq!(s[0].rows[0].cells.len(), 4);
    }
}
