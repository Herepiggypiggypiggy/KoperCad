//! The part and rating text a transformer shows under its tag:
//! `EREA 230TC1600` and `400 V / 230 V 1600 VA`, read from what the device
//! states and, where it states nothing, from its part.

use super::*;
use novo_core::{DeviceId, Value};

/// Key of the primary (input) voltage, on the device or its part, in volts.
pub const PRIMARY_VOLTAGE_V: &str = "primary_voltage_v";
/// Key of the secondary (output) voltage, in volts.
pub const SECONDARY_VOLTAGE_V: &str = "secondary_voltage_v";
/// Key of the rated power, in volt-amperes (the circuit macros set
/// `power_va` on the device).
pub const RATED_POWER_VA: &str = "rated_power_va";
const POWER_KEYS: &[&str] = &[RATED_POWER_VA, "power_va"];

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

/// A number the device states under one of `keys`, else its first part that
/// does.
fn stated(project: &Project, device: DeviceId, keys: &[&str]) -> Option<f64> {
    let d = project.device(device)?;
    let first =
        |props: &novo_core::Properties| keys.iter().find_map(|k| props.get(*k).and_then(number));
    first(&d.properties).or_else(|| {
        d.parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| first(&p.properties))
    })
}

/// 230 as `230`, 12.5 as `12.5`.
fn trimmed(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

/// `1600 VA`, or `12.5 kVA` from 10 kVA up.
fn power(va: f64) -> String {
    if va >= 10_000.0 {
        format!("{} kVA", trimmed(va / 1000.0))
    } else {
        format!("{} VA", trimmed(va))
    }
}

/// The lines under a transformer's tag: its part's type (else its order
/// number), then `primary V / secondary V rated power`. Each line is left
/// out when the device and its part give nothing for it, so a transformer
/// with no data shows no text at all.
pub fn part_text_lines(project: &Project, device: DeviceId) -> Vec<String> {
    let Some(d) = project.device(device) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if let Some(part) = d.parts.iter().filter_map(|p| project.part(*p)).next() {
        let name = if part.type_number.trim().is_empty() {
            part.order_number.trim()
        } else {
            part.type_number.trim()
        };
        if !name.is_empty() {
            let maker = part.manufacturer.trim();
            // The maker is part of the name unless the type already says it.
            let full = if maker.is_empty()
                || maker.eq_ignore_ascii_case("generic")
                || name.to_lowercase().starts_with(&maker.to_lowercase())
            {
                name.to_string()
            } else {
                format!("{maker} {name}")
            };
            lines.push(full);
        }
    }
    let volts: Vec<String> = [PRIMARY_VOLTAGE_V, SECONDARY_VOLTAGE_V]
        .iter()
        .filter_map(|k| stated(project, device, &[k]))
        .map(|v| format!("{} V", trimmed(v)))
        .collect();
    let mut rating = volts.join(" / ");
    if let Some(va) = stated(project, device, POWER_KEYS) {
        if !rating.is_empty() {
            rating.push(' ');
        }
        rating.push_str(&power(va));
    }
    if !rating.is_empty() {
        lines.push(rating);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Primitive, Shape, Stroke, Vec2};
    use novo_core::{DeviceTag, Document, Pin, Placement as MPlacement, Point};

    struct Trafo;
    impl SymbolArt for Trafo {
        fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
            Some(vec![Primitive::stroked(
                Shape::rect(Vec2::new(0.0, 0.0), Vec2::new(16.0, 40.0)),
                Stroke::world(0.25, crate::Color::rgb(255, 255, 255)),
            )])
        }
        fn tag_anchor(&self, _: &SymbolInstance) -> Option<(Vec2, Anchor)> {
            Some((Vec2::new(-3.0, 20.0), Anchor::CenterRight))
        }
        fn shows_part_text(&self, _: &SymbolInstance) -> bool {
            true
        }
    }

    fn trafo(doc: &mut Document) -> (PageId, SymbolId, novo_core::DeviceId) {
        let ((page, sym, dev), _) = doc
            .transact("trafo", |tx| {
                let page = tx.add_page("1")?;
                let dev = tx.add_device(DeviceTag::parse("-T2")?, "Transformer")?;
                let sym = tx.place_symbol(
                    page,
                    "iec/transformers/transformer_1ph_coil",
                    MPlacement::at(Point::new(100.0, 100.0)),
                    vec![Pin::new("1.1", 0.0, 0.0), Pin::new("L+", 0.0, 40.0)],
                    SymbolRole::Device {
                        device: dev,
                        main: true,
                    },
                )?;
                Ok((page, sym, dev))
            })
            .unwrap();
        (page, sym, dev)
    }

    #[test]
    fn a_transformer_shows_its_part_and_rating_under_the_tag() {
        let mut doc = Document::default();
        let (page, sym, dev) = trafo(&mut doc);
        // No part and no data: only the tag.
        let ps = PageScene::new(doc.project(), page, &Trafo);
        assert_eq!(ps.scene().get(item_id(sym)).unwrap().labels.len(), 1);
        let (_, changes) = doc
            .transact("data", |tx| {
                let part = tx.add_part("EREA", "230TC1600")?;
                tx.assign_part(dev, part)?;
                for (k, v) in [
                    (PRIMARY_VOLTAGE_V, 400.0),
                    (SECONDARY_VOLTAGE_V, 230.0),
                    (RATED_POWER_VA, 1600.0),
                ] {
                    tx.set_property(part, k, Some(Value::Float(v)))?;
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(
            part_text_lines(doc.project(), dev),
            ["EREA 230TC1600", "400 V / 230 V 1600 VA"]
        );
        let mut ps = ps;
        ps.apply(doc.project(), &changes, &Trafo);
        let item = ps.scene().get(item_id(sym)).unwrap();
        let (tag, note) = (&item.labels[0], item.labels.last().unwrap());
        assert_eq!(tag.text, "-T2");
        assert_eq!(note.text, "EREA 230TC1600\n400 V / 230 V 1600 VA");
        assert!(
            note.pos.y >= tag.bounds().max.y,
            "{:?} {:?} {:?}",
            note.pos,
            note.anchor,
            tag.bounds()
        );
        // What the device states wins over its part.
        let (_, changes) = doc
            .transact("rating", |tx| {
                tx.set_property(dev, RATED_POWER_VA, Some(Value::Float(2500.0)))
            })
            .unwrap();
        ps.apply(doc.project(), &changes, &Trafo);
        let item = ps.scene().get(item_id(sym)).unwrap();
        assert!(
            item.labels
                .last()
                .unwrap()
                .text
                .ends_with("400 V / 230 V 2500 VA")
        );
    }

    #[test]
    fn a_symbol_that_does_not_ask_shows_no_part_text() {
        let mut doc = Document::default();
        let (page, sym, dev) = trafo(&mut doc);
        doc.transact("p", |tx| {
            let part = tx.add_part("EREA", "230TC1600")?;
            tx.assign_part(dev, part)
        })
        .unwrap();
        let ps = PageScene::new(doc.project(), page, &PlaceholderArt);
        assert_eq!(ps.scene().get(item_id(sym)).unwrap().labels.len(), 1);
    }

    #[test]
    fn numbers_and_power_read_short() {
        assert_eq!(trimmed(230.0), "230");
        assert_eq!(trimmed(12.5), "12.5");
        assert_eq!(power(1600.0), "1600 VA");
        assert_eq!(power(10_000.0), "10 kVA");
        assert_eq!(power(12_500.0), "12.5 kVA");
    }
}
