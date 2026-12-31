//! The order of the circuits on a page: one circuit changes places with the one beside it. Each
//! keeps its shape, the space between the two stays what it was, and the texts that stand over or
//! under a circuit go along with it. No wire is cut and no number changes.

use novo_core::{AnyId, Endpoint, ModelError, PageId, Point, Project, Result, Tx};

use crate::catalog::Catalog;
use crate::relocate::Box2;
use crate::tidy_page::{circuits, harm, shift, side_by_side, texts_with};

/// Places are whole steps apart, so what was on the grid stays on it, in mm.
const STEP: f64 = 4.0;

fn refused(reason: &str) -> ModelError {
    ModelError::Refused {
        what: "Circuit order".into(),
        reason: reason.into(),
    }
}

/// The items of a circuit and the space they take.
type Circuit = (Vec<AnyId>, Box2);

/// The circuits that stand side by side with the one of `seeds`, from left to right, and which of
/// them it is.
fn row(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    seeds: &[AnyId],
) -> Option<(Vec<Circuit>, usize)> {
    let all = circuits(project, catalog, page);
    // A wire is part of the circuit its end is in.
    let wired = |id: &AnyId| match id {
        AnyId::Wire(w) => project.wire(*w).and_then(|w| match w.from {
            Endpoint::Pin { symbol, .. } => Some(symbol.into()),
            Endpoint::Junction { junction } => Some(junction.into()),
            Endpoint::Free { .. } => None,
        }),
        other => Some(*other),
    };
    let mine = all.iter().position(|(items, _)| {
        seeds
            .iter()
            .filter_map(wired)
            .any(|seed| items.contains(&seed))
    })?;
    let own = all[mine].1;
    let left = own.0.x;
    let row: Vec<_> = all
        .into_iter()
        .enumerate()
        .filter(|(i, (_, b))| *i == mine || side_by_side(b, &own))
        .map(|(_, c)| c)
        .collect();
    let at = row.iter().position(|(items, b)| {
        b.0.x == left && seeds.iter().filter_map(wired).any(|s| items.contains(&s))
    })?;
    Some((row, at))
}

/// Whether the circuit of `seeds` has another one on its left and on its right.
pub fn neighbours(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    seeds: &[AnyId],
) -> (bool, bool) {
    row(project, catalog, page, seeds)
        .map_or((false, false), |(row, at)| (at > 0, at + 1 < row.len()))
}

