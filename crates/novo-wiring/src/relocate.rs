//! Moving a circuit to another page.
//!
//! [`gather`] works out what goes along (the selection, or everything that is wired to it on its
//! page) and which wires cross over; [`relocate`] moves it to a free place on the other page. A
//! crossing wire is cut: each half ends in an interruption point with the same name, so the
//! connection stays what it was and the cross references follow from the names. Devices keep their
//! ids, so the contacts of a coil that moved print the new page by themselves.

use std::collections::BTreeSet;

use novo_core::{
    AnyId, Endpoint, ModelError, PageId, Placement, Point, Project, Result, Rotation, SymbolId, Tx,
    Wire, WireId,
};
use novo_symbols::Symbol;

use crate::catalog::Catalog;
use crate::edit::{PlaceOptions, place};
use crate::geometry::wire_points;
use crate::row::{SheetSize, bounds_on_page, off_sheet};

const INTERRUPTION: &str = "iec/connectivity/interruption_point";
/// Wire between a cut end and its interruption point, tried in order, in mm.
const STUBS: [f64; 5] = [8.0, 12.0, 16.0, 24.0, 32.0];
/// How far an interruption point reaches past its pin, with its name, in mm.
const ARROW: f64 = 12.0;
/// Clear space round a circuit: room for the tags beside its symbols, in mm.
const CLEAR: Point = Point { x: 10.0, y: 4.0 };
/// Steps of the search for a free place, in mm.
const STEP: f64 = 4.0;

pub(crate) type Box2 = (Point, Point);

/// What moves, and what that cuts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Circuit {
    /// The page it is on now.
    pub page: Option<PageId>,
    /// The symbols, junctions and free texts that move.
    pub items: Vec<AnyId>,
    /// The wires that join a moved part to one that stays.
    pub crossings: Vec<WireId>,
}

