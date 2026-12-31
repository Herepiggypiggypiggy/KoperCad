//! A contact in parallel: beside the selected contact or push button comes a contact of a relay,
//! wired to the lines above and below it. The seal-in contact of a start button is the common case;
//! an OR of two signals is the other.

use novo_core::{
    AnyId, DeviceId, DeviceTag, Document, Endpoint, ModelError, PageId, Placement, Point, Project,
    Result, Rotation, SymbolId, SymbolRole, Tx,
};

use crate::catalog::Catalog;
use crate::edit::{PlaceOptions, draw_wire, place};
use crate::geometry::{Target, wires_through};
use crate::relocate::gather;
use crate::tidy_page::harm;

const EPS: f64 = 1e-6;
/// The new contact stands whole steps beside the selected one, the first place at `NEAR`, in mm.
const STEP: f64 = 4.0;
const NEAR: f64 = 16.0;
const FAR: f64 = 64.0;
/// How far from the pin the branch leaves the line, when there is that much line, in mm.
const BRANCH: f64 = 4.0;

pub(crate) fn refused(reason: &str) -> ModelError {
    ModelError::Refused {
        what: "In parallel".into(),
        reason: reason.into(),
    }
}

/// The two outer connection points of the selected symbols, which stand on one line.
struct Ends {
    page: PageId,
    upright: bool,
    /// Upper or left pin, then the lower or right one.
    pins: [(Endpoint, Point); 2],
}

fn ends(project: &Project, symbols: &[SymbolId]) -> Option<Ends> {
    let mut pins: Vec<(Endpoint, Point)> = Vec::new();
    let mut page = None;
    for &id in symbols {
        let s = project.symbol(id)?;
        if s.pins.len() != 2 || page.is_some_and(|p| p != s.page) {
            return None;
        }
        page = Some(s.page);
        for i in 0..2 {
            pins.push((Endpoint::pin(id, i), s.pin_position(i)?));
        }
    }
    let first = pins.first()?.1;
    let upright = pins.iter().all(|p| (p.1.x - first.x).abs() < EPS);
    if !upright && !pins.iter().all(|p| (p.1.y - first.y).abs() < EPS) {
        return None;
    }
    let along = |p: &Point| if upright { p.y } else { p.x };
    pins.sort_by(|a, b| along(&a.1).total_cmp(&along(&b.1)));
    Some(Ends {
        page: page?,
        upright,
        pins: [pins[0], pins[pins.len() - 1]],
    })
}

/// Whether a contact can stand in parallel with these symbols: each has two pins and they stand on
/// one line.
pub fn possible(project: &Project, symbols: &[SymbolId]) -> bool {
    ends(project, symbols).is_some()
}

/// The devices with a coil: first those in the circuit of `symbols`, which a contact here seals in,
/// then the others, each in tag order. The flag says which are in the circuit.
pub fn relays(project: &Project, catalog: &Catalog, symbols: &[SymbolId]) -> Vec<(DeviceId, bool)> {
    let seeds: Vec<AnyId> = symbols.iter().map(|&s| s.into()).collect();
    let near = gather(project, &seeds, true);
    let coil = |s: &novo_core::SymbolInstance| {
        matches!(s.role, SymbolRole::Device { main: true, .. })
            && catalog
                .get(&s.symbol.0)
                .is_some_and(|c| c.id.contains("/coils/"))
    };
    let mut out: Vec<(DeviceId, bool, String)> = Vec::new();
    for s in project.symbols().filter(|s| coil(s)) {
        let Some(device) = s.device() else { continue };
        let Some(tag) = project.device(device).map(|d| d.tag.to_string()) else {
            continue;
        };
        out.push((device, near.items.contains(&s.id.into()), tag));
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(novo_core::natural_cmp(&a.2, &b.2)));
    out.dedup_by_key(|d| d.0);
    out.into_iter().map(|(d, near, _)| (d, near)).collect()
}

/// The place where a branch leaves the line at a pin: on the wire a little away from the pin, or on
/// the pin itself when no wire runs on there.
fn branch(project: &Project, page: PageId, (end, at): (Endpoint, Point), out: Point) -> Target {
    let on = Point::new(at.x + out.x * BRANCH, at.y + out.y * BRANCH);
    let wire = wires_through(project, page, on)
        .into_iter()
        .map(|(w, _)| w)
        .find(|w| project.wire(*w).is_some_and(|w| w.ends().contains(&end)));
    match wire {
        Some(wire) => Target::Wire(wire, on),
        None => Target::Endpoint(end, at),
    }
}

