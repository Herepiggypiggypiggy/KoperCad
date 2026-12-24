//! G-crane: what a generated crane project must satisfy before anyone opens it. It runs on the
//! default crane (`novo-tests` `crane_gate`, with a count ceiling) and is meant to run on every
//! answer set the configurator can produce (option-matrix lane), so a broken drawing cannot ship
//! for one option and be missed for another.
//!
//! Findings (code, level):
//! - `open-pin` (fail): a pin without a wire, less the spare points a symbol allows.
//! - `wire-overlap` (fail): two wires share a stretch on a drawn page.
//! - `diagonal-wire` (fail): a wire segment that is neither horizontal nor vertical.
//! - `no-incomer` (fail): the project defines no supply potential at all, or the first drawn page
//!   has no main switch or supply terminal.
//! - `unfed-circuit` (fail): a drawn page none of whose nets carries a potential that comes from a
//!   supply (defined by a source or reaching it through switched poles).
//! - `unfed-net` (warn): a net with a device pin on it that carries no potential.
//! - `unfed-circuit` also covers a page that cannot be reached from the incoming supply page over
//!   shared nets or shared potentials.
//! - `outside-frame` (fail): a symbol origin or a wire point lies outside the sheet inside its
//!   frame margin, so the page draws wider or taller than its paper.
//! - `page-order` (warn): a drive power page comes before the supply and distribution pages.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{PageId, PageKind, Point, Project};

use super::report::{Level, Report};

/// What the project is, so page order expectations can differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraneKind {
    Single,
    TwoCranes,
    Tandem,
    /// Additions on an existing control: the supply is the existing control's, not drawn here.
    Addition,
}

/// Margin inside the sheet edge that the frame and title block take, in mm.
const FRAME_MARGIN_MM: f64 = 5.0;

fn drawn_pages(p: &Project) -> Vec<(PageId, String)> {
    p.pages()
        .filter(|pg| !matches!(pg.kind, PageKind::Generated { .. }))
        .filter(|pg| p.symbols().any(|s| s.page == pg.id))
        .map(|pg| (pg.id, format!("{} {}", pg.name, pg.title)))
        .collect()
}

fn diagonal(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() > 0.01 && (a.y - b.y).abs() > 0.01
}

