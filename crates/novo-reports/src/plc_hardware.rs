//! PLC hardware list: every card by station and slot, with its article and address ranges. It is
//! what the hardware configuration in the programming tool is typed from.

use novo_core::{AnyId, DeviceId, Project};
use novo_plc::{Address, AddressStyle, ChannelType, LayoutSource, PlcIndex, Space, cards};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The CPU and interface modules first, then one section per PLC station, one row per I/O card
/// in slot order.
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
        // The CPU and the interface modules carry no channels, but they are configured and
        // ordered with the cards.
        let heads: Vec<DeviceId> = heads(project)
            .into_iter()
            .filter(|&d| {
                all.iter()
                    .all(|c| c.device != d || c.channels().channels().is_empty())
            })
            .collect();
        let unreadable: Vec<DeviceId> = all
            .iter()
            .filter(|c| c.layout.is_err())
            .map(|c| c.device)
            .collect();
        all.retain(|c| !heads.contains(&c.device));
        all.sort_by(|a, b| {
            natural(&a.station)
                .cmp(&natural(&b.station))
                // ET01 and ET1 are two stations although their numbers are equal
                .then_with(|| a.station.cmp(&b.station))
                .then_with(|| a.slot.unwrap_or(u16::MAX).cmp(&b.slot.unwrap_or(u16::MAX)))
                .then_with(|| by_tag(project, a.device, b.device))
        });
        let at = |d: DeviceId| {
            project
                .device(d)
                .map(|d| novo_plc::card::place(&d.properties))
                .unwrap_or_default()
        };
        let shared: Vec<(String, u16)> = all
            .iter()
            .map(|c| (c.station.clone(), c.slot))
            .chain(heads.iter().map(|&d| at(d)))
            .filter_map(|(station, slot)| Some((station, slot?)))
            .collect();
        let safety = all.iter().any(|c| c.safe);
        let doubled = shared
            .iter()
            .enumerate()
            .any(|(i, s)| shared[i + 1..].contains(s));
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
            // only a list with a doubled slot carries the column, and the slot stays a number
            if doubled {
                list.push(Column::new("note", "Note", 12.0));
            }
            list
        };
        let mut sections: Vec<Section> = Vec::new();
        if !heads.is_empty() {
            // an interface module can carry its station and slot: show them
            let named = heads.iter().any(|&d| !at(d).0.is_empty());
            let mut heads_columns = columns();
            if named {
                heads_columns.push(Column::new("station", "Station", 12.0));
            }
            let width = heads_columns.len();
            let index_of = |key: &str| heads_columns.iter().position(|c| c.key == key);
            let heads_columns_index = index_of("channels").unwrap_or(0);
            let note_index = index_of("note").unwrap_or(0);
            let mut section = // "~" keeps the key apart from a station that is really named heads
            Section::new("~heads", "CPU and interface modules", heads_columns);
            for device in heads {
                let part = project
                    .device(device)
                    .and_then(|d| d.parts.first().copied())
                    .and_then(|id| project.part(id));
                let (station, slot) = at(device);
                let mut cells = vec![Cell::text(""); width];
                if let Some(n) = slot {
                    cells[0] = Cell::Int(i64::from(n));
                }
                if unreadable.contains(&device) {
                    let channels = heads_columns_index;
                    cells[channels] = Cell::text("?");
                }
                if doubled
                    && slot.is_some_and(|n| {
                        let here = (station.clone(), n);
                        shared.iter().filter(|s| **s == here).count() > 1
                    })
                {
                    let note = note_index;
                    cells[note] = Cell::text("slot shared");
                }
                if named {
                    cells[width - 1] = Cell::text(station);
                }
                cells[1] = Cell::text(tag(project, device));
                cells[2] = Cell::text(part.map(|p| p.manufacturer.clone()).unwrap_or_default());
                cells[3] = Cell::text(part.map(|p| p.order_number.clone()).unwrap_or_default());
                section.push(cells, vec![AnyId::from(device)]);
            }
            sections.push(section);
        }
        for card in all {
            let key = card.station.as_str();
            if sections.last().is_none_or(|s| s.key != key) {
                // the same heading as the I/O list
                let title = if key.is_empty() {
                    "PLC".to_owned()
                } else {
                    format!("PLC station {key}")
                };
                sections.push(Section::new(key, &title, columns()));
            }
            let section = sections.last_mut().expect("just pushed");
            // the article the channels come from; a front connector assigned first is not the card
            let part = match card.layout_source {
                LayoutSource::Part(id) => Some(id),
                // channels typed on the card: its part that knows channels, else its first
                _ => project.device(card.device).and_then(|d| {
                    d.parts
                        .iter()
                        .find(|&&id| {
                            project.part(id).is_some_and(|p| {
                                p.properties.contains_key(novo_plc::card::CHANNELS)
                            })
                        })
                        .or_else(|| d.parts.first())
                        .copied()
                }),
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
            let range = |space: Space| {
                let text = range(space);
                // channels without a start address: a question mark instead of a gap
                if text.is_empty() && style != AddressStyle::Rockwell && layout.bytes(space) > 0 {
                    "?".to_owned()
                } else {
                    text
                }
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
                Cell::text(if card.layout.is_err() {
                    "?".to_owned()
                } else {
                    text
                }),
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
            if doubled {
                let same = card.slot.is_some_and(|n| {
                    let at = (card.station.clone(), n);
                    shared.iter().filter(|s| **s == at).count() > 1
                });
                cells.push(Cell::text(if same { "slot shared" } else { "" }));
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

/// Whether the list has anything to say: a card, a CPU or an interface module.
pub(crate) fn has_hardware(project: &Project) -> bool {
    !cards(project).is_empty() || !heads(project).is_empty()
}

/// The devices drawn as a CPU or as the interface module of a remote node.
fn heads(project: &Project) -> Vec<DeviceId> {
    let mut list: Vec<DeviceId> = project
        .symbols()
        .filter(|s| s.symbol.0.ends_with("/plc/cpu") || s.symbol.0.ends_with("/plc/remote_io"))
        .filter_map(|s| match s.role {
            novo_core::SymbolRole::Device { device, .. } => Some(device),
            _ => None,
        })
        .collect();
    list.sort_by(|&a, &b| by_tag(project, a, b));
    list.dedup();
    list
}

fn by_tag(project: &Project, a: DeviceId, b: DeviceId) -> std::cmp::Ordering {
    match (project.device(a), project.device(b)) {
        (Some(a), Some(b)) => crate::order::tag_cmp(&a.tag, &b.tag),
        _ => a.cmp(&b),
    }
}

/// A name with its numbers as numbers, so ET2 stands before ET10.
fn natural(name: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut rest = name;
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(rest.len());
        let (text, tail) = rest.split_at(digits);
        let end = tail
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(tail.len());
        let (number, tail) = tail.split_at(end);
        out.push((text.to_owned(), number.parse().unwrap_or(0)));
        rest = tail;
    }
    out
}
