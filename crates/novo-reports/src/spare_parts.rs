//! Recommended spare parts: what to keep on the shelf for the parts that wear or trip.
//!
//! One row per part that is installed and that a maintainer would want at hand: fuse links,
//! protective devices, contactors and relays, lamps, switches and power supplies. The class is
//! read from the device tag's letter (IEC 81346) and, for fuses, from the part's description.
//! The suggested stock is **this program's own rule** and not a maker's or a standard's advice.

use std::collections::BTreeMap;

use novo_core::{AnyId, Device, DeviceKind, Part, PartId, Project};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// The recommended spare parts list (`spareparts`).
pub struct SpareParts;

impl SpareParts {
    pub const ID: &'static str = "spareparts";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Fuse,
    Protection,
    Switching,
    Lamp,
    Control,
    Supply,
    Plc,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Fuse => "Fuse link",
            Kind::Protection => "Protective device",
            Kind::Switching => "Contactor or relay",
            Kind::Lamp => "Lamp",
            Kind::Control => "Switch or button",
            Kind::Supply => "Power supply",
            Kind::Plc => "PLC module",
        }
    }

    /// Own rule: how many to keep for `installed` of the same part.
    fn stock(self, installed: usize) -> usize {
        let share = |per: usize| installed.div_ceil(per);
        match self {
            Kind::Fuse => share(5).max(3),
            Kind::Lamp => share(5).max(2),
            Kind::Protection | Kind::Switching | Kind::Control => share(10),
            Kind::Supply | Kind::Plc => 1,
        }
    }
}

/// The class of a part under a Q tag, from its lower-case description.
fn q_kind(text: &str) -> Kind {
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["contactor"]) {
        Kind::Switching
    } else if has(&["breaker", "protect", "residual current", "overload"]) {
        Kind::Protection
    } else if has(&["switch", "disconnector", "isolator"]) {
        Kind::Control
    } else {
        Kind::Switching
    }
}

/// The class of a device's part, `None` for what is not worth a spare.
fn kind_of(device: &Device, part: &Part) -> Option<Kind> {
    let text = part.description.to_lowercase();
    if text.contains("fuse link") {
        return Some(Kind::Fuse);
    }
    // A holder stays; what is changed in it is the link, which is its own part.
    if text.contains("fuse holder") {
        return None;
    }
    // "Automotive blade fuse": a fuse under an F tag is what is changed, whatever it is called.
    if text.contains("fuse")
        && device
            .tag
            .product
            .last()
            .is_some_and(|l| l.starts_with(['F', 'f']))
    {
        return Some(Kind::Fuse);
    }
    if device.kind == DeviceKind::Plc {
        return Some(Kind::Plc);
    }
    let letter = device.tag.product.last()?.chars().next()?;
    Some(match letter.to_ascii_uppercase() {
        'F' => Kind::Protection,
        'K' => Kind::Switching,
        // Q covers breakers, main switches and contactors alike, so the part says which.
        'Q' => q_kind(&text),
        // P is also the letter of meters and panels, H of horns: only a lamp is a lamp.
        'P' | 'H'
            if ["lamp", "indicator", "light", "beacon"]
                .iter()
                .any(|w| text.contains(w)) =>
        {
            Kind::Lamp
        }
        'T' if text.contains("power supply") => Kind::Supply,
        'S' => Kind::Control,
        'G' => Kind::Supply,
        _ => return None,
    })
}

/// Maker and order number, as [`crate::bom::article_key`] folds them.
type Article = (String, String);

impl Report for SpareParts {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Recommended spare parts".into()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn dependencies(&self) -> Dependencies {
        use novo_core::EntityKind::*;
        Dependencies::on(&[Device, Part])
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        // By article, as the bill of materials counts: two records of one order number are one row.
        let mut used: BTreeMap<(Kind, Article), (PartId, Vec<&Device>)> = BTreeMap::new();
        for device in project.all::<Device>() {
            for &id in &device.parts {
                let Some(part) = project.get::<Part>(id) else {
                    continue;
                };
                if let Some(kind) = kind_of(device, part) {
                    let mut key = crate::bom::article_key(part);
                    if key.1.is_empty() {
                        key = (id.raw().to_string(), String::new());
                    }
                    used.entry((kind, key))
                        .or_insert_with(|| (id, Vec::new()))
                        .1
                        .push(device);
                }
            }
        }
        let mut s = Section::new(
            "spareparts",
            "Recommended spare parts",
            vec![
                Column::new("kind", "Kind", 20.0),
                Column::new("manufacturer", "Manufacturer", 18.0),
                Column::new("order_number", "Order number", 18.0),
                Column::new("description", "Description", 34.0),
                Column::new("installed", "Installed", 10.0).right(),
                Column::new("keep", "Keep (own rule)", 13.0).right(),
            ],
        );
        for ((kind, _), (id, devices)) in used {
            let Some(part) = project.get::<Part>(id) else {
                continue;
            };
            s.push(
                vec![
                    Cell::Text(kind.name().into()),
                    Cell::text(&part.manufacturer),
                    Cell::text(&part.order_number),
                    Cell::text(&part.description),
                    Cell::Int(devices.len() as i64),
                    Cell::Int(kind.stock(devices.len()) as i64),
                ],
                devices.iter().map(|d| AnyId::from(d.id)).collect(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stock_rule_grows_with_the_number_installed() {
        assert_eq!(Kind::Fuse.stock(1), 3);
        assert_eq!(Kind::Fuse.stock(30), 6);
        assert_eq!(Kind::Lamp.stock(3), 2);
        assert_eq!(Kind::Switching.stock(1), 1);
        assert_eq!(Kind::Switching.stock(21), 3);
        assert_eq!(Kind::Supply.stock(4), 1);
    }

    #[test]
    fn a_q_tag_is_classed_by_what_the_part_is() {
        assert_eq!(q_kind("contactor s00, 3 pole"), Kind::Switching);
        assert_eq!(q_kind("motor protective circuit breaker"), Kind::Protection);
        assert_eq!(q_kind("main switch, 3 pole, 63 a"), Kind::Control);
    }
}