/// Runs the gate on a built crane project.
pub fn crane_project_gate(p: &Project, kind: CraneKind) -> Report {
    let mut r = Report::new("crane");
    let pages = drawn_pages(p);
    let title_of: BTreeMap<PageId, &str> = pages.iter().map(|(i, t)| (*i, t.as_str())).collect();
    let name = |id: PageId| title_of.get(&id).copied().unwrap_or("?");

    // Open pins.
    let mut open = 0usize;
    for pin in p.unconnected_pins() {
        let Some(sym) = p.symbol(pin.symbol) else {
            continue;
        };
        if sym
            .pins
            .get(usize::from(pin.pin))
            .is_some_and(|x| x.optional)
        {
            continue;
        }
        if !title_of.contains_key(&sym.page) {
            continue;
        }
        open += 1;
        let tag = sym
            .device()
            .and_then(|d| p.device(d))
            .map(|d| d.tag.to_string());
        let pin_name = sym.pins.get(usize::from(pin.pin)).map(|x| x.name.as_str());
        r.add(
            "open-pin",
            Level::Fail,
            format!(
                "{}:{} open on page {}",
                tag.as_deref().unwrap_or("?"),
                pin_name.unwrap_or("?"),
                name(sym.page)
            ),
        );
    }

    // Overlaps and diagonal wires.
    let (mut overlaps, mut diagonals) = (0usize, 0usize);
    for (page, _) in &pages {
        for (w, o) in novo_wiring::overlap::page_overlaps(p, *page) {
            overlaps += 1;
            r.add(
                "wire-overlap",
                Level::Fail,
                format!(
                    "wires {w:?} and {:?} share a stretch at ({:.0},{:.0}) on page {}",
                    o.wire,
                    o.from.x,
                    o.from.y,
                    name(*page)
                ),
            );
        }
    }
    for w in p.wires() {
        if !title_of.contains_key(&w.page) {
            continue;
        }
        let Some(points) = novo_wiring::geometry::wire_points(p, w.id) else {
            continue;
        };
        if points.windows(2).any(|s| diagonal(s[0], s[1])) {
            diagonals += 1;
            r.add(
                "diagonal-wire",
                Level::Fail,
                format!(
                    "wire {:?} has a diagonal segment on page {} ({:?})",
                    w.id,
                    name(w.page),
                    points
                        .iter()
                        .map(|q| (q.x.round(), q.y.round()))
                        .collect::<Vec<_>>()
                ),
            );
        }
    }

    // Everything stays inside the sheet frame (page size less the frame margin).
    let mut outside_pages: BTreeMap<PageId, usize> = BTreeMap::new();
    for (page, _) in &pages {
        let Some(pg) = p.page(*page) else { continue };
        let (w, h) = pg.format.size_mm();
        let out = |q: Point| {
            q.x < FRAME_MARGIN_MM
                || q.y < FRAME_MARGIN_MM
                || q.x > w - FRAME_MARGIN_MM
                || q.y > h - FRAME_MARGIN_MM
        };
        let mut bad: Vec<Point> = p
            .symbols()
            .filter(|s| s.page == *page && out(s.placement.origin))
            .map(|s| s.placement.origin)
            .collect();
        let symbols_out = bad.len();
        for x in p.wires().filter(|x| x.page == *page) {
            if let Some(pts) = novo_wiring::geometry::wire_points(p, x.id) {
                bad.extend(pts.into_iter().filter(|q| out(*q)));
            }
        }
        let n = bad.len();
        let (mut max_x, mut max_y) = (0.0_f64, 0.0_f64);
        for q in &bad {
            max_x = max_x.max(q.x);
            max_y = max_y.max(q.y);
        }
        if n > 0 {
            outside_pages.insert(*page, n);
            r.add(
                "outside-frame",
                Level::Fail,
                format!(
                    "{symbols_out} symbols and {} wire points lie outside the {w:.0}x{h:.0} mm frame (reach x {max_x:.0}, y {max_y:.0}) on page {}",
                    n - symbols_out,
                    name(*page)
                ),
            );
        }
    }

    // Feeding: every drawn page must see a supplied potential, and the project must have one.
    let net = p.netlist();
    if kind != CraneKind::Addition && net.nets().iter().all(|n| n.defined.is_empty()) {
        r.add(
            "no-incomer",
            Level::Fail,
            "no net defines a supply potential".into(),
        );
    }
    let mut unfed_pages = 0usize;
    // Pages are linked by a shared net (interruption points, same-name terminals) or by a shared
    // potential (the rails named in the project).
    let mut link: BTreeMap<PageId, BTreeSet<PageId>> = BTreeMap::new();
    let mut by_potential: BTreeMap<novo_core::PotentialId, BTreeSet<PageId>> = BTreeMap::new();
    for n in net.nets() {
        let on = net.pages_of_net(p, n.id);
        for a in &on {
            for b in &on {
                if a != b {
                    link.entry(*a).or_default().insert(*b);
                }
            }
            for pot in &n.potentials {
                by_potential.entry(*pot).or_default().insert(*a);
            }
        }
    }
    for pages_with in by_potential.values() {
        for a in pages_with {
            for b in pages_with {
                if a != b {
                    link.entry(*a).or_default().insert(*b);
                }
            }
        }
    }
    let supply_page = pages
        .iter()
        .find(|(_, t)| {
            let t = t.to_lowercase();
            ["incoming", "supply", "main switch"]
                .iter()
                .any(|w| t.contains(w))
        })
        .map(|(i, _)| *i);
    let mut fed_pages: BTreeSet<PageId> = BTreeSet::new();
    if let Some(start) = supply_page {
        let mut stack = vec![start];
        while let Some(x) = stack.pop() {
            if fed_pages.insert(x) {
                stack.extend(link.get(&x).into_iter().flatten().copied());
            }
        }
    }
    for (page, _) in &pages {
        let mut any_pin = false;
        let mut fed = false;
        let mut unfed_nets = 0usize;
        for n in net.nets() {
            if !net.pages_of_net(p, n.id).contains(page) {
                continue;
            }
            let has_pin = n.endpoints.iter().any(|e| e.as_pin().is_some());
            if !has_pin {
                continue;
            }
            // A net of nothing but spare pins (the unwired optional pins a symbol allows, as in the
            // open-pin check above) is no circuit: it has no wire to carry a potential.
            let only_spare = n.endpoints.iter().filter_map(|e| e.as_pin()).all(|r| {
                p.symbol(r.symbol)
                    .and_then(|s| s.pins.get(usize::from(r.pin)))
                    .is_some_and(|x| x.optional)
            });
            if only_spare {
                continue;
            }
            any_pin = true;
            if n.potentials.is_empty() {
                unfed_nets += 1;
            } else {
                fed = true;
            }
        }
        if any_pin && !fed {
            unfed_pages += 1;
            r.add(
                "unfed-circuit",
                Level::Fail,
                format!(
                    "no net on page {} carries a supplied potential",
                    name(*page)
                ),
            );
        } else if supply_page.is_some() && !fed_pages.contains(page) {
            unfed_pages += 1;
            r.add(
                "unfed-circuit",
                Level::Fail,
                format!(
                    "page {} is not connected to the incoming supply page",
                    name(*page)
                ),
            );
        } else if unfed_nets > 0 {
            r.add(
                "unfed-net",
                Level::Warn,
                format!(
                    "{unfed_nets} nets without potential on page {}",
                    name(*page)
                ),
            );
        }
    }

    // Page order: the supply and distribution come before the drive pages.
    let pos = |words: &[&str]| {
        pages.iter().position(|(_, t)| {
            let t = t.to_lowercase();
            words.iter().any(|w| t.contains(w))
        })
    };
    let supply = pos(&["incoming", "supply", "distribution", "main switch"]);
    let drive = pos(&["travel", "hoist", "slewing"]);
    match (supply, drive, kind) {
        (None, _, CraneKind::Addition) => {}
        (None, _, _) => r.add("no-incomer", Level::Fail, "no incoming supply page".into()),
        (Some(s), Some(d), _) if s > d => r.add(
            "page-order",
            Level::Warn,
            format!(
                "supply page {} comes after drive page {}",
                pages[s].1, pages[d].1
            ),
        ),
        _ => {}
    }

    r.metrics.push(("pages", pages.len().to_string()));
    r.metrics.push(("open", open.to_string()));
    r.metrics.push(("overlaps", overlaps.to_string()));
    r.metrics.push(("diagonals", diagonals.to_string()));
    r.metrics.push(("outside", outside_pages.len().to_string()));
    r.metrics.push(("unfed", unfed_pages.to_string()));
    r
}
