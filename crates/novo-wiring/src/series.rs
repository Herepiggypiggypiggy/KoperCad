//! A contact in series: a contact of a relay in a drawn wire, such as the break contact of the other
//! contactor that keeps two directions apart. It comes in the longest straight piece of the wire;
//! where that is too short, what stands past it moves on first.

use novo_core::{
    AnyId, DeviceTag, Document, ModelError, PageId, Placement, Point, Project, Result, Rotation,
    SymbolId, SymbolInstance, Tx, WireId,
};

use crate::catalog::Catalog;
use crate::edit::{PlaceOptions, place};
use crate::geometry::wire_points;
use crate::make_room::{Room, make_room};
use crate::tidy_page::harm;

const EPS: f64 = 1e-6;
const STEP: f64 = 4.0;
/// Wire that stays on each side of the contact, for its number, in mm.
const LEAD: f64 = 8.0;

fn refused(reason: &str) -> ModelError {
    ModelError::Refused {
        what: "Contact in series".into(),
        reason: reason.into(),
    }
}

/// The longest straight piece of a wire, from the top or left.
fn longest(project: &Project, wire: WireId) -> Option<(Point, Point)> {
    let points = wire_points(project, wire)?;
    let length = |l: &(Point, Point)| (l.1.x - l.0.x).abs() + (l.1.y - l.0.y).abs();
    points
        .windows(2)
        .map(|p| (p[0], p[1]))
        .filter(|(a, b)| (a.x - b.x).abs() < EPS || (a.y - b.y).abs() < EPS)
        .max_by(|a, b| length(a).total_cmp(&length(b)))
        .map(|(a, b)| match a.y > b.y || a.x > b.x {
            true => (b, a),
            false => (a, b),
        })
}

/// What [`add`] did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Added {
    pub symbol: SymbolId,
    /// How far the rest of the page moved on to make room, in mm.
    pub room: f64,
}

/// Puts the contact `key` (`iec/contacts/nc`) of the device `tag` in `wire`.
pub fn add(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    wire: WireId,
    key: &str,
    tag: &DeviceTag,
) -> Result<Added> {
    let symbol = catalog
        .get(key)
        .ok_or_else(|| refused("the symbol library has no such contact"))?;
    let page: PageId = tx
        .project()
        .wire(wire)
        .map(|w| w.page)
        .ok_or_else(|| refused("select one wire first"))?;
    let leg =
        longest(tx.project(), wire).ok_or_else(|| refused("this wire has no place for it"))?;
    let level = (leg.0.y - leg.1.y).abs() < EPS;
    let before = harm(tx.project(), catalog, page);

    // The contact as it will be: how long it is and where its first pin lies.
    let mut placement = Placement::at(leg.0);
    if level {
        placement.rotation = Rotation::R90;
    }
    let options = PlaceOptions {
        parent: Some(tag.clone()),
        auto_connect: false,
        ..PlaceOptions::new()
    };
    let mut probe = Document::new(tx.project().clone());
    let (pins, _) = probe.transact("measure", |tx| {
        let id = place(tx, page, symbol, placement, &options)?;
        let s: &SymbolInstance = tx
            .project()
            .symbol(id)
            .ok_or_else(|| refused("no contact"))?;
        let pins: Vec<Point> = (0..s.pins.len())
            .filter_map(|p| s.pin_position(p as u16))
            .collect();
        Ok(pins)
    })?;
    let along = |p: &Point| if level { p.x } else { p.y };
    let (Some(first), Some(last)) = (
        pins.iter().min_by(|a, b| along(a).total_cmp(&along(b))),
        pins.iter().max_by(|a, b| along(a).total_cmp(&along(b))),
    ) else {
        return Err(refused("this contact has no pins"));
    };
    let long = along(last) - along(first);
    if long < EPS || pins.len() != 2 {
        return Err(refused("this contact does not fit in one wire"));
    }

    let has = along(&leg.1) - along(&leg.0);
    let short = long + 2.0 * LEAD - has;
    let mut room = 0.0;
    if short > EPS {
        room = (short / STEP).ceil() * STEP;
        let from = (along(&leg.0) + along(&leg.1)) / 2.0;
        make_room(
            tx,
            catalog,
            page,
            Room {
                right: level,
                from,
                by: room,
            },
        )?;
    }
    // The room was made inside this wire, so its longest piece is the same one, longer.
    let leg =
        longest(tx.project(), wire).ok_or_else(|| refused("this wire has no place for it"))?;
    let free = along(&leg.1) - along(&leg.0) - long;
    if free < -EPS {
        return Err(refused("there is no room for it in this wire"));
    }
    let start = along(&leg.0) + (free / 2.0 / STEP).floor() * STEP;
    let shift = match level {
        true => Point::new(start - first.x, leg.0.y - first.y),
        false => Point::new(leg.0.x - first.x, start - first.y),
    };
    placement.origin = placement.origin + shift;
    let options = PlaceOptions {
        auto_connect: true,
        ..options
    };
    let new = place(tx, page, symbol, placement, &options)?;
    let wired = (0..2).all(|p| {
        let end = novo_core::Endpoint::pin(new, p);
        tx.project().wires_at(end).next().is_some()
    });
    if !wired || !harm(tx.project(), catalog, page).no_worse_than(&before) {
        return Err(refused(
            "it does not fit here without covering something else; Make room first",
        ));
    }
    Ok(Added { symbol: new, room })
}