impl Circuit {
    pub fn symbols(&self) -> impl Iterator<Item = SymbolId> + '_ {
        self.items.iter().filter_map(|id| match *id {
            AnyId::Symbol(s) => Some(s),
            _ => None,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// What [`relocate`] did.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub offset: Point,
    /// The names of the interruption points that carry the cut wires.
    pub links: Vec<String>,
    /// Everything that is on the new page now, to select it.
    pub items: Vec<AnyId>,
}

pub(crate) fn owner(end: Endpoint) -> Option<AnyId> {
    match end {
        Endpoint::Pin { symbol, .. } => Some(symbol.into()),
        Endpoint::Junction { junction } => Some(junction.into()),
        Endpoint::Free { .. } => None,
    }
}

/// What goes along when `seeds` move to another page. With `whole`, everything on the page that is
/// wired to a seed, directly or through other parts. Without it, the seeds themselves with the
/// wires between them, and the junctions that would be left with nothing that stays.
///
/// Seeds of more than one page: only those on the page of the first count.
pub fn gather(project: &Project, seeds: &[AnyId], whole: bool) -> Circuit {
    let page_of = |id: AnyId| match id {
        AnyId::Symbol(s) => project.symbol(s).map(|s| s.page),
        AnyId::Junction(j) => project.junction(j).map(|j| j.page),
        AnyId::Wire(w) => project.wire(w).map(|w| w.page),
        AnyId::Text(t) => project.text(t).map(|t| t.page),
        _ => None,
    };
    let Some(page) = seeds.iter().find_map(|&id| page_of(id)) else {
        return Circuit::default();
    };
    let wires: Vec<&Wire> = project.wires().filter(|w| w.page == page).collect();
    let mut nodes: BTreeSet<AnyId> = BTreeSet::new();
    let mut texts: Vec<AnyId> = Vec::new();
    for &id in seeds.iter().filter(|&&id| page_of(id) == Some(page)) {
        match id {
            AnyId::Symbol(_) | AnyId::Junction(_) => {
                nodes.insert(id);
            }
            AnyId::Text(_) => texts.push(id),
            // A wire names the circuit it is in; on its own it cannot move without its ends.
            AnyId::Wire(w) => {
                if let Some(w) = project.wire(w) {
                    nodes.extend(w.ends().into_iter().filter_map(owner));
                }
            }
            _ => {}
        }
    }
    if whole {
        loop {
            let before = nodes.len();
            for w in &wires {
                let ends: Vec<AnyId> = w.ends().into_iter().filter_map(owner).collect();
                if ends.iter().any(|e| nodes.contains(e)) {
                    nodes.extend(ends);
                }
            }
            if nodes.len() == before {
                break;
            }
        }
    } else {
        // A junction all of whose wires lead to moved parts goes along.
        loop {
            let ready: Vec<AnyId> = project
                .page_contents(page)
                .junctions
                .into_iter()
                .map(AnyId::from)
                .filter(|j| !nodes.contains(j))
                .filter(|&j| {
                    let mut others = wires
                        .iter()
                        .filter(|w| w.ends().into_iter().filter_map(owner).any(|e| e == j))
                        .flat_map(|w| w.ends())
                        .filter_map(owner)
                        .filter(|e| *e != j)
                        .peekable();
                    others.peek().is_some() && others.all(|e| nodes.contains(&e))
                })
                .collect();
            if ready.is_empty() {
                break;
            }
            nodes.extend(ready);
        }
    }
    let crossings = wires
        .iter()
        .filter(|w| {
            let mut ends = w.ends().into_iter().filter_map(owner);
            let (a, b) = (ends.next(), ends.next());
            matches!((a, b), (Some(a), Some(b)) if nodes.contains(&a) != nodes.contains(&b))
        })
        .map(|w| w.id)
        .collect();
    Circuit {
        page: Some(page),
        items: nodes.into_iter().chain(texts).collect(),
        crossings,
    }
}

/// `seeds` and everything on their page from their left edge on: what moves when a full page is
/// split there. A part counts by its middle, so one that only reaches over the edge stays.
pub fn onward(project: &Project, catalog: &Catalog, seeds: &[AnyId]) -> Vec<AnyId> {
    let Some(page) = gather(project, seeds, false).page else {
        return Vec::new();
    };
    let Some((left, _)) = crate::make_room::sides_of(project, catalog, seeds, true) else {
        return seeds.to_vec();
    };
    let on_page = project.page_contents(page);
    let mut out: BTreeSet<AnyId> = seeds.iter().copied().collect();
    out.extend(
        on_page
            .symbols
            .iter()
            .filter(|&&s| {
                symbol_box(project, catalog, s).is_some_and(|(a, b)| (a.x + b.x) / 2.0 >= left)
            })
            .map(|&s| AnyId::from(s)),
    );
    out.extend(
        on_page
            .junctions
            .iter()
            .filter(|&&j| project.junction(j).is_some_and(|j| j.position.x >= left))
            .map(|&j| AnyId::from(j)),
    );
    // A text that belongs to a part goes with it.
    out.extend(
        on_page
            .texts
            .iter()
            .filter(|&&t| {
                project
                    .text(t)
                    .is_some_and(|text| text.attached_to.is_none())
                    && project.text_position(t).is_some_and(|at| at.x >= left)
            })
            .map(|&t| AnyId::from(t)),
    );
    out.into_iter().collect()
}

pub(crate) fn overlap(a: &Box2, b: &Box2) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

fn union(a: Option<Box2>, b: Box2) -> Box2 {
    a.map_or(b, |a| {
        (
            Point::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)),
            Point::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)),
        )
    })
}

fn spanned(points: &[Point]) -> Option<Box2> {
    points.iter().fold(None, |b, &p| Some(union(b, (p, p))))
}

pub(crate) fn symbol_box(project: &Project, catalog: &Catalog, id: SymbolId) -> Option<Box2> {
    let s = project.symbol(id)?;
    let pins: Vec<Point> = (0..s.pins.len())
        .filter_map(|p| s.pin_position(p as u16))
        .collect();
    match catalog.get(&s.symbol.0) {
        Some(def) => Some(union(spanned(&pins), bounds_on_page(def, &s.placement))),
        None => spanned(&pins).or(Some((s.placement.origin, s.placement.origin))),
    }
}

