//! Connect in a row: the same connection point of several devices becomes one net, from each device
//! to the next, such as A2 of every coil or 13 of every contact behind one supply.

use std::collections::BTreeSet;

use novo_core::{Endpoint, ModelError, Point, Project, Result, SymbolId, Tx};

use crate::edit::draw_wire;
use crate::geometry::Target;

/// A connection point all the devices have.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// `A2`, or `Top` and `Bottom` for devices whose points have different names.
    pub name: String,
    /// One point of each device, in the order they stand on the page.
    pub points: Vec<Endpoint>,
    /// The wires it takes: points that are one net already need none.
    pub wires: usize,
}

fn refused(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Connect in a row".into(),
        reason: reason.into(),
    }
}

/// The symbols in the order they stand: from left to right, or from top to bottom for a column.
fn in_order(project: &Project, symbols: &[SymbolId]) -> Vec<SymbolId> {
    let mut at: Vec<(SymbolId, Point)> = symbols
        .iter()
        .filter_map(|s| Some((*s, project.symbol(*s)?.placement.origin)))
        .collect();
    let span = |f: fn(&Point) -> f64| {
        let all = at.iter().map(|(_, p)| f(p));
        all.clone().fold(f64::MIN, f64::max) - all.fold(f64::MAX, f64::min)
    };
    let column = span(|p| p.y) > span(|p| p.x);
    at.sort_by(|(_, a), (_, b)| match column {
        true => a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)),
        false => a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)),
    });
    at.into_iter().map(|(s, _)| s).collect()
}

/// What the symbols can be connected at: every point name they share, then the top and the bottom
/// points when each symbol has just one there. Empty for fewer than two symbols on one page.
pub fn rows(project: &Project, symbols: &[SymbolId]) -> Vec<Row> {
    let mut rows = shared_points(project, symbols);
    rows.retain(|r| r.points.len() > 1);
    rows
}

/// The same for one symbol or more: what [`crate::supply`] can be drawn at.
pub fn shared_points(project: &Project, symbols: &[SymbolId]) -> Vec<Row> {
    let symbols = in_order(project, symbols);
    let placed: Vec<_> = symbols.iter().filter_map(|s| project.symbol(*s)).collect();
    let one_page = placed.windows(2).all(|w| w[0].page == w[1].page);
    if placed.is_empty() || !one_page {
        return Vec::new();
    }
    let nets = project.netlist();
    let mut out: Vec<Row> = Vec::new();
    let mut add = |name: String, points: Vec<Endpoint>| {
        if out.iter().any(|r| r.points == points) {
            return;
        }
        let wires = points
            .windows(2)
            .filter(|w| nets.net_of(w[0]).is_none() || nets.net_of(w[0]) != nets.net_of(w[1]))
            .count();
        out.push(Row {
            name,
            points,
            wires,
        });
    };
    let mut seen = BTreeSet::new();
    for pin in &placed[0].pins {
        if pin.name.is_empty() || !seen.insert(pin.name.clone()) {
            continue;
        }
        let points: Option<Vec<Endpoint>> = placed
            .iter()
            .map(|s| {
                let at = s.pins.iter().position(|p| p.name == pin.name)?;
                Some(Endpoint::pin(s.id, at as u16))
            })
            .collect();
        if let Some(points) = points {
            add(pin.name.clone(), points);
        }
    }
    for (name, side) in [("Top", -1.0), ("Bottom", 1.0)] {
        let points: Option<Vec<Endpoint>> = placed
            .iter()
            .map(|s| {
                // Above or below the middle of its points: the origin can be anywhere.
                let heights = (0..s.pins.len() as u16).filter_map(|i| Some(s.pin_position(i)?.y));
                let (low, high) =
                    heights.fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(y), h.max(y)));
                let middle = (low + high) / 2.0;
                let mut on_side = (0..s.pins.len() as u16).filter(|i| {
                    s.pin_position(*i)
                        .is_some_and(|p| (p.y - middle) * side > 0.5)
                });
                let first = on_side.next()?;
                on_side
                    .next()
                    .is_none()
                    .then_some(Endpoint::pin(s.id, first))
            })
            .collect();
        if let Some(points) = points {
            add(name.to_owned(), points);
        }
    }
    out
}

