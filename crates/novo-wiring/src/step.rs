//! One place up or down: a contact, breaker or terminal changes places with its neighbour in the
//! line it stands in. The wires stay where they are drawn and the nets outside the two stay what
//! they were, so only the order of the two changes.

use std::collections::HashMap;

use novo_core::{
    Endpoint, ModelError, Placement, Point, Project, Result, SymbolId, SymbolInstance, Tx, Wire,
    WireId,
};

use crate::catalog::Catalog;
use crate::tidy_page::harm;

const EPS: f64 = 1e-6;

fn refused(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Change the order in a line".into(),
        reason: reason.into(),
    }
}

/// The two rows of connection points of a symbol that stands in one or more lines: pole `i` runs
/// from `first[i]` to `last[i]`.
struct Rows {
    upright: bool,
    first: Vec<(Endpoint, Point)>,
    last: Vec<(Endpoint, Point)>,
}

impl Rows {
    fn along(&self, p: Point) -> f64 {
        if self.upright { p.y } else { p.x }
    }
    fn across(&self, p: Point) -> f64 {
        if self.upright { p.x } else { p.y }
    }
}

fn rows_of(symbol: &SymbolInstance, upright: bool) -> Option<Rows> {
    let mut rows = Rows {
        upright,
        first: Vec::new(),
        last: Vec::new(),
    };
    let pins: Vec<(Endpoint, Point)> = (0..symbol.pins.len() as u16)
        .map(|i| Some((Endpoint::pin(symbol.id, i), symbol.pin_position(i)?)))
        .collect::<Option<_>>()?;
    let along: Vec<f64> = pins.iter().map(|p| rows.along(p.1)).collect();
    let low = along.iter().copied().fold(f64::INFINITY, f64::min);
    let high = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if high - low < EPS {
        return None;
    }
    for (pin, at) in pins.iter().zip(&along) {
        if (at - low).abs() < EPS {
            rows.first.push(*pin);
        } else if (at - high).abs() < EPS {
            rows.last.push(*pin);
        } else {
            return None;
        }
    }
    let key = |p: &(Endpoint, Point)| if upright { p.1.x } else { p.1.y };
    rows.first.sort_by(|a, b| key(a).total_cmp(&key(b)));
    rows.last.sort_by(|a, b| key(a).total_cmp(&key(b)));
    let level = |(a, b): (&(Endpoint, Point), &(Endpoint, Point))| (key(a) - key(b)).abs() < EPS;
    let paired = rows.first.len() == rows.last.len();
    (paired && rows.first.iter().zip(&rows.last).all(level)).then_some(rows)
}

fn rows(project: &Project, symbol: SymbolId) -> Option<Rows> {
    let s = project.symbol(symbol)?;
    rows_of(s, true).or_else(|| rows_of(s, false))
}

/// The other end of a wire.
fn other_end(project: &Project, wire: WireId, end: Endpoint) -> Option<Endpoint> {
    let w = project.wire(wire)?;
    Some(if w.from == end { w.to } else { w.from })
}

