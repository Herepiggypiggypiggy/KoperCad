//! The PLC handover workbook: the I/O check sheet a commissioning engineer fills in at the
//! cabinet, the card list and the spare channels. Read from the drawing through `novo-plc`;
//! nothing is invented, and a blank cell means the project does not say.

use novo_core::Project;
use novo_plc::card::CHANNELS;
use novo_plc::index::Functions;
use novo_plc::{ChannelType, IoRow, LayoutSource, PlcIndex};

use crate::table::{Cell, Column, ReportOutput, Section};

/// What to do at the cabinet and what has to happen, for one kind of channel. A safety channel
/// is never forced: it is proved by the safety validation plan.
pub fn test_step(kind: ChannelType, safe: bool) -> (&'static str, &'static str) {
    if safe {
        return (
            "Test by the safety validation plan; do not force",
            "The safety function reacts as the plan says",
        );
    }
    match kind {
        ChannelType::DigitalInput => (
            "Operate the field device",
            "The input changes, and only this one",
        ),
        ChannelType::DigitalOutput | ChannelType::RelayOutput => (
            "Force the output, machine made safe first",
            "The load switches, and only this one",
        ),
        ChannelType::AnalogInput => (
            "Apply the lowest and highest signal",
            "Both ends of the range read right",
        ),
        ChannelType::AnalogOutput => (
            "Write 0 and 100 %, machine made safe first",
            "The measured signal at the terminals matches",
        ),
    }
}

