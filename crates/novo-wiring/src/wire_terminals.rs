//! Terminals in wires: every selected wire gets a terminal of one strip, all at one height, with
//! the numbers going up from left to right. A wire on earth gets an earth terminal.

use novo_core::{
    DeviceId, Document, Endpoint, ModelError, PageId, Placement, Point, Project, Result, Rotation,
    SymbolId, SymbolRole, Tx, WireId,
};
use novo_symbols::GRID;

use crate::catalog::Catalog;
use crate::edit::{PlaceOptions, place};
use crate::geometry::wire_points;
use crate::potential::draws_as_earth;
use crate::tidy_page::harm;

const TERMINAL: &str = "iec/terminals/terminal";
const TERMINAL_PE: &str = "iec/terminals/terminal_pe";
const EPS: f64 = 1e-6;
/// Wire that stays on each side of a terminal, for its number, in mm.
const LEAD: f64 = 8.0;

fn refused(reason: &str) -> ModelError {
    ModelError::Refused {
        what: "Terminals in wires".into(),
        reason: reason.into(),
    }
}

/// Where the row goes: every wire crosses the line at `at`.
struct Row {
    page: PageId,
    /// The wires run from left to right, so the terminals stand under each other.
    level: bool,
    /// Each wire with its place across, in order.
    wires: Vec<(WireId, f64)>,
    /// The part all of them share.
    from: f64,
    to: f64,
}

/// The straight pieces of `wire` as (across, from, to).
fn pieces(project: &Project, wire: WireId, level: bool) -> Vec<(f64, f64, f64)> {
    let points = wire_points(project, wire).unwrap_or_default();
    let turn = |p: Point| if level { (p.y, p.x) } else { (p.x, p.y) };
    points
        .windows(2)
        .map(|p| (turn(p[0]), turn(p[1])))
        .filter(|(a, b)| (a.0 - b.0).abs() < EPS && (a.1 - b.1).abs() > EPS)
        .map(|(a, b)| (a.0, a.1.min(b.1), a.1.max(b.1)))
        .collect()
}

/// The longest stretch that one straight piece of every wire has in common.
fn row(project: &Project, wires: &[WireId]) -> Option<Row> {
    let page = project.wire(*wires.first()?)?.page;
    let same = |w: &WireId| project.wire(*w).is_some_and(|w| w.page == page);
    if !wires.iter().all(same) {
        return None;
    }
    let mut best: Option<Row> = None;
    for level in [false, true] {
        for seed in pieces(project, wires[0], level) {
            let (mut from, mut to) = (seed.1, seed.2);
            let mut out = vec![(wires[0], seed.0)];
            for &wire in &wires[1..] {
                let share = |p: &(f64, f64, f64)| p.2.min(to) - p.1.max(from);
                let longest = pieces(project, wire, level)
                    .into_iter()
                    .max_by(|a, b| share(a).total_cmp(&share(b)));
                let Some(piece) = longest.filter(|p| share(p) > EPS) else {
                    break;
                };
                (from, to) = (from.max(piece.1), to.min(piece.2));
                out.push((wire, piece.0));
            }
            let longer = best.as_ref().is_none_or(|b| to - from > b.to - b.from);
            if out.len() == wires.len() && longer {
                out.sort_by(|a, b| a.1.total_cmp(&b.1));
                best = Some(Row {
                    page,
                    level,
                    wires: out,
                    from,
                    to,
                });
            }
        }
    }
    best
}

/// Draws the row with its middle at `at`; the new terminals.
fn draw(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    row: &Row,
    strip: Option<DeviceId>,
    at: f64,
) -> Result<Vec<SymbolId>> {
    let mut strip = strip;
    let mut out = Vec::new();
    for &(wire, across) in &row.wires {
        let nets = tx.project().netlist();
        let earth = tx
            .project()
            .wire(wire)
            .and_then(|w| nets.net_of_wire(w))
            .is_some_and(|n| {
                let potentials = nets.net(n).potentials.iter();
                potentials
                    .filter_map(|p| tx.project().potential(*p))
                    .any(|p| draws_as_earth(p.kind))
            });
        let symbol = catalog
            .get(if earth { TERMINAL_PE } else { TERMINAL })
            .ok_or_else(|| refused("the symbol library has no terminal"))?;
        let origin = match row.level {
            true => Point::new(at, across),
            false => Point::new(across, at),
        };
        let placement = Placement {
            origin,
            rotation: if row.level {
                Rotation::R90
            } else {
                Rotation::R0
            },
            mirrored: false,
        };
        let options = PlaceOptions {
            strip,
            ..PlaceOptions::new()
        };
        let id = place(tx, row.page, symbol, placement, &options)?;
        let placed = tx.project().symbol(id);
        if strip.is_none() {
            strip = placed.and_then(|s| match &s.role {
                SymbolRole::Terminal { terminals } => {
                    Some(tx.project().terminal(*terminals.first()?)?.strip)
                }
                _ => None,
            });
        }
        let pins = placed.map_or(0, |s| s.pins.len()) as u16;
        let ends = (0..pins)
            .filter(|p| {
                tx.project()
                    .wires_at(Endpoint::pin(id, *p))
                    .next()
                    .is_some()
            })
            .count();
        if ends < 2 {
            return Err(refused("a terminal does not land in its wire"));
        }
        out.push(id);
    }
    Ok(out)
}