/// The symbol that stands next to `symbol` in its line, after it (`on`) or before it, with nothing
/// but a plain wire per pole between the two; else why there is none.
fn neighbour(project: &Project, symbol: SymbolId, on: bool) -> Result<SymbolId> {
    let own = rows(project, symbol)
        .ok_or_else(|| refused("select a symbol that stands in a line, such as a contact"))?;
    let side = if on { &own.last } else { &own.first };
    let mut found: Option<SymbolId> = None;
    let mut meets = Vec::new();
    for (end, at) in side {
        let wires: Vec<WireId> = project.wires_at(*end).collect();
        let [wire] = wires[..] else {
            return Err(refused(match wires.is_empty() {
                true => "nothing is connected on that side",
                false => "the line branches off between the two",
            }));
        };
        let far = other_end(project, wire, *end);
        let Some(Endpoint::Pin { symbol: next, .. }) = far else {
            return Err(refused("the line branches off between the two"));
        };
        if found.is_some_and(|f| f != next) || next == symbol {
            return Err(refused("its poles go to different devices on that side"));
        }
        found = Some(next);
        let there = far.and_then(|e| project.endpoint_position(e));
        if there.is_none_or(|p| (own.across(p) - own.across(*at)).abs() > EPS) {
            return Err(refused("the neighbour does not stand in the same line"));
        }
        meets.extend(far);
    }
    let next = found.ok_or_else(|| refused("nothing is connected on that side"))?;
    let theirs = rows(project, next)
        .filter(|r| r.upright == own.upright && r.first.len() == own.first.len())
        .ok_or_else(|| refused("its neighbour is the end of the line or has other poles"))?;
    let facing = if on { &theirs.first } else { &theirs.last };
    let alone = |(end, _): &(Endpoint, Point)| project.wires_at(*end).count() == 1;
    if !facing.iter().all(|f| meets.contains(&f.0) && alone(f)) {
        return Err(refused("the line branches off between the two"));
    }
    Ok(next)
}