/// What is drawn beside the line.
pub(crate) struct Part<'a> {
    /// The symbol, such as `iec/contacts/no`.
    pub key: &'a str,
    /// The device it belongs to; `None` makes a device of its own.
    pub parent: Option<&'a DeviceTag>,
    /// The end of the line that the first pin of the symbol goes to, where that matters.
    pub first: Option<Endpoint>,
}

/// Draws the part at `beside` mm from the line and wires it.
fn draw(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    at: &Ends,
    part: &Part<'_>,
    beside: f64,
) -> Result<SymbolId> {
    let symbol = catalog
        .get(part.key)
        .ok_or_else(|| refused("the symbol library has no such symbol"))?;
    let [first, last] = at.pins;
    let middle = Point::new((first.1.x + last.1.x) / 2.0, (first.1.y + last.1.y) / 2.0);
    let (shift, out) = if at.upright {
        (Point::new(beside, 0.0), Point::new(0.0, 1.0))
    } else {
        (Point::new(0.0, beside), Point::new(1.0, 0.0))
    };
    let mut placement = Placement::at(Point::new(middle.x + shift.x, middle.y + shift.y));
    if !at.upright {
        placement.rotation = Rotation::R90;
    }
    let options = PlaceOptions {
        parent: part.parent.cloned(),
        auto_connect: false,
        ..PlaceOptions::new()
    };
    let new = place(tx, at.page, symbol, placement, &options)?;
    let wrong_way = part.first.is_some_and(|end| {
        let side = usize::from(end == last.0);
        ends(tx.project(), &[new]).is_some_and(|own| own.pins[side].0 != Endpoint::pin(new, 0))
    });
    if wrong_way {
        tx.update::<novo_core::SymbolInstance>(new, |s| {
            s.placement.rotation = match at.upright {
                true => Rotation::R180,
                false => Rotation::R270,
            };
        })?;
    }
    // Its middle on the middle of the selection, on the grid the selected pins are on.
    let own = ends(tx.project(), &[new]).ok_or_else(|| refused("this symbol has no two pins"))?;
    let snapped = |want: f64, has: f64| ((want - has) / STEP).round() * STEP;
    let by = if at.upright {
        let shared = (own.pins[0].1.y + own.pins[1].1.y) / 2.0;
        Point::new(
            first.1.x + beside - own.pins[0].1.x,
            snapped(middle.y, shared),
        )
    } else {
        let shared = (own.pins[0].1.x + own.pins[1].1.x) / 2.0;
        Point::new(
            snapped(middle.x, shared),
            first.1.y + beside - own.pins[0].1.y,
        )
    };
    tx.update::<novo_core::SymbolInstance>(new, |s| {
        s.placement.origin = s.placement.origin + by;
    })?;
    let own = ends(tx.project(), &[new]).ok_or_else(|| refused("this symbol has no two pins"))?;
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let away = Point::new(out.x * side, out.y * side);
        let to = branch(tx.project(), at.page, at.pins[i], away);
        let from = Target::Endpoint(own.pins[i].0, own.pins[i].1);
        // Straight on from the pin to the height of the branch, then across.
        let corner = if at.upright {
            Point::new(own.pins[i].1.x, to.position().y)
        } else {
            Point::new(to.position().x, own.pins[i].1.y)
        };
        let straight = (corner.x - own.pins[i].1.x).hypot(corner.y - own.pins[i].1.y);
        let corners: &[Point] = if straight > EPS { &[corner] } else { &[] };
        draw_wire(tx, at.page, from, corners, to)?;
    }
    Ok(new)
}

/// Puts the contact `key` (`iec/contacts/no`) of the device `tag` in parallel with `symbols`, at the
/// nearest free place on the right (or below, for a level line), else on the left (above).
pub fn add(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    symbols: &[SymbolId],
    key: &str,
    tag: &DeviceTag,
) -> Result<SymbolId> {
    let part = Part {
        key,
        parent: Some(tag),
        first: None,
    };
    add_part(tx, catalog, symbols, &part)
}

