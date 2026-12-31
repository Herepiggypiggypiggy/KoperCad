//! The alarm list of a project: every alarm lamp, horn and trip contact with what sets it off, read
//! from the circuit by [`novo_checks::alarms`].

use novo_checks::alarms::{AlarmPoint, Cause, alarm_points};
use novo_core::Project;

use crate::table::{Cell, Column, ReportOutput, Section};

/// `-S11 Float too high, -F2 (break contact)`: what sets an alarm off, in words.
pub fn causes_text(causes: &[Cause]) -> String {
    let words: Vec<String> = causes
        .iter()
        .map(|c| {
            let mut out = c.tag.clone();
            if !c.text.is_empty() {
                out = format!("{out} {}", c.text);
            }
            if c.break_contact {
                out.push_str(" (break contact)");
            }
            out
        })
        .collect();
    words.join(", ")
}

/// The alarm list sheet of these points.
pub fn alarm_sheet(points: &[AlarmPoint]) -> ReportOutput {
    let mut s = Section::new(
        "alarms",
        "Alarm list",
        vec![
            Column::new("class", "Class", 10.0),
            Column::new("tag", "Tag", 18.0),
            Column::new("text", "Text", 36.0),
            Column::new("causes", "Set off by", 60.0),
            Column::new("through", "Through", 24.0),
        ],
    );
    for p in points {
        s.push(
            vec![
                Cell::text(p.class.name()),
                Cell::text(p.tag.clone()),
                Cell::text(p.text.clone()),
                Cell::text(causes_text(&p.causes)),
                Cell::text(p.through.join(", ")),
            ],
            vec![],
        );
    }
    ReportOutput {
        report: "alarm-list".into(),
        title: "Alarm list".into(),
        revision: 0,
        sections: vec![s],
    }
}

/// The alarm list of the project; `None` when the drawing reports nothing.
pub fn alarm_list(project: &Project) -> Option<ReportOutput> {
    let points = alarm_points(project);
    (!points.is_empty()).then(|| alarm_sheet(&points))
}