/// The box of `circuit` as drawn, with room for the points its cut wires end in.
pub fn extent(project: &Project, catalog: &Catalog, circuit: &Circuit) -> Option<(Point, Point)> {
    let moved: BTreeSet<AnyId> = circuit.items.iter().copied().collect();
    let mut all: Option<Box2> = None;
    for id in &circuit.items {
        let b = match *id {
            AnyId::Symbol(s) => symbol_box(project, catalog, s),
            AnyId::Junction(j) => project.junction(j).map(|j| (j.position, j.position)),
            _ => None,
        };
        if let Some(b) = b {
            all = Some(union(all, b));
        }
    }
    for w in project.wires().filter(|w| Some(w.page) == circuit.page) {
        let inside = |e: Endpoint| owner(e).is_none_or(|o| moved.contains(&o));
        let touches = w
            .ends()
            .into_iter()
            .filter_map(owner)
            .any(|o| moved.contains(&o));
        if !touches {
            continue;
        }
        if inside(w.from) && inside(w.to) {
            if let Some(b) = wire_points(project, w.id).as_deref().and_then(spanned) {
                all = Some(union(all, b));
            }
        } else if let Some((at, towards)) = cut_end(project, w, |o| moved.contains(&o)) {
            let far = STUBS[0] + ARROW;
            let tip = Point::new(at.x + towards.x * far, at.y + towards.y * far);
            all = Some(union(all, union(Some((at, at)), (tip, tip))));
        }
    }
    all
}

/// The end of `wire` whose owner is `on_this_side`, and the direction the wire leaves it in.
pub(crate) fn cut_end(
    project: &Project,
    wire: &Wire,
    on_this_side: impl Fn(AnyId) -> bool,
) -> Option<(Point, Point)> {
    let mut points = wire_points(project, wire.id)?;
    if !owner(wire.from).is_some_and(&on_this_side) {
        points.reverse();
    }
    let at = *points.first()?;
    let next = points
        .iter()
        .find(|p| (p.x - at.x).abs() > 1e-6 || (p.y - at.y).abs() > 1e-6)?;
    let (dx, dy) = (next.x - at.x, next.y - at.y);
    let towards = if dx.abs() > dy.abs() {
        Point::new(dx.signum(), 0.0)
    } else {
        Point::new(0.0, dy.signum())
    };
    Some((at, towards))
}

/// The nearest shift that puts `circuit` (`extent` mm) on free sheet of `page`.
fn free_place(project: &Project, catalog: &Catalog, page: PageId, extent: Box2) -> Option<Point> {
    let sheet = SheetSize::of(project, page)?;
    let size = sheet.page;
    let contents = project.page_contents(page);
    let mut taken: Vec<Box2> = contents
        .symbols
        .iter()
        .filter_map(|&s| symbol_box(project, catalog, s))
        .collect();
    for &w in &contents.wires {
        taken.extend(
            wire_points(project, w)
                .unwrap_or_default()
                .windows(2)
                .filter_map(spanned),
        );
    }
    let (lo, hi) = extent;
    let fits = |by: Point| {
        let at = (lo + by, hi + by);
        if off_sheet(sheet, at).is_some() {
            return false;
        }
        let padded = (
            Point::new(at.0.x - CLEAR.x, at.0.y - CLEAR.y),
            Point::new(at.1.x + CLEAR.x, at.1.y + CLEAR.y),
        );
        !taken.iter().any(|t| overlap(&padded, t))
    };
    // Whole steps, so what was on the grid stays on it.
    let steps = |room: f64| (room / STEP).ceil().clamp(0.0, 400.0) as i32;
    let (nx, ny) = (steps(size.0), steps(size.1));
    let mut shifts: Vec<(i32, i32)> = (-ny..=ny)
        .flat_map(|y| (-nx..=nx).map(move |x| (x, y)))
        .collect();
    // The place it had is the best one; the same height is worth more than the same column, since
    // rungs start at the same height on every page.
    shifts.sort_by_key(|(x, y)| x * x + 4 * y * y);
    shifts
        .into_iter()
        .map(|(x, y)| Point::new(f64::from(x) * STEP, f64::from(y) * STEP))
        .find(|by| fits(*by))
}

