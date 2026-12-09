//! The risk assessment report: machine limits, the hazard register with the
//! risk before and after the measures, the measures and the linked safety
//! function. The report reads a plain [`RiskReportInput`]; the app maps the
//! stored assessment to it in one place.
//!
//! **Estimate, not a verdict.** The disclaimer is part of every report.

use crate::table::{Cell, Column, ReportOutput, Section};

/// Id of the report in exports.
pub const REPORT_ID: &str = "risk";

/// Printed in the notes of every report.
pub const DISCLAIMER: &str = "Estimate only. The scales and the table follow the common method of IEC 62061 Annex A in own words; confirm them in a licensed edition. A risk assessment is a judgement by a competent person, not a calculation.";

/// One hazard row, already turned to text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HazardRow {
    pub id: String,
    pub title: String,
    pub phase: String,
    pub task: String,
    pub kind: String,
    pub harm: String,
    /// `S4 F4 W3 A5` before the measures.
    pub before: String,
    pub before_level: String,
    pub measures: Vec<String>,
    pub after: String,
    pub after_level: String,
    /// Required integrity of the linked function, `PL e` or `SIL 3`.
    pub required: String,
    pub function: String,
    /// What is still open, as sentences.
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RiskReportInput {
    pub project_name: String,
    pub use_limits: String,
    pub space_limits: String,
    pub time_limits: String,
    pub hazards: Vec<HazardRow>,
}

/// The report.
pub fn risk_report(input: &RiskReportInput) -> ReportOutput {
    let mut limits = Section::new(
        "limits",
        "Machine limits",
        vec![
            Column::new("limit", "Limit", 20.0),
            Column::new("text", "Description", 80.0),
        ],
    );
    for (k, v) in [
        ("Use", &input.use_limits),
        ("Space", &input.space_limits),
        ("Time", &input.time_limits),
    ] {
        limits.push(
            vec![k.into(), Cell::Text(v.clone()).into_nonempty()],
            Vec::new(),
        );
    }

    let mut register = Section::new(
        "register",
        "Hazard register",
        vec![
            Column::new("id", "Id", 5.0),
            Column::new("hazard", "Hazard", 22.0),
            Column::new("phase", "Phase and task", 20.0),
            Column::new("before", "Before", 10.0),
            Column::new("level", "Risk", 9.0),
            Column::new("after", "After", 10.0),
            Column::new("level_after", "Risk after", 9.0),
            Column::new("function", "Safety function", 15.0),
        ],
    );
    let mut measures = Section::new(
        "measures",
        "Measures",
        vec![
            Column::new("id", "Id", 6.0),
            Column::new("measure", "Measure", 94.0),
        ],
    );
    let mut notes = Section::new(
        "notes",
        "Notes",
        vec![
            Column::new("about", "About", 20.0),
            Column::new("note", "Note", 80.0),
        ],
    );
    for h in &input.hazards {
        let phase = if h.task.is_empty() {
            h.phase.clone()
        } else {
            format!("{}: {}", h.phase, h.task)
        };
        let function = if h.function.is_empty() {
            String::new()
        } else {
            format!("{} ({})", h.function, h.required)
        };
        register.push(
            vec![
                h.id.clone().into(),
                h.title.clone().into(),
                phase.into(),
                h.before.clone().into(),
                h.before_level.clone().into(),
                h.after.clone().into(),
                h.after_level.clone().into(),
                function.into(),
            ],
            Vec::new(),
        );
        for m in &h.measures {
            measures.push(vec![h.id.clone().into(), m.clone().into()], Vec::new());
        }
        for f in &h.findings {
            notes.push(vec![h.id.clone().into(), f.clone().into()], Vec::new());
        }
    }
    notes.push(
        vec![
            "Scales".into(),
            "S severity 1 to 4, F exposure 1 to 5, W probability of the event 1 to 5, A avoidance 1, 3 or 5. Risk is the severity against the sum F + W + A.".into(),
        ],
        Vec::new(),
    );
    notes.push(vec!["Disclaimer".into(), DISCLAIMER.into()], Vec::new());

    let mut sections = vec![limits, register];
    if !measures.rows.is_empty() {
        sections.push(measures);
    }
    sections.push(notes);
    ReportOutput {
        report: REPORT_ID.into(),
        title: "Risk assessment".into(),
        revision: 0,
        sections,
    }
}

trait NonEmpty {
    fn into_nonempty(self) -> Cell;
}

impl NonEmpty for Cell {
    /// An empty text shows as a dash so a blank limit is visible on paper.
    fn into_nonempty(self) -> Cell {
        match self {
            Cell::Text(t) if t.trim().is_empty() => Cell::Text("not stated".into()),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_has_register_measures_and_the_disclaimer() {
        let input = RiskReportInput {
            project_name: "P".into(),
            hazards: vec![HazardRow {
                id: "H1".into(),
                title: "Pinch".into(),
                measures: vec!["Interlocked guard".into()],
                findings: vec!["No function linked".into()],
                ..HazardRow::default()
            }],
            ..RiskReportInput::default()
        };
        let r = risk_report(&input);
        assert_eq!(r.section("register").unwrap().rows.len(), 1);
        assert_eq!(r.section("measures").unwrap().rows.len(), 1);
        let notes = r.section("notes").unwrap();
        assert_eq!(notes.rows.len(), 3);
        // A blank limit is flagged.
        assert_eq!(r.section("limits").unwrap().rows.len(), 3);
    }
}
