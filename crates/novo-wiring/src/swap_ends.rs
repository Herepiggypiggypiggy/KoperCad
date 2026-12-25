//! Two wires change places at a device: the one that went to `U` goes to `V` and the other way
//! round. For two swapped cores that stay as they were built, or a motor that turns the wrong way.
//! Everything else on the wires stays: number, colour, cross-section, cable core.

use novo_core::{Endpoint, ModelError, Point, Project, Result, SymbolId, Tx, Wire, WireId};
use novo_symbols::GRID;

use crate::catalog::Catalog;
use crate::edit;
use crate::tidy_page::harm;

/// Where two wires can change places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwapPlace {
    pub symbol: SymbolId,
    /// The pin of the first wire, then of the second.
    pub pins: [u16; 2],
}

fn refused(reason: &str) -> ModelError {
    ModelError::Refused {
        what: "Swap connections".into(),
        reason: reason.into(),
    }
}

/// The symbols that both wires end on, at different pins, the lowest one on the page first: a load
/// stands below what feeds it.
pub fn places(project: &Project, wires: [WireId; 2]) -> Vec<SwapPlace> {
    let pins = |w: WireId| -> Vec<(SymbolId, u16)> {
        let ends = project.wire(w).map(|w| w.ends()).into_iter().flatten();
        ends.filter_map(|e| match e {
            Endpoint::Pin { symbol, pin } => Some((symbol, pin)),
            _ => None,
        })
        .collect()
    };
    let (first, second) = (pins(wires[0]), pins(wires[1]));
    let height = |p: &SwapPlace| {
        let at = project
            .symbol(p.symbol)
            .and_then(|s| s.pin_position(p.pins[0]));
        at.map_or(f64::MIN, |p: Point| p.y)
    };
    let mut out: Vec<SwapPlace> = Vec::new();
    for &(symbol, a) in &first {
        for &(_, b) in second.iter().filter(|(s, b)| *s == symbol && *b != a) {
            out.push(SwapPlace {
                symbol,
                pins: [a, b],
            });
        }
    }
    out.sort_by(|a, b| height(b).total_cmp(&height(a)));
    out
}

/// Exchanges the two wires at `place` and draws both afresh. Refused when they cannot be drawn
/// clear of what stands there.
pub fn swap(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    wires: [WireId; 2],
    place: SwapPlace,
) -> Result<()> {
    if wires[0] == wires[1] || !places(tx.project(), wires).contains(&place) {
        return Err(refused("select two wires that end on the same device"));
    }
    let page = tx.project().wire(wires[0]).map(|w| w.page);
    let page = page.ok_or_else(|| refused("the wire is gone"))?;
    let before = harm(tx.project(), catalog, page);
    for (wire, from, to) in [
        (wires[0], place.pins[0], place.pins[1]),
        (wires[1], place.pins[1], place.pins[0]),
    ] {
        let (old, new) = (
            Endpoint::pin(place.symbol, from),
            Endpoint::pin(place.symbol, to),
        );
        tx.update::<Wire>(wire, |w| {
            if w.to == old {
                w.to = new;
            } else {
                w.from = new;
            }
            w.route.clear();
            w.hand_drawn = false;
        })?;
    }
    for wire in wires {
        edit::reroute(tx, wire)?;
    }
    let fits = |tx: &Tx<'_>| harm(tx.project(), catalog, page).no_worse_than(&before);
    if !fits(tx) && !cross(tx, wires, place, &fits)? {
        return Err(refused(
            "there is no room for the crossing; move the two devices further apart first",
        ));
    }
    Ok(())
}