/// Puts a part in parallel with `symbols`, at the nearest free place as for [`add`].
pub(crate) fn add_part(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    symbols: &[SymbolId],
    part: &Part<'_>,
) -> Result<SymbolId> {
    let at = ends(tx.project(), symbols).ok_or_else(|| {
        refused("select one contact or button, or several that stand on one line")
    })?;
    let before = harm(tx.project(), catalog, at.page);
    let steps = ((FAR - NEAR) / STEP) as usize;
    let places = (0..=steps).map(|i| NEAR + i as f64 * STEP);
    let mut why = refused("there is no free place beside it; Make room first");
    for beside in places.clone().chain(places.map(|p| -p)) {
        // Tried on a copy, so that a place that does not work leaves nothing behind.
        let mut copy = Document::new(tx.project().clone());
        match copy.transact("try", |tx| draw(tx, catalog, &at, part, beside)) {
            Ok(_) if harm(copy.project(), catalog, at.page).no_worse_than(&before) => {
                return draw(tx, catalog, &at, part, beside);
            }
            Ok(_) => {}
            Err(e) => why = e,
        }
    }
    Err(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A push button over a coil, wired, with a line above the button and below the coil.
    fn drawn(level: bool) -> (Document, PageId, [SymbolId; 2]) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let (all, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut put = |key: &str, along: f64| {
                    let mut at = Placement::at(match level {
                        true => Point::new(along, 100.0),
                        false => Point::new(100.0, along),
                    });
                    if level {
                        at.rotation = Rotation::R90;
                    }
                    place(tx, page, c.get(key).unwrap(), at, &PlaceOptions::new())
                };
                let top = put("iec/contacts/no", 40.0)?;
                let button = put("iec/contacts/no", 80.0)?;
                let coil = put("iec/coils/relay", 120.0)?;
                for pair in [[top, button], [button, coil]] {
                    let a = ends(tx.project(), &[pair[0]]).unwrap().pins[1].0;
                    let b = ends(tx.project(), &[pair[1]]).unwrap().pins[0].0;
                    tx.connect(a, b)?;
                }
                Ok((page, [button, coil]))
            })
            .unwrap();
        (doc, all.0, all.1)
    }

    fn sealed(level: bool) {
        let c = Catalog::builtin();
        let (mut doc, page, [button, coil]) = drawn(level);
        let relays = relays(doc.project(), &c, &[button]);
        let device = doc.project().symbol(coil).unwrap().device().unwrap();
        assert_eq!(relays, [(device, true)]);
        let tag = doc.project().device(device).unwrap().tag.clone();
        let before = harm(doc.project(), &c, page);
        let new = doc
            .transact("parallel", |tx| {
                add(tx, &c, &[button], "iec/contacts/no", &tag)
            })
            .unwrap()
            .0;
        let p = doc.project();
        assert_eq!(p.symbol(new).unwrap().device(), Some(device));
        let nets = p.netlist();
        let (a, b) = (
            ends(p, &[button]).unwrap().pins,
            ends(p, &[new]).unwrap().pins,
        );
        for i in 0..2 {
            assert!(nets.net_of(a[i].0).is_some());
            assert_eq!(nets.net_of(a[i].0), nets.net_of(b[i].0), "side {i}");
        }
        assert_ne!(nets.net_of(a[0].0), nets.net_of(a[1].0));
        assert!(harm(p, &c, page).no_worse_than(&before));
        // The branches leave the lines, not the pins.
        assert_eq!(p.page_contents(page).junctions.len(), 2);
    }

    #[test]
    fn a_seal_in_contact_is_wired_to_both_sides_of_the_button() {
        sealed(false);
    }

    #[test]
    fn it_works_on_a_level_line_too() {
        sealed(true);
    }

    #[test]
    fn a_coil_with_its_contact_is_not_on_one_line_with_another_circuit() {
        let (mut doc, page, [button, _]) = drawn(false);
        let c = Catalog::builtin();
        let other = doc
            .transact("other", |tx| {
                let at = Placement::at(Point::new(200.0, 60.0));
                let options = PlaceOptions::new();
                place(tx, page, c.get("iec/contacts/nc").unwrap(), at, &options)
            })
            .unwrap()
            .0;
        assert!(possible(doc.project(), &[button]));
        assert!(!possible(doc.project(), &[button, other]));
    }
}