fn names(list: &[(String, novo_core::AnyId)]) -> String {
    list.iter()
        .map(|(t, _)| t.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn check_sheet(rows: &[IoRow]) -> Section {
    let mut s = Section::new(
        "io_check",
        "I/O check",
        vec![
            Column::new("station", "Station", 10.0),
            Column::new("address", "Address", 9.0),
            Column::new("card", "Card", 14.0),
            Column::new("channel", "Channel", 7.0),
            Column::new("signal", "Signal", 22.0),
            Column::new("wired", "Wired to", 18.0),
            Column::new("terminals", "Terminals", 14.0),
            Column::new("drawn", "Drawn at", 10.0),
            Column::new("test", "Test", 30.0),
            Column::new("expected", "Expected", 30.0),
            Column::new("result", "Result", 10.0),
            Column::new("initials", "Initials", 8.0),
            Column::new("date", "Date checked", 12.0),
        ],
    );
    for r in rows.iter().filter(|r| !r.spare) {
        let (test, expected) = test_step(r.kind, r.safe);
        s.push(
            vec![
                Cell::text(&r.station),
                Cell::text(r.address.clone().unwrap_or_default()),
                Cell::text(&r.card_tag),
                Cell::text(format!("{} {}", r.kind.code(), r.channel)),
                Cell::text(&r.signal),
                Cell::text(names(&r.connected)),
                Cell::text(names(&r.terminals)),
                Cell::text(r.drawn_at.as_ref().map(|d| d.0.clone()).unwrap_or_default()),
                Cell::text(test),
                Cell::text(expected),
            ],
            vec![r.card.into()],
        );
    }
    s
}

fn card_list(project: &Project, index: &PlcIndex, rows: &[IoRow]) -> Section {
    let mut s = Section::new(
        "cards",
        "Cards",
        vec![
            Column::new("station", "Station", 12.0),
            Column::new("slot", "Slot", 6.0).right(),
            Column::new("card", "Card", 16.0),
            Column::new("channels", "Channels", 16.0),
            Column::new("wired", "Wired", 7.0).right(),
            Column::new("loose", "Not connected", 9.0).right(),
            Column::new("spare", "Spare", 7.0).right(),
            Column::new("safety", "Safety", 7.0),
            Column::new("article", "Article", 24.0),
        ],
    );
    for card in index.cards() {
        let mine: Vec<&IoRow> = rows.iter().filter(|r| r.card == card.device).collect();
        let spare = mine.iter().filter(|r| r.spare).count();
        let wired = mine
            .iter()
            .filter(|r| index.wired(r.card, r.kind, r.channel))
            .count();
        let device = project.device(card.device);
        // the part the channels come from, not a front connector assigned first
        let article = match card.layout_source {
            LayoutSource::Part(id) => Some(id),
            _ => device.and_then(|d| {
                d.parts
                    .iter()
                    .find(|&&id| {
                        project
                            .part(id)
                            .is_some_and(|p| p.properties.contains_key(CHANNELS))
                    })
                    .or_else(|| d.parts.first())
                    .copied()
            }),
        };
        let article = article
            .and_then(|id| project.part(id))
            .map(|p| format!("{} {}", p.manufacturer, p.order_number))
            .unwrap_or_default();
        let layout = card
            .channels()
            .groups
            .iter()
            .map(|g| format!("{}{}", g.kind.code(), g.count))
            .collect::<Vec<_>>()
            .join(" ");
        s.push(
            vec![
                Cell::text(&card.station),
                card.slot.map_or(Cell::Empty, |v| Cell::Int(i64::from(v))),
                Cell::text(device.map(|d| d.tag.to_string()).unwrap_or_default()),
                Cell::text(layout),
                Cell::Int(wired as i64),
                Cell::Int(mine.len().saturating_sub(wired + spare) as i64),
                Cell::Int(spare as i64),
                Cell::text(if card.safe { "yes" } else { "" }),
                Cell::text(article),
            ],
            vec![card.device.into()],
        );
    }
    s
}

fn spare_list(index: &PlcIndex, rows: &[IoRow]) -> Section {
    let mut s = Section::new(
        "spares",
        "Spare channels",
        vec![
            Column::new("station", "Station", 14.0),
            Column::new("kind", "Kind", 8.0),
            Column::new("channels", "Channels", 10.0).right(),
            Column::new("wired", "Wired", 10.0).right(),
            Column::new("spare", "Spare", 10.0).right(),
            Column::new("percent", "Spare %", 10.0).right(),
        ],
    );
    let mut stations: Vec<&str> = rows.iter().map(|r| r.station.as_str()).collect();
    stations.sort_unstable();
    stations.dedup();
    for station in stations {
        for kind in ChannelType::ALL {
            let mine: Vec<&IoRow> = rows
                .iter()
                .filter(|r| r.station == station && r.kind == kind)
                .collect();
            if mine.is_empty() {
                continue;
            }
            let spare = mine.iter().filter(|r| r.spare).count();
            let wired = mine
                .iter()
                .filter(|r| index.wired(r.card, r.kind, r.channel))
                .count();
            s.push(
                vec![
                    Cell::text(station),
                    Cell::text(kind.code()),
                    Cell::Int(mine.len() as i64),
                    Cell::Int(wired as i64),
                    Cell::Int(spare as i64),
                    Cell::Int((100 * spare / mine.len()) as i64),
                ],
                Vec::new(),
            );
        }
    }
    s
}

/// The workbook's sheets; empty when the project has no PLC card.
pub fn plc_handover(project: &Project, functions: &dyn Functions) -> Vec<ReportOutput> {
    let index = PlcIndex::build(project, functions);
    if index.cards().is_empty() {
        return Vec::new();
    }
    let rows = index.io_rows(project);
    [
        ("plc_io_check", "I/O check", check_sheet(&rows)),
        ("plc_cards", "Cards", card_list(project, &index, &rows)),
        ("plc_spares", "Spare channels", spare_list(&index, &rows)),
    ]
    .into_iter()
    .map(|(report, title, section)| ReportOutput {
        report: report.to_owned(),
        title: title.to_owned(),
        revision: project.revision(),
        sections: vec![section],
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_safety_channel_is_never_forced() {
        for kind in ChannelType::ALL {
            let (test, _) = test_step(kind, true);
            assert!(test.contains("do not force"), "{test}");
        }
        assert!(
            test_step(ChannelType::DigitalOutput, false)
                .0
                .contains("Force")
        );
    }
}
