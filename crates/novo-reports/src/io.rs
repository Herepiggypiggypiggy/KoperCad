//! I/O list: every PLC channel, spares included (plc.md §6).

use std::collections::HashMap;

use novo_core::{AnyId, EntityKind, Project};
use novo_plc::link::{TagOptions, tag_set};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The I/O list: one section per PLC station, one row per channel of every
/// card, spare channels included, in address order (inputs, then outputs).
/// The rows come from [`novo_plc::PlcIndex::io_rows`]; channel symbols are
/// recognised by the built-in keys ([`novo_plc::FromKey`]).
///
/// Columns: address in the project's style, channel type (`DI`, `DQ`,
/// `AI`, ...), card, channel number, the channel symbol's pin, signal, tag
/// (the name the PLC tool gets, as the PLC export writes it), the
/// terminals and devices on the channel's net, and where the channel is
/// drawn (`page.column`). A spare channel reads "Spare" and has no pin,
/// net or drawing.
#[derive(Debug, Clone, Copy, Default)]
pub struct IoList;

impl IoList {
    pub const ID: &'static str = "io";
}

impl Report for IoList {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "I/O list".into()
    }

    fn dependencies(&self) -> Dependencies {
        // What novo-plc reads, plus the netlist behind "connected to"
        // (junctions, potentials, terminals) and the address style.
        let mut kinds: Vec<EntityKind> = novo_plc::index::READS.to_vec();
        kinds.extend([
            EntityKind::Junction,
            EntityKind::Potential,
            EntityKind::Terminal,
        ]);
        Dependencies::on(&kinds).with_info()
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let index = novo_plc::PlcIndex::build(project, &novo_plc::FromKey);
        let netlist = novo_core::Netlist::build(project);
        let loose = index.loose_rows_with(project, &netlist);
        let all = index.io_rows_with(project, &netlist);
        // Only projects with a safety card carry the column, so others read as before.
        let safety = all.iter().any(|r| r.safe);
        // The same names the PLC export writes (`novo_plc::link`), so the two lists agree.
        let tags: HashMap<_, _> = tag_set(
            project,
            &index,
            index.style,
            &TagOptions {
                require_address: false,
                ..TagOptions::default()
            },
        )
        .tags
        .into_iter()
        .map(|t| ((t.station, t.card_tag, t.kind.code(), t.channel), t.name))
        .collect();
        let columns = || {
            let mut list = vec![
                Column::new("address", "Address", 14.0),
                Column::new("type", "Type", 8.0),
                Column::new("card", "Card", 18.0),
                Column::new("channel", "Ch.", 6.0).right(),
                Column::new("pin", "Pin", 8.0),
                Column::new("signal", "Signal", 30.0),
                Column::new("tag", "Tag", 22.0),
                Column::new("terminal", "Terminal", 16.0),
                Column::new("connected", "Connected to", 24.0),
                Column::new("drawn", "Drawn at", 10.0),
            ];
            if safety {
                list.insert(3, Column::new("safety", "Safety", 8.0));
            }
            list
        };
        let mut sections: Vec<Section> = Vec::new();
        let rows = all
            .into_iter()
            .map(|r| (false, r))
            .chain(loose.into_iter().map(|r| (true, r)));
        for (is_loose, row) in rows {
            let (key, title) = if is_loose {
                (
                    "~no-card",
                    "Channel symbols without a PLC card (no address yet)",
                )
            } else {
                (row.station.as_str(), row.station_title.as_str())
            };
            if sections.last().is_none_or(|s| s.key != key) {
                sections.push(Section::new(key, title, columns()));
            }
            let section = sections.last_mut().expect("just pushed");
            let names = |list: &[(String, AnyId)]| {
                list.iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut sources: Vec<AnyId> = Vec::new();
            if let Some((_, symbol)) = &row.drawn_at {
                sources.push(*symbol);
            }
            sources.push(row.card.into());
            sources.extend(row.terminals.iter().map(|(_, id)| *id));
            sources.extend(row.connected.iter().map(|(_, id)| *id));
            let signal = if row.spare && row.signal.is_empty() {
                "Spare".to_owned()
            } else {
                row.signal.clone()
            };
            let tag = if is_loose {
                None
            } else {
                tags.get(&(
                    row.station.clone(),
                    row.card_tag.clone(),
                    row.kind.code(),
                    row.channel,
                ))
            };
            let mut cells = vec![
                Cell::from(row.address.clone()),
                Cell::text(row.kind.to_string()),
                Cell::text(row.card_tag.clone()),
                if is_loose {
                    Cell::text("")
                } else {
                    Cell::Int(i64::from(row.channel))
                },
                Cell::text(row.pin.clone()),
                Cell::text(signal),
                Cell::text(tag.cloned().unwrap_or_default()),
                Cell::text(names(&row.terminals)),
                Cell::text(names(&row.connected)),
                Cell::from(row.drawn_at.as_ref().map(|(at, _)| at.clone())),
            ];
            if safety {
                cells.insert(3, Cell::text(if row.safe { "safety" } else { "" }));
            }
            section.push(cells, sources);
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}
