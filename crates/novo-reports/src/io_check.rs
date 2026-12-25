//! The I/O check sheet for commissioning: every used channel of every PLC card with the test to
//! do on it and boxes for the result, and the spare channels per card. It reads the drawing, so
//! it follows later edits.

use std::collections::BTreeMap;

use novo_core::Project;
use novo_plc::{ChannelType, IoRow, PlcIndex};

use crate::table::{Cell, Column, ReportOutput, Section};

/// Id of the sheet in exports.
pub const IO_CHECK_ID: &str = "plc-io-check";

/// What to do and what must happen, per channel type.
pub fn io_test(kind: ChannelType) -> (&'static str, &'static str) {
    match kind {
        ChannelType::DigitalInput => (
            "Operate the field device",
            "The channel LED and input bit change, and only this one",
        ),
        ChannelType::DigitalOutput | ChannelType::RelayOutput => (
            "Force the output on, then off",
            "Only the named load switches, and it drops with the force",
        ),
        ChannelType::AnalogInput => (
            "Apply the low and the high signal",
            "The value shows both ends of the range; a broken wire is reported",
        ),
        ChannelType::AnalogOutput => (
            "Write 0 and 100 per cent",
            "The signal measured at the terminals matches",
        ),
    }
}

fn joined(list: &[(String, novo_core::AnyId)]) -> String {
    list.iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn sheet_columns() -> Vec<Column> {
    vec![
        Column::new("address", "Address", 11.0),
        Column::new("card", "Card", 14.0),
        Column::new("channel", "Ch.", 5.0).right(),
        Column::new("signal", "Signal", 24.0),
        Column::new("terminal", "Terminal", 12.0),
        Column::new("device", "Field device", 16.0),
        Column::new("test", "Test", 24.0),
        Column::new("expected", "Expected", 32.0),
        Column::new("result", "Result", 8.0),
        Column::new("initials", "Initials", 8.0),
        Column::new("date", "Date", 8.0),
    ]
}

fn row_cells(row: &IoRow) -> Vec<Cell> {
    let (test, expected) = io_test(row.kind);
    vec![
        Cell::from(row.address.clone()),
        Cell::text(row.card_tag.clone()),
        Cell::Int(i64::from(row.channel)),
        Cell::text(row.signal.clone()),
        Cell::text(joined(&row.terminals)),
        Cell::text(joined(&row.connected)),
        Cell::text(test),
        Cell::text(expected),
        Cell::Empty,
        Cell::Empty,
        Cell::Empty,
    ]
}

/// One section per PLC station with its used channels, then the spare channels per card.
/// `None` when the project has no PLC card.
pub fn io_check_sheet(project: &Project) -> Option<ReportOutput> {
    let index = PlcIndex::build(project, &novo_plc::FromKey);
    let rows = index.io_rows(project);
    if rows.is_empty() {
        return None;
    }
    let mut sections: Vec<Section> = Vec::new();
    for row in rows.iter().filter(|r| !r.spare) {
        if sections.last().is_none_or(|s| s.key != row.station) {
            sections.push(Section::new(
                &row.station,
                &row.station_title,
                sheet_columns(),
            ));
        }
        let section = sections.last_mut().expect("just pushed");
        section.push(row_cells(row), vec![row.card.into()]);
    }
    sections.push(spare_section(&rows));
    Some(ReportOutput {
        report: IO_CHECK_ID.into(),
        title: "I/O check sheet".into(),
        revision: project.revision(),
        sections,
    })
}

/// Channels, used and spare per card and channel type.
fn spare_section(rows: &[IoRow]) -> Section {
    let mut cards: BTreeMap<(String, &str), (u32, u32)> = BTreeMap::new();
    for r in rows {
        let entry = cards
            .entry((r.card_tag.clone(), r.kind.code()))
            .or_default();
        entry.0 += 1;
        entry.1 += u32::from(r.spare);
    }
    let mut section = Section::new(
        "spares",
        "Spare channels",
        vec![
            Column::new("card", "Card", 18.0),
            Column::new("type", "Type", 8.0),
            Column::new("channels", "Channels", 10.0).right(),
            Column::new("used", "Used", 8.0).right(),
            Column::new("spare", "Spare", 8.0).right(),
            Column::new("percent", "Spare %", 10.0).right(),
        ],
    );
    for ((card, code), (total, spare)) in cards {
        let percent = (100.0 * f64::from(spare) / f64::from(total)).round();
        section.push(
            vec![
                Cell::text(card),
                Cell::text(code),
                Cell::Int(total.into()),
                Cell::Int((total - spare).into()),
                Cell::Int(spare.into()),
                Cell::Number(percent),
            ],
            vec![],
        );
    }
    section
}