/// Exchanges the circuit of `seeds` with the one on its right (`right`) or left. Returns what
/// moved. Refused, with the reason, when there is none or when something would end up on
/// something else.
pub fn exchange(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    seeds: &[AnyId],
    right: bool,
) -> Result<Vec<AnyId>> {
    let project = tx.project();
    let before = harm(project, catalog, page);
    let (row, at) = row(project, catalog, page, seeds)
        .ok_or_else(|| refused("nothing selected that is part of a circuit"))?;
    let first = match right {
        true if at + 1 < row.len() => at,
        false if at > 0 => at - 1,
        true => return Err(refused("this is the last circuit of the row")),
        false => return Err(refused("this is the first circuit of the row")),
    };
    let ((a, a_box), (b, b_box)) = (&row[first], &row[first + 1]);
    let steps = |by: f64| (by / STEP).round() * STEP;
    let moves = [
        (a, a_box, steps(b_box.1.x - a_box.1.x)),
        (b, b_box, steps(a_box.0.x - b_box.0.x)),
    ]
    .map(|(items, drawn, by)| (items.clone(), texts_with(project, page, drawn), by));
    let mut moved = Vec::new();
    for (items, texts, by) in moves {
        shift(tx, &items, &texts, Point::new(by, 0.0))?;
        moved.extend(items);
        moved.extend(texts.into_iter().map(AnyId::Text));
    }
    if !harm(tx.project(), catalog, page).no_worse_than(&before) {
        return Err(refused(
            "the two do not fit in each other's place; Tidy page or Make room first",
        ));
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use novo_core::{Document, Placement, SymbolId, TextContent, TextPlacement};

    use super::*;
    use crate::edit::{PlaceOptions, place};

    /// Three circuits side by side, each a contact over a coil, at these places from the left.
    fn drawn(at: [f64; 3]) -> (Document, PageId, [SymbolId; 3]) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let ((page, coils), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut coils = Vec::new();
                for x in at {
                    let mut put = |key: &str, y: f64| {
                        let at = Placement::at(Point::new(x, y));
                        place(tx, page, c.get(key).unwrap(), at, &PlaceOptions::default())
                    };
                    let contact = put("iec/contacts/no", 60.0)?;
                    let coil = put("iec/coils/relay", 120.0)?;
                    let pin = |s: SymbolId, low: bool| {
                        let sym = tx.project().symbol(s).unwrap();
                        let y = |i: &u16| sym.pin_position(*i).unwrap().y;
                        let mut pins: Vec<u16> = (0..sym.pins.len() as u16).collect();
                        pins.sort_by(|a, b| y(a).total_cmp(&y(b)));
                        Endpoint::pin(s, if low { pins[pins.len() - 1] } else { pins[0] })
                    };
                    let (from, to) = (pin(contact, true), pin(coil, false));
                    tx.connect(from, to)?;
                    coils.push(coil);
                }
                Ok((page, [coils[0], coils[1], coils[2]]))
            })
            .unwrap();
        (doc, page, coils)
    }

    fn places(doc: &Document, coils: &[SymbolId]) -> Vec<f64> {
        let x = |s: &SymbolId| doc.project().symbol(*s).unwrap().placement.origin.x;
        coils.iter().map(x).collect()
    }

    #[test]
    fn a_circuit_changes_places_with_the_one_on_its_right_and_the_third_stays() {
        let c = Catalog::builtin();
        let (mut doc, page, coils) = drawn([60.0, 120.0, 200.0]);
        doc.transact("order", |tx| {
            exchange(tx, &c, page, &[coils[0].into()], true)
        })
        .unwrap();
        let now = places(&doc, &coils);
        assert!(now[1] < now[0] && now[0] < now[2], "{now:?}");
        assert_eq!(now[2], 200.0);
        // Two equal circuits: exactly each other's place, and back again.
        assert_eq!(&now[..2], [120.0, 60.0]);
        doc.transact("order", |tx| {
            exchange(tx, &c, page, &[coils[0].into()], false)
        })
        .unwrap();
        assert_eq!(places(&doc, &coils), [60.0, 120.0, 200.0]);
    }

    #[test]
    fn the_heading_over_a_circuit_goes_along() {
        let c = Catalog::builtin();
        let (mut doc, page, coils) = drawn([60.0, 120.0, 200.0]);
        let heading = doc
            .transact("text", |tx| {
                let at = TextPlacement {
                    offset: Point::new(58.0, 36.0),
                    ..Default::default()
                };
                tx.add_text(
                    page,
                    TextContent::Literal {
                        text: "Pump 1".into(),
                    },
                    at,
                    None,
                )
            })
            .unwrap()
            .0;
        doc.transact("order", |tx| {
            exchange(tx, &c, page, &[coils[0].into()], true)
        })
        .unwrap();
        let at = doc.project().text(heading).unwrap().placement.offset;
        assert_eq!((at.x, at.y), (118.0, 36.0));
    }

    #[test]
    fn the_last_circuit_stays_and_says_why() {
        let c = Catalog::builtin();
        let (mut doc, page, coils) = drawn([60.0, 120.0, 200.0]);
        let seeds = [coils[2].into()];
        assert_eq!(neighbours(doc.project(), &c, page, &seeds), (true, false));
        let e = doc
            .transact("order", |tx| exchange(tx, &c, page, &seeds, true))
            .unwrap_err();
        assert!(e.to_string().contains("last circuit"), "{e}");
        assert_eq!(places(&doc, &coils), [60.0, 120.0, 200.0]);
    }
}
