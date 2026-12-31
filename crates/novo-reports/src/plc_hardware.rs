//! PLC hardware list: every card by station and slot, with its article and address ranges. It is
//! what the hardware configuration in the programming tool is typed from.

use novo_core::{AnyId, DeviceId, Project};
use novo_plc::{Address, AddressStyle, ChannelType, LayoutSource, PlcIndex, Space, cards};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// One section per PLC station, one row per card in slot order.
///
/// Columns: slot, card, maker, order number, channel layout, the first and last input and
/// output address in the project's style, spare channels, and "Safety" when a card of the
/// project is a safety card.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlcHardware;

impl PlcHardware {
    pub const ID: &'static str = "plc_hardware";
}

impl Report for PlcHardware {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "PLC hardware".into()
    }

    // Added by hand, so no project gets a new page on opening.
    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::on(novo_plc::index::READS).with_info()
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let index = PlcIndex::build(project, &novo_plc::FromKey);
        let style = novo_plc::address_style(project);
        let mut all = cards(project);
        all.sort_by_cached_key(|c| {
            (
                c.station.clone(),
                c.slot.unwrap_or(u16::MAX),
                tag(project, c.device),
            )
        });
        let safety = all.iter().any(|c| c.safe);
        let columns = || {
            let mut list = vec![
                Column::new("slot", "Slot", 6.0).right(),
                Column::new("card", "Card", 14.0),
                Column::new("maker", "Manufacturer", 16.0),
                Column::new("order", "Order number", 24.0),
                Column::new("channels", "Channels", 14.0),
                Column::new("inputs", "Inputs", 20.0),
                Column::new("outputs", "Outputs", 20.0),
                Column::new("spare", "Spare", 10.0),
            ];
            if safety {
                list.insert(5, Column::new("safety", "Safety", 8.0));
            }
            list
        };
        let mut sections: Vec<Section> = Vec::new();
        for card in all {
            let key = card.station.as_str();
            if sections.last().is_none_or(|s| s.key != key) {
                let title = if key.is_empty() { "PLC" } else { key };
                sections.push(Section::new(key, title, columns()));
            }
            let section = sections.last_mut().expect("just pushed");
            // the article the channels come from; a front connector assigned first is not the card
            let part = match card.layout_source {
                LayoutSource::Part(id) => Some(id),
                _ => project
                    .device(card.device)
                    .and_then(|d| d.parts.first().copied()),
            }
            .and_then(|id| project.part(id));
            let layout = card.channels();
            let channels = layout.channels();
            let spare = channels
                .iter()
                .filter(|c| index.drawn(card.device, c.kind, c.number).is_empty())
                .count();
            let range = |space: Space| {
                // one range per channel type: digital and analog have their own start address
                // in the hardware configuration
                let of = |kind: ChannelType| {
                    let mut list: Vec<Address> = channels
                        .iter()
                        .filter(|c| c.kind == kind)
                        .filter_map(|c| card.address_in(c.kind, c.number, style))
                        .collect();
                    if style != AddressStyle::Rockwell {
                        list.sort_by_key(|a| (a.byte, a.bit));
                    }
                    match (list.first(), list.last()) {
                        (Some(a), Some(b)) if a == b => Some(a.format(style)),
                        (Some(a), Some(b)) => {
                            Some(format!("{} - {}", a.format(style), b.format(style)))
                        }
                        _ => None,
                    }
                };
                ChannelType::ALL
                    .into_iter()
                    .filter(|k| k.space() == space)
                    .filter_map(of)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let text = ChannelType::ALL
                .iter()
                .filter(|&&k| layout.count(k) > 0)
                .map(|&k| format!("{}{}", k.code(), layout.count(k)))
                .collect::<Vec<_>>()
                .join(" ");
            let mut cells = vec![
                card.slot
                    .map_or_else(|| Cell::text(""), |s| Cell::Int(i64::from(s))),
                Cell::text(tag(project, card.device)),
                Cell::text(part.map(|p| p.manufacturer.clone()).unwrap_or_default()),
                Cell::text(part.map(|p| p.order_number.clone()).unwrap_or_default()),
                Cell::text(text),
                Cell::text(range(Space::Input)),
                Cell::text(range(Space::Output)),
                Cell::text(if channels.is_empty() {
                    String::new()
                } else {
                    format!("{spare} / {}", channels.len())
                }),
            ];
            if safety {
                cells.insert(5, Cell::text(if card.safe { "safety" } else { "" }));
            }
            section.push(cells, vec![AnyId::from(card.device)]);
        }
        ReportOutput {
            report: Self::ID.into(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}

fn tag(project: &Project, device: DeviceId) -> String {
    project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default()
}