/// Puts a terminal of `strip` (`None`: the strip beside them, else a new one) in each of `wires`,
/// in one row as near to the middle of the wires as nothing is in the way. The new terminals from
/// left to right, or from top to bottom.
pub fn add(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    wires: &[WireId],
    strip: Option<DeviceId>,
) -> Result<Vec<SymbolId>> {
    if wires.is_empty() {
        return Err(refused("select one or more wires first"));
    }
    if let Some(cable) = wires
        .iter()
        .find_map(|&w| crate::link_wire::cable_of(tx.project(), w))
    {
        return Err(refused(&format!(
            "a wire is a core of cable {cable}. Take the core off first"
        )));
    }
    let row = row(tx.project(), wires)
        .ok_or_else(|| refused("these wires have no straight piece side by side"))?;
    let before = harm(tx.project(), catalog, row.page);
    let (from, to) = (row.from + LEAD, row.to - LEAD);
    let middle = ((from + to) / 2.0 / GRID).round() * GRID;
    let steps = ((to - from) / 2.0 / GRID).ceil().max(0.0) as i32;
    for step in (0..=steps).flat_map(|s| [s, -s]).skip(1) {
        let at = middle + f64::from(step) * GRID;
        if at < from - EPS || at > to + EPS {
            continue;
        }
        let mut probe = Document::new(tx.project().clone());
        let tried = probe.transact("probe", |tx| draw(tx, catalog, &row, strip, at));
        if tried.is_ok() && harm(probe.project(), catalog, row.page).no_worse_than(&before) {
            return draw(tx, catalog, &row, strip, at);
        }
    }
    Err(refused(
        "there is no room for a row of terminals in these wires; Make room first",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A three-pole contact over a three-phase motor, `apart` mm, wired straight down.
    fn drawn(apart: f64) -> (Document, Vec<WireId>) {
        let c = Catalog::builtin();
        let mut doc = Document::new(Project::new("P"));
        let (wires, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let mut put = |key: &str, y: f64| {
                    let at = Placement::at(Point::new(100.0, y));
                    place(tx, page, c.get(key).unwrap(), at, &PlaceOptions::default())
                };
                let poles = put("iec/contactors/main_3p", 60.0)?;
                let motor = put("iec/motors/motor_3ph", 60.0 + apart)?;
                [("6", "W1"), ("2", "U1"), ("4", "V1")]
                    .into_iter()
                    .map(|(from, to)| {
                        let pin = |s, name: &str| {
                            let sym = tx.project().symbol(s).unwrap();
                            Endpoint::pin(s, sym.pin_index(name).unwrap())
                        };
                        let ends = (pin(poles, from), pin(motor, to));
                        tx.connect_on(page, ends.0, ends.1)
                    })
                    .collect::<Result<Vec<_>>>()
            })
            .unwrap();
        (doc, wires)
    }

    #[test]
    fn three_wires_get_terminals_one_to_three_of_one_strip_in_a_row() {
        let c = Catalog::builtin();
        let (mut doc, wires) = drawn(80.0);
        let (new, _) = doc
            .transact("terminals", |tx| add(tx, &c, &wires, None))
            .unwrap();
        let p = doc.project();
        let found: Vec<(f64, f64, String, DeviceId)> = new
            .iter()
            .map(|id| {
                let s = p.symbol(*id).unwrap();
                let SymbolRole::Terminal { terminals } = &s.role else {
                    panic!("a terminal")
                };
                let t = p.terminal(terminals[0]).unwrap();
                let at = s.placement.origin;
                (at.x, at.y, t.name.clone(), t.strip)
            })
            .collect();
        let names: Vec<&str> = found.iter().map(|f| f.2.as_str()).collect();
        assert_eq!(names, ["1", "2", "3"]);
        assert!(found[0].0 < found[1].0 && found[1].0 < found[2].0);
        assert!(found.iter().all(|f| f.1 == found[0].1 && f.3 == found[0].3));
        assert_eq!(p.wires().count(), 6, "each wire is two now");
    }

    #[test]
    fn no_room_is_said_and_nothing_is_drawn() {
        let c = Catalog::builtin();
        let (mut doc, wires) = drawn(28.0);
        let before = doc.project().symbols().count();
        let e = doc
            .transact("terminals", |tx| add(tx, &c, &wires, None))
            .unwrap_err();
        assert!(
            e.to_string().contains("room") || e.to_string().contains("straight"),
            "{e}"
        );
        assert_eq!(doc.project().symbols().count(), before);
    }
}