/// Draws the two wires as a plain crossing. One goes straight down and steps over to the other
/// column at one height. The other needs a column of its own between the two there, or the wires
/// would run along each other: it steps halfway above that height and the rest below it. Tries the
/// heights from the device upwards; says whether one of them `fits`.
fn cross(
    tx: &mut Tx<'_>,
    wires: [WireId; 2],
    place: SwapPlace,
    fits: &dyn Fn(&Tx<'_>) -> bool,
) -> Result<bool> {
    // The end away from the device, the new pin, and whether the wire starts at the device.
    let ends = |i: usize| -> Option<(Point, Point, bool)> {
        let wire = tx.project().wire(wires[i])?;
        let pin = Endpoint::pin(place.symbol, place.pins[1 - i]);
        let at = |e| tx.project().endpoint_position(e);
        let (from, to) = (at(wire.from)?, at(wire.to)?);
        Some(match wire.from == pin {
            true => (to, from, true),
            false => (from, to, false),
        })
    };
    let (Some(a), Some(b)) = (ends(0), ends(1)) else {
        return Ok(false);
    };
    let halfway =
        |(far, pin, _): (Point, Point, bool)| far.x + ((pin.x - far.x) / 2.0 / GRID).round() * GRID;
    let way = (pin_side(a) + pin_side(b)) / 2.0;
    if way.abs() < 1.0 || (a.0.x - a.1.x).abs() < 2.0 * GRID {
        return Ok(false);
    }
    // From the pin that is farthest from the device outwards to the nearest of the two other ends.
    let start = match way > 0.0 {
        true => a.1.y.min(b.1.y),
        false => a.1.y.max(b.1.y),
    };
    let room = way * (start - a.0.y);
    let steps = (room.min(way * (start - b.0.y)) / GRID) as i32;
    for step in 2..steps - 1 {
        for plain_is_first in [true, false] {
            let level = |by: i32| start - way * f64::from(step + by) * GRID;
            for (i, end) in [(0, a), (1, b)] {
                let (far, pin, reversed) = end;
                let mut route = match (i == 0) == plain_is_first {
                    true => vec![Point::new(far.x, level(0)), Point::new(pin.x, level(0))],
                    false => {
                        let mid = halfway(end);
                        vec![
                            Point::new(far.x, level(1)),
                            Point::new(mid, level(1)),
                            Point::new(mid, level(-1)),
                            Point::new(pin.x, level(-1)),
                        ]
                    }
                };
                if reversed {
                    route.reverse();
                }
                tx.update::<Wire>(wires[i], |w| w.route = route)?;
            }
            if fits(tx) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `1` when the pin of an end lies below the other end, `-1` when above.
fn pin_side((far, pin, _): (Point, Point, bool)) -> f64 {
    (pin.y - far.y).signum()
}

#[cfg(test)]
mod tests {
    use novo_core::{Document, Placement};

    use super::*;
    use crate::edit::{PlaceOptions, place};

    /// A three-pole contact over a three-phase motor, wired straight down.
    fn drawn() -> (Document, SymbolId, SymbolId, Vec<WireId>) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let (all, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut put = |key: &str, y: f64| {
                    let at = Placement::at(Point::new(100.0, y));
                    place(tx, page, c.get(key).unwrap(), at, &PlaceOptions::default())
                };
                let poles = put("iec/contactors/main_3p", 60.0)?;
                let motor = put("iec/motors/motor_3ph", 140.0)?;
                let mut wires = Vec::new();
                for (from, to) in [("2", "U1"), ("4", "V1"), ("6", "W1")] {
                    let pin = |s, name: &str| {
                        let sym = tx.project().symbol(s).unwrap();
                        Endpoint::pin(s, sym.pin_index(name).unwrap())
                    };
                    let (a, b) = (pin(poles, from), pin(motor, to));
                    wires.push(tx.connect(a, b)?);
                }
                for &w in &wires {
                    edit::reroute(tx, w)?;
                }
                Ok((poles, motor, wires))
            })
            .unwrap();
        (doc, all.0, all.1, all.2)
    }

    #[test]
    fn two_phases_change_places_at_the_motor_and_a_second_time_brings_them_back() {
        let c = Catalog::builtin();
        let (mut doc, poles, motor, wires) = drawn();
        let pair = [wires[0], wires[2]];
        let found = places(doc.project(), pair);
        let at: Vec<SymbolId> = found.iter().map(|p| p.symbol).collect();
        assert_eq!(at, [motor, poles], "the motor stands lowest");
        let name = |doc: &Document, w: WireId| -> String {
            let wire = doc.project().wire(w).unwrap();
            let end = wire.ends().into_iter().find_map(|e| match e {
                Endpoint::Pin { symbol, pin } if symbol == motor => Some(pin),
                _ => None,
            });
            let symbol = doc.project().symbol(motor).unwrap();
            symbol.pins[usize::from(end.unwrap())].name.clone()
        };
        let page = doc.project().wire(wires[0]).unwrap().page;
        let before = harm(doc.project(), &c, page);
        doc.transact("swap", |tx| swap(tx, &c, pair, found[0]))
            .unwrap();
        assert_eq!(
            (&*name(&doc, wires[0]), &*name(&doc, wires[2])),
            ("W1", "U1")
        );
        assert_eq!(name(&doc, wires[1]), "V1");
        assert!(harm(doc.project(), &c, page).no_worse_than(&before));
        let back = places(doc.project(), pair)[0];
        doc.transact("swap", |tx| swap(tx, &c, pair, back)).unwrap();
        assert_eq!(
            (&*name(&doc, wires[0]), &*name(&doc, wires[2])),
            ("U1", "W1")
        );
    }

    #[test]
    fn neighbours_under_a_row_of_terminals_cross_too() {
        let c = Catalog::builtin();
        let (mut doc, _, motor, wires) = drawn();
        let (new, _) = doc
            .transact("terminals", |tx| {
                crate::wire_terminals::add(tx, &c, &wires, None)
            })
            .unwrap();
        assert_eq!(new.len(), 3);
        let below: Vec<WireId> = (0..2)
            .flat_map(|p| doc.project().wires_at(Endpoint::pin(motor, p)))
            .collect();
        let pair = [below[0], below[1]];
        let mut at = places(doc.project(), pair);
        at.retain(|p| p.symbol == motor);
        doc.transact("swap", |tx| swap(tx, &c, pair, at[0]))
            .unwrap();
        let columns = |w: WireId| -> Vec<f64> {
            let points = crate::geometry::wire_points(doc.project(), w).unwrap();
            let mut x: Vec<f64> = points.iter().map(|p| p.x).collect();
            x.dedup();
            x
        };
        let (one, other) = (columns(pair[0]), columns(pair[1]));
        assert_eq!(one.first(), other.last(), "{one:?} {other:?}");
        assert_eq!(one.last(), other.first());
        assert_eq!(one.len() + other.len(), 5, "one of them steps halfway");
    }

    #[test]
    fn wires_without_a_device_in_common_are_refused() {
        let c = Catalog::builtin();
        let (mut doc, _, motor, wires) = drawn();
        let place = SwapPlace {
            symbol: motor,
            pins: [0, 1],
        };
        let e = doc.transact("swap", |tx| swap(tx, &c, [wires[0], wires[0]], place));
        assert!(e.unwrap_err().to_string().contains("same device"));
    }
}
