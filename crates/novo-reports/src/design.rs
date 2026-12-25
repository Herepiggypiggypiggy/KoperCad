//! The design report of a generated project as a generated page: every designed value with its
//! basis and reason, and the open points. The generator keeps the report as Markdown in the
//! project property [`PROPERTY`]; this lays its tables out. A project without it has none.

use novo_core::{Project, Value};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The project property that holds the report.
pub const PROPERTY: &str = "crane.design_report";

#[derive(Debug, Clone, Copy, Default)]
pub struct DesignReport;

impl DesignReport {
    pub const ID: &'static str = "design";

    /// Whether the project carries a design report.
    #[must_use]
    pub fn present(project: &Project) -> bool {
        matches!(project.info().properties.get(PROPERTY), Some(Value::Text(t)) if !t.is_empty())
    }
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("item", "Item", 18.0),
        Column::new("value", "Value", 22.0),
        Column::new("basis", "Basis", 12.0),
        Column::new("reason", "Reason", 36.0),
        Column::new("source", "Table row", 12.0),
    ]
}

/// The item's key as words (`protection_setting_a` is "Protection setting"; the unit is in the value).
fn label(key: &str) -> String {
    let words = key.strip_suffix("_a").unwrap_or(key).replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

/// One section per `###` heading with its table rows, and one for the open points.
fn sections(markdown: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut open_points = false;
    for line in markdown.lines() {
        if let Some(title) = line.strip_prefix("### ") {
            let mut s = Section::new(&format!("design{}", out.len()), title, columns());
            s.flow = true;
            out.push(s);
        } else if line == "## Open points" {
            open_points = true;
            let mut s = Section::new(
                "open",
                "Open points",
                vec![Column::new("point", "Point", 100.0)],
            );
            s.flow = true;
            out.push(s);
        } else if let Some(s) = out.last_mut() {
            if open_points {
                let point = line.strip_prefix("- ").unwrap_or(line);
                if !point.is_empty() {
                    s.push(vec![Cell::text(point)], Vec::new());
                }
            } else if let Some(row) = line.strip_prefix("| ") {
                let cells: Vec<&str> = row
                    .trim_end_matches('|')
                    .split('|')
                    .map(str::trim)
                    .collect();
                let header = cells.first() == Some(&"Item") || cells.first() == Some(&"---");
                if !header && cells.len() == s.columns.len() {
                    let mut row: Vec<Cell> = vec![Cell::text(label(cells[0]))];
                    row.extend(cells[1..].iter().map(|c| Cell::text(*c)));
                    s.push(row, Vec::new());
                }
            }
        }
    }
    out
}

impl Report for DesignReport {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Design report".into()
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
    fn the_tables_and_open_points_become_sections() {
        let md = "# Crane\n\n44 pages.\n\n## Design values\n\n### Crane 1, hoist\n\n\
                  | Item | Value | Basis | Reason | Table row |\n| --- | --- | --- | --- | --- |\n\
                  | breaker | 16 A | calculated | 1.25 x current |  |\n\n## Open points\n\n- check the brake\n";
        let s = sections(md);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].title, "Crane 1, hoist");
        assert_eq!(s[0].rows.len(), 1);
        assert_eq!(s[1].rows.len(), 1);
    }
}