fn refused(reason: impl Into<String>) -> ModelError {
    ModelError::Refused {
        what: "Move to page".into(),
        reason: reason.into(),
    }
}

/// The shortest straight piece of wire from `end` after which `symbol` stands free at `spot(gap)`.
pub(crate) fn free_gap(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    symbol: &Symbol,
    end: Endpoint,
    spot: &dyn Fn(f64) -> Placement,
) -> Option<f64> {
    let at = project.endpoint_position(end)?;
    let sheet = SheetSize::of(project, page)?;
    let contents = project.page_contents(page);
    STUBS.into_iter().find(|&gap| {
        let body = bounds_on_page(symbol, &spot(gap));
        let line = union(Some((at, at)), (spot(gap).origin, spot(gap).origin));
        let hit = contents.symbols.iter().any(|&s| {
            owner(end) != Some(s.into())
                && symbol_box(project, catalog, s)
                    .is_some_and(|b| overlap(&b, &body) || overlap(&b, &line))
        }) || contents.wires.iter().any(|&w| {
            wire_points(project, w)
                .unwrap_or_default()
                .windows(2)
                .filter_map(spanned)
                .any(|b| overlap(&b, &body))
        });
        off_sheet(sheet, body).is_none() && !hit
    })
}

/// One half of a cut wire: a stub from `end` to an interruption point called `name`.
pub(crate) fn stub(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    end: Endpoint,
    towards: Point,
    name: &str,
    like: &Wire,
) -> Result<SymbolId> {
    let symbol = catalog
        .get(INTERRUPTION)
        .ok_or_else(|| refused("the library has no interruption point"))?;
    let at = tx
        .project()
        .endpoint_position(end)
        .ok_or_else(|| refused("a cut wire has no end"))?;
    let rotation = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270]
        .into_iter()
        .find(|r| {
            let v = r.apply(Point::new(0.0, 1.0));
            (v.x - towards.x).abs() < 1e-9 && (v.y - towards.y).abs() < 1e-9
        })
        .unwrap_or(Rotation::R0);
    let spot = |gap: f64| Placement {
        origin: Point::new(at.x + towards.x * gap, at.y + towards.y * gap),
        rotation,
        mirrored: false,
    };
    let gap = free_gap(tx.project(), catalog, page, symbol, end, &spot).ok_or_else(|| {
        refused(format!(
            "no room for the interruption point {name} beside a cut wire"
        ))
    })?;
    let options = PlaceOptions {
        interruption: Some(name.to_owned()),
        auto_connect: false,
        ..PlaceOptions::default()
    };
    let symbol = symbol.clone();
    let point = place(tx, page, &symbol, spot(gap), &options)?;
    let wire = tx.connect_on(page, end, Endpoint::pin(point, 0))?;
    tx.update::<Wire>(wire, |w| {
        w.number = like.number.clone();
        w.color = like.color.clone();
        w.cross_section_mm2 = like.cross_section_mm2;
        w.potential = like.potential;
        w.properties = like.properties.clone();
    })?;
    Ok(point)
}