/// Draws the wires of `row`; how many. Refused when that would join two different potentials.
pub fn connect(tx: &mut Tx<'_>, row: &Row) -> Result<usize> {
    let nets = tx.project().netlist();
    let feeds: BTreeSet<_> = row
        .points
        .iter()
        .filter_map(|p| nets.net_of(*p))
        .map(|n| nets.net(n))
        .flat_map(|n| n.defined.iter().copied())
        .collect();
    if feeds.len() > 1 {
        let names: Vec<String> = feeds
            .iter()
            .filter_map(|p| Some(tx.project().potential(*p)?.name.clone()))
            .collect();
        return Err(refused(format!("that would short {}", names.join(" and "))));
    }
    let mut drawn = 0;
    for pair in row.points.windows(2) {
        let project = tx.project();
        let nets = project.netlist();
        let net = nets.net_of(pair[0]);
        if net.is_some() && net == nets.net_of(pair[1]) {
            continue;
        }
        let place = |e: Endpoint| project.endpoint_position(e);
        let (Some(a), Some(b)) = (place(pair[0]), place(pair[1])) else {
            return Err(refused("a connection point is gone"));
        };
        let page = match pair[0] {
            Endpoint::Pin { symbol, .. } => project.symbol(symbol).map(|s| s.page),
            _ => None,
        };
        let page = page.ok_or_else(|| refused("a device is gone"))?;
        draw_wire(
            tx,
            page,
            Target::Endpoint(pair[0], a),
            &[],
            Target::Endpoint(pair[1], b),
        )?;
        drawn += 1;
    }
    Ok(drawn)
}

#[cfg(test)]
mod tests {
    use novo_core::{DeviceTag, Document, Placement};

    use super::*;
    use crate::catalog::Catalog;
    use crate::edit::{PlaceOptions, place};

    fn drawn(parts: &[(&str, &str, f64, f64)]) -> (Document, Vec<SymbolId>) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let ids = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut ids = Vec::new();
                for (key, tag, x, y) in parts {
                    let options = PlaceOptions {
                        parent: Some(DeviceTag::parse(tag)?),
                        ..PlaceOptions::default()
                    };
                    let at = Placement::at(Point::new(*x, *y));
                    ids.push(place(tx, page, c.get(key).unwrap(), at, &options)?);
                }
                Ok(ids)
            })
            .unwrap()
            .0;
        (doc, ids)
    }

    #[test]
    fn a2_of_three_coils_becomes_one_net_from_left_to_right() {
        let coil = "iec/coils/relay";
        let (mut doc, ids) = drawn(&[
            (coil, "-K3", 160.0, 120.0),
            (coil, "-K1", 80.0, 120.0),
            (coil, "-K2", 120.0, 120.0),
        ]);
        let found = rows(doc.project(), &ids);
        let names: Vec<&str> = found.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["A1", "A2"], "top and bottom are the same points");
        let a2 = &found[1];
        assert_eq!(a2.wires, 2);
        let order: Vec<SymbolId> = a2
            .points
            .iter()
            .filter_map(|e| match e {
                Endpoint::Pin { symbol, .. } => Some(*symbol),
                _ => None,
            })
            .collect();
        assert_eq!(order, [ids[1], ids[2], ids[0]]);
        doc.transact("row", |tx| connect(tx, a2)).unwrap();
        let p = doc.project();
        assert_eq!(p.wires().count(), 2);
        let nets = p.netlist();
        let one: BTreeSet<_> = a2.points.iter().map(|e| nets.net_of(*e)).collect();
        assert_eq!(one.len(), 1);
        assert_eq!(rows(p, &ids)[1].wires, 0, "nothing left to connect");
    }

    #[test]
    fn devices_with_other_point_names_connect_at_the_top_or_the_bottom() {
        let (doc, ids) = drawn(&[
            ("iec/contacts/no", "-S1", 80.0, 120.0),
            ("iec/coils/relay", "-K1", 120.0, 120.0),
        ]);
        let names: Vec<String> = rows(doc.project(), &ids)
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, ["Top", "Bottom"]);
        assert!(rows(doc.project(), &ids[..1]).is_empty());
    }
}