/// The only wire of a selection.
pub fn only_wire(selection: &[AnyId]) -> Option<WireId> {
    let mut wires = selection.iter().filter_map(|id| match id {
        AnyId::Wire(w) => Some(*w),
        _ => None,
    });
    wires.next().filter(|_| wires.next().is_none())
}

#[cfg(test)]
mod tests {
    use novo_core::Endpoint;

    use super::*;

    /// A contact over a coil, `apart` mm between their origins, wired; and the coil of `-K9`.
    fn drawn(apart: f64) -> (Document, PageId, [SymbolId; 2], WireId) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let (all, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut put = |key: &str, x: f64, y: f64, tag: &str| {
                    let options = PlaceOptions {
                        parent: Some(DeviceTag::parse(tag)?),
                        ..PlaceOptions::default()
                    };
                    let at = Placement::at(Point::new(x, y));
                    place(tx, page, c.get(key).unwrap(), at, &options)
                };
                let top = put("iec/contacts/no", 80.0, 60.0, "-K9")?;
                let coil = put("iec/coils/relay", 80.0, 60.0 + apart, "-K1")?;
                put("iec/coils/relay", 160.0, 60.0, "-K9")?;
                let far = |s: SymbolId, low: bool| {
                    let sym = tx.project().symbol(s).unwrap();
                    let y = |i: &u16| sym.pin_position(*i).unwrap().y;
                    let mut pins: Vec<u16> = (0..sym.pins.len() as u16).collect();
                    pins.sort_by(|a, b| y(a).total_cmp(&y(b)));
                    Endpoint::pin(s, if low { pins[pins.len() - 1] } else { pins[0] })
                };
                let (a, b) = (far(top, true), far(coil, false));
                let wire = tx.connect(a, b)?;
                Ok((page, [top, coil], wire))
            })
            .unwrap();
        (doc, all.0, all.1, all.2)
    }

    fn interlock(apart: f64) -> (f64, f64) {
        let c = Catalog::builtin();
        let (mut doc, page, [top, coil], wire) = drawn(apart);
        let before = harm(doc.project(), &c, page);
        let y = |doc: &Document| doc.project().symbol(coil).unwrap().placement.origin.y;
        let was = y(&doc);
        let tag = DeviceTag::parse("-K9").unwrap();
        let (added, _) = doc
            .transact("series", |tx| add(tx, &c, wire, "iec/contacts/nc", &tag))
            .unwrap();
        let p = doc.project();
        let new = p.symbol(added.symbol).unwrap();
        assert_eq!(new.placement.origin.x, 80.0);
        // Two wires now: contact to contact to coil, and no direct one any more.
        let between = |a: SymbolId, b: SymbolId| {
            p.wires()
                .filter(|w| {
                    let on = |s| {
                        w.ends()
                            .into_iter()
                            .any(|e| matches!(e, Endpoint::Pin { symbol, .. } if symbol == s))
                    };
                    on(a) && on(b)
                })
                .count()
        };
        assert_eq!(between(top, new.id), 1);
        assert_eq!(between(new.id, coil), 1);
        assert_eq!(between(top, coil), 0);
        assert!(harm(p, &c, page).no_worse_than(&before));
        (added.room, y(&doc) - was)
    }

    #[test]
    fn a_long_wire_takes_the_contact_and_nothing_moves() {
        assert_eq!(interlock(80.0), (0.0, 0.0));
    }

    #[test]
    fn a_short_wire_gets_room_and_the_coil_moves_down() {
        let (room, moved) = interlock(24.0);
        assert!(room > 0.0);
        assert_eq!(room, moved);
    }
}