/// Moves `circuit` to `page`, to the free place nearest to where it stood, and carries its cut
/// wires over with interruption points. One call is one undo step of the caller's transaction.
pub fn relocate(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    circuit: &Circuit,
    page: PageId,
) -> Result<Moved> {
    let from = circuit
        .page
        .filter(|_| !circuit.is_empty())
        .ok_or_else(|| refused("nothing on the page is selected"))?;
    if from == page {
        return Err(refused("it is on that page already"));
    }
    let moved: BTreeSet<AnyId> = circuit.items.iter().copied().collect();
    struct Cut {
        wire: Wire,
        stays: (Endpoint, Point),
        goes: (Endpoint, Point),
    }
    let mut cuts: Vec<Cut> = Vec::new();
    for &id in &circuit.crossings {
        let project = tx.project();
        let Some(wire) = project.wire(id) else {
            continue;
        };
        if let Some(cable) = project.referrers(id).find_map(|r| match r {
            AnyId::Cable(c) => project.cable(c),
            _ => None,
        }) {
            return Err(refused(format!(
                "a wire that would be cut is a core of cable {}. Move both of its ends, or take the core off first",
                cable.tag
            )));
        }
        let goes_first = owner(wire.from).is_some_and(|o| moved.contains(&o));
        let (goes, stays) = if goes_first {
            (wire.from, wire.to)
        } else {
            (wire.to, wire.from)
        };
        let (Some((_, there)), Some((_, here))) = (
            cut_end(project, wire, |o| moved.contains(&o)),
            cut_end(project, wire, |o| !moved.contains(&o)),
        ) else {
            continue;
        };
        cuts.push(Cut {
            wire: wire.clone(),
            stays: (stays, here),
            goes: (goes, there),
        });
    }
    let offset = match extent(tx.project(), catalog, circuit) {
        Some(b) => free_place(tx.project(), catalog, page, b).ok_or_else(|| {
            refused(format!(
                "page {} has no free place of {:.0} x {:.0} mm",
                tx.project().page(page).map_or("", |p| p.name.as_str()),
                b.1.x - b.0.x,
                b.1.y - b.0.y
            ))
        })?,
        None => Point::new(0.0, 0.0),
    };
    for cut in &cuts {
        tx.remove(cut.wire.id)?;
    }
    tx.move_to_page(&circuit.items, page, offset)?;
    let mut links = Vec::new();
    let mut items = circuit.items.clone();
    for cut in &cuts {
        let name = crate::edit::free_interruption_name(tx.project());
        stub(
            tx,
            catalog,
            from,
            cut.stays.0,
            cut.stays.1,
            &name,
            &cut.wire,
        )?;
        let there = stub(tx, catalog, page, cut.goes.0, cut.goes.1, &name, &cut.wire)?;
        items.push(there.into());
        links.push(name);
    }
    Ok(Moved {
        offset,
        links,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::draw_wire;
    use crate::geometry::Target;
    use novo_core::{Document, SymbolRole};

    const COIL: &str = "iec/coils/relay";
    const NO: &str = "iec/contacts/no";

    fn put(tx: &mut Tx<'_>, c: &Catalog, page: PageId, id: &str, x: f64, y: f64) -> SymbolId {
        let symbol = c.get(id).unwrap_or_else(|| panic!("{id}")).clone();
        place(
            tx,
            page,
            &symbol,
            Placement::at(Point::new(x, y)),
            &PlaceOptions::default(),
        )
        .unwrap()
    }

    fn join(tx: &mut Tx<'_>, page: PageId, a: (SymbolId, u16), b: (SymbolId, u16)) -> WireId {
        let end = |tx: &Tx<'_>, (s, p): (SymbolId, u16)| {
            let e = Endpoint::pin(s, p);
            Target::Endpoint(e, tx.project().endpoint_position(e).unwrap())
        };
        let (a, b) = (end(tx, a), end(tx, b));
        draw_wire(tx, page, a, &[], b).unwrap()
    }

    /// A contact over a coil on page 1, a second contact over a second coil beside it, and page 2.
    fn two_rungs() -> (Document, Catalog, [PageId; 2], [SymbolId; 4]) {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let ((pages, symbols), _) = doc
            .transact("draw", |tx| {
                let one = tx.add_page("1")?;
                let two = tx.add_page("2")?;
                let a = put(tx, &c, one, NO, 60.0, 60.0);
                let b = put(tx, &c, one, COIL, 60.0, 120.0);
                let d = put(tx, &c, one, NO, 140.0, 60.0);
                let e = put(tx, &c, one, COIL, 140.0, 120.0);
                join(tx, one, (a, 1), (b, 0));
                join(tx, one, (d, 1), (e, 0));
                Ok(([one, two], [a, b, d, e]))
            })
            .unwrap();
        (doc, c, pages, symbols)
    }

    fn net_of(p: &Project, s: SymbolId, pin: u16) -> Option<novo_core::NetId> {
        p.netlist().net_of(Endpoint::pin(s, pin))
    }

    #[test]
    fn a_whole_circuit_goes_along_from_one_of_its_parts() {
        let (mut doc, c, [one, two], [a, b, d, _]) = two_rungs();
        let circuit = gather(doc.project(), &[b.into()], true);
        assert!(circuit.crossings.is_empty());
        assert_eq!(circuit.symbols().collect::<BTreeSet<_>>(), [a, b].into());
        let (moved, _) = doc
            .transact("move", |tx| relocate(tx, &c, &circuit, two))
            .unwrap();
        let p = doc.project();
        assert_eq!(
            moved.offset,
            Point::new(0.0, 0.0),
            "an empty page keeps the place"
        );
        assert_eq!(p.symbol(a).unwrap().page, two);
        assert_eq!(p.symbol(d).unwrap().page, one);
        assert_eq!(net_of(p, a, 1), net_of(p, b, 0));
        doc.undo().unwrap();
        assert_eq!(doc.project().symbol(a).unwrap().page, one);
    }

    #[test]
    fn a_cut_wire_is_carried_by_a_pair_of_points_with_one_name() {
        let (mut doc, c, [one, two], [a, b, ..]) = two_rungs();
        let wire = doc.project().wires().next().unwrap().id;
        doc.transact("number", |tx| {
            tx.update::<Wire>(wire, |w| w.number = Some("7".into()))
        })
        .unwrap();
        let circuit = gather(doc.project(), &[b.into()], false);
        assert_eq!(circuit.crossings, [wire]);
        let (moved, _) = doc
            .transact("move", |tx| relocate(tx, &c, &circuit, two))
            .unwrap();
        assert_eq!(moved.links.len(), 1);
        let p = doc.project();
        assert_eq!(net_of(p, a, 1), net_of(p, b, 0), "still one connection");
        let points: Vec<_> = p
            .symbols()
            .filter(
                |s| matches!(&s.role, SymbolRole::Interruption { name } if *name == moved.links[0]),
            )
            .map(|s| s.page)
            .collect();
        assert_eq!(points.len(), 2);
        assert!(points.contains(&one) && points.contains(&two));
        assert!(
            p.wires()
                .filter(|w| w.number.as_deref() == Some("7"))
                .count()
                == 2
        );
        // Both halves are straight.
        assert!(p.wires().all(|w| w.route.is_empty()));
    }

    #[test]
    fn it_goes_beside_what_is_on_the_page_already() {
        let (mut doc, c, [_, two], [a, b, d, e]) = two_rungs();
        for seed in [b, e] {
            let circuit = gather(doc.project(), &[seed.into()], true);
            // The second one finds the first one's place taken when it stood there too.
            doc.transact("move", |tx| {
                let moved = relocate(tx, &c, &circuit, two)?;
                if seed == b {
                    tx.move_to_page(&moved.items, two, Point::new(80.0, 0.0))?;
                }
                Ok(())
            })
            .unwrap();
        }
        let p = doc.project();
        let all = [a, b, d, e].map(|s| symbol_box(p, &c, s).unwrap());
        for (i, x) in all.iter().enumerate() {
            for y in &all[i + 1..] {
                assert!(!overlap(x, y), "{x:?} {y:?}");
            }
        }
        assert!(
            [a, b, d, e]
                .iter()
                .all(|s| p.symbol(*s).unwrap().page == two)
        );
    }

    #[test]
    fn the_same_page_and_an_empty_selection_are_refused_with_the_reason() {
        let (mut doc, c, [one, two], [a, ..]) = two_rungs();
        let circuit = gather(doc.project(), &[a.into()], true);
        let why = doc
            .transact("x", |tx| relocate(tx, &c, &circuit, one))
            .unwrap_err();
        assert!(why.to_string().contains("already"), "{why}");
        let none = gather(doc.project(), &[], true);
        assert!(
            doc.transact("x", |tx| relocate(tx, &c, &none, two))
                .is_err()
        );
    }
}