/// Lets `symbol` change places with the next one in its line (`on`: down or to the right) or the
/// one before it. The other symbol is returned.
pub fn step(tx: &mut Tx<'_>, catalog: &Catalog, symbol: SymbolId, on: bool) -> Result<SymbolId> {
    let next = neighbour(tx.project(), symbol, on)?;
    let (a, b) = if on { (symbol, next) } else { (next, symbol) };
    let gone = || refused("the symbol is gone");
    let page = tx.project().symbol(a).ok_or_else(gone)?.page;
    let before = harm(tx.project(), catalog, page);
    let upper = rows(tx.project(), a).ok_or_else(gone)?;
    let lower = rows(tx.project(), b).ok_or_else(gone)?;
    let start = |r: &Rows| r.along(r.first[0].1);
    let end = |r: &Rows| r.along(r.last[0].1);
    if start(&lower) < end(&upper) - EPS {
        return Err(refused("the two do not stand one after the other"));
    }
    // The wires keep their places: what was at one end of the pair is at the other symbol now.
    let mut to: HashMap<Endpoint, Endpoint> = HashMap::new();
    for i in 0..upper.first.len() {
        to.insert(upper.first[i].0, lower.first[i].0);
        to.insert(lower.last[i].0, upper.last[i].0);
        to.insert(upper.last[i].0, lower.last[i].0);
        to.insert(lower.first[i].0, upper.first[i].0);
    }
    let mut wires: Vec<WireId> = to.keys().flat_map(|e| tx.project().wires_at(*e)).collect();
    wires.sort();
    wires.dedup();
    for (id, by) in [
        (a, end(&lower) - end(&upper)),
        (b, start(&upper) - start(&lower)),
    ] {
        let by = match upper.upright {
            true => Point::new(0.0, by),
            false => Point::new(by, 0.0),
        };
        tx.update::<SymbolInstance>(id, |s| {
            s.placement = Placement {
                origin: s.placement.origin + by,
                ..s.placement
            };
        })?;
    }
    for wire in wires {
        tx.update::<Wire>(wire, |w| {
            let new = |e: Endpoint| to.get(&e).copied().unwrap_or(e);
            let between = to.contains_key(&w.from) && to.contains_key(&w.to);
            (w.from, w.to) = (new(w.from), new(w.to));
            // The piece between the two is straight and runs the other way round now.
            if between && w.route.is_empty() {
                std::mem::swap(&mut w.from, &mut w.to);
            }
        })?;
    }
    if !harm(tx.project(), catalog, page).no_worse_than(&before) {
        return Err(refused("the two do not fit the other way round here"));
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use novo_core::Document;

    use super::*;
    use crate::edit::{PlaceOptions, place};

    /// Symbols one under the other from y = 40, wired pole by pole.
    fn line(keys: &[&str]) -> (Document, Vec<SymbolId>) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let ids = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut ids: Vec<SymbolId> = Vec::new();
                for (i, key) in keys.iter().enumerate() {
                    let at = Placement::at(Point::new(100.0, 40.0 + 40.0 * i as f64));
                    let options = PlaceOptions {
                        auto_connect: false,
                        ..PlaceOptions::new()
                    };
                    ids.push(place(tx, page, c.get(key).unwrap(), at, &options)?);
                }
                for pair in ids.windows(2) {
                    let up = rows(tx.project(), pair[0]).unwrap();
                    let down = rows(tx.project(), pair[1]).unwrap();
                    for (a, b) in up.last.iter().zip(&down.first) {
                        tx.connect(a.0, b.0)?;
                    }
                }
                Ok(ids)
            })
            .unwrap()
            .0;
        (doc, ids)
    }

    /// The symbols from the top down along the first pole.
    fn order(doc: &Document, ids: &[SymbolId]) -> Vec<usize> {
        let p = doc.project();
        let mut all: Vec<(f64, usize)> = ids
            .iter()
            .enumerate()
            .map(|(i, s)| (rows(p, *s).unwrap().first[0].1.y, i))
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in all.windows(2) {
            let (up, down) = (ids[pair[0].1], ids[pair[1].1]);
            assert_eq!(neighbour(p, up, true).unwrap(), down, "still one line");
        }
        all.into_iter().map(|x| x.1).collect()
    }

    fn moved(keys: &[&str]) {
        let c = Catalog::builtin();
        let (mut doc, ids) = line(keys);
        let outline = |doc: &Document| {
            let mut points: Vec<_> = doc
                .project()
                .wires()
                .filter_map(|w| crate::geometry::wire_points(doc.project(), w.id))
                .map(|p| format!("{:?}", p))
                .collect();
            points.sort();
            points
        };
        let start = outline(&doc);
        let wires = doc.project().wires().count();
        let mut run = |id: SymbolId, on: bool| {
            doc.transact("step", |tx| step(tx, &c, id, on)).unwrap();
            assert_eq!(doc.project().wires().count(), wires);
            order(&doc, &ids)
        };
        assert_eq!(run(ids[1], true), [0, 2, 1, 3]);
        assert_eq!(run(ids[1], false), [0, 1, 2, 3], "and back");
        assert_eq!(run(ids[1], false), [1, 0, 2, 3]);
        assert_eq!(run(ids[0], false), [0, 1, 2, 3]);
        assert_eq!(outline(&doc), start, "the drawing is as it was");
    }

    #[test]
    fn a_contact_moves_past_its_neighbour_and_back() {
        let [no, nc] = ["iec/contacts/no", "iec/contacts/nc"];
        moved(&[no, nc, no, nc]);
    }

    #[test]
    fn symbols_with_three_poles_move_with_all_their_wires() {
        let [contactor, breaker] = ["iec/contactors/main_3p", "iec/protection/mcb_3p"];
        moved(&[breaker, contactor, breaker, contactor]);
    }

    #[test]
    fn a_branch_between_the_two_or_the_end_of_the_line_is_refused() {
        let c = Catalog::builtin();
        let no = "iec/contacts/no";
        let (mut doc, ids) = line(&[no, no, "iec/coils/relay"]);
        let e = doc
            .transact("step", |tx| step(tx, &c, ids[0], false))
            .unwrap_err();
        assert!(e.to_string().contains("nothing is connected"), "{e}");
        let relay = doc.project().symbol(ids[2]).unwrap().device().unwrap();
        let tag = doc.project().device(relay).unwrap().tag.clone();
        doc.transact("seal in", |tx| {
            crate::parallel::add(tx, &c, &[ids[1]], no, &tag)
        })
        .unwrap();
        let before = doc.project().clone();
        let e = doc
            .transact("step", |tx| step(tx, &c, ids[0], true))
            .unwrap_err();
        assert!(e.to_string().contains("branches off"), "{e}");
        assert_eq!(doc.project().wires().count(), before.wires().count());
    }
}
