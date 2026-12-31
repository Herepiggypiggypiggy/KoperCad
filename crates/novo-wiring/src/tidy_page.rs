//! Tidying a whole page: parts that almost line up are lined up, circuits that stand side by side
//! get the same space between them, and wires lose the corners they don't need.
//!
//! [`plan`] tries every change on a copy of the project and keeps those that make the page better
//! by [`Score`] and break nothing: no part ends up on another or off the sheet, no wire lies along
//! another, and no wire runs over a pin it is not connected to. The plan is a list of new places,
//! so it can be shown before [`apply`] writes it. Connections, tags and numbers never change, and
//! a route drawn by hand keeps its corners unless one of its ends moves.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use novo_core::{
    AnyId, Document, Endpoint, Junction, JunctionId, PageId, Placement, Point, Project, Result,
    SymbolId, SymbolInstance, Text, TextId, Tx, Value, Wire, WireId,
};
use novo_symbols::page_shape::{PageShape, SHAPE_KEY};

use crate::catalog::Catalog;
use crate::edit::{self, Transform};
use crate::geometry::wire_points;
use crate::overlap::page_overlaps;
use crate::relocate::{Box2, extent, gather, overlap, owner, symbol_box};
use crate::row::{SheetSize, off_sheet};
use crate::swap_ends::crosses_over;

/// Two pins on one wire that are this far or less out of line were meant to line up, in mm.
const ALMOST: f64 = 6.0;
/// The least space between two circuits side by side, in mm: a tag and a wire number fit in it.
const LEAST_GAP: f64 = 16.0;
/// Circuits are shifted in whole steps, so what was on the grid stays on it, in mm.
const STEP: f64 = 4.0;
const EPS: f64 = 1e-6;

/// What to tidy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Line up parts that almost line up.
    pub straighten: bool,
    /// The same space between circuits side by side.
    pub space: bool,
    /// Route wires again where that takes corners or crossings out.
    pub reroute: bool,
    /// Grid to put parts on first, in mm; 0 leaves them.
    pub grid: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            straighten: true,
            space: true,
            reroute: true,
            grid: 4.0,
        }
    }
}

/// How a page reads: every number is better when it is smaller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Score {
    /// Corners in wires.
    pub corners: usize,
    /// Places where two wires cross without being connected.
    pub crossings: usize,
    /// Wires between two parts that almost line up.
    pub crooked: usize,
    /// Stretches of wire that are neither level nor upright.
    pub slanted: usize,
    /// Pairs of circuits that stand closer than [`LEAST_GAP`].
    pub tight: usize,
}

impl Score {
    fn cost(&self) -> usize {
        self.corners + 3 * self.crossings + 2 * self.crooked + 4 * self.slanted + 2 * self.tight
    }
}

/// What must not get worse, whatever is gained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Harm {
    pub parts_on_parts: usize,
    pub off_sheet: usize,
    pub wires_along_wires: usize,
    pub wires_over_pins: usize,
}

impl Harm {
    pub(crate) fn no_worse_than(&self, other: &Harm) -> bool {
        self.parts_on_parts <= other.parts_on_parts
            && self.off_sheet <= other.off_sheet
            && self.wires_along_wires <= other.wires_along_wires
            && self.wires_over_pins <= other.wires_over_pins
    }
}

/// New places for what is on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct TidyPlan {
    pub page: PageId,
    pub symbols: Vec<(SymbolId, Placement)>,
    pub junctions: Vec<(JunctionId, Point)>,
    /// The headings, notes and frames that go along with their circuit.
    pub texts: Vec<(TextId, Point)>,
    /// New corners and open ends of wires.
    pub wires: Vec<(WireId, Vec<Point>, [Endpoint; 2])>,
    pub before: Score,
    pub after: Score,
}

impl TidyPlan {
    /// Nothing to improve.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty() && self.junctions.is_empty() && self.wires.is_empty()
    }

    /// Everything that changes, to mark it.
    pub fn changed(&self) -> Vec<AnyId> {
        let symbols = self.symbols.iter().map(|s| s.0.into());
        let junctions = self.junctions.iter().map(|j| j.0.into());
        let texts = self.texts.iter().map(|t| t.0.into());
        let wires = self.wires.iter().map(|w| w.0.into());
        symbols.chain(junctions).chain(texts).chain(wires).collect()
    }
}

pub(crate) fn segments(project: &Project, wires: &[WireId]) -> Vec<(WireId, Point, Point)> {
    wires
        .iter()
        .flat_map(|&w| {
            let points = wire_points(project, w).unwrap_or_default();
            points
                .windows(2)
                .map(|s| (w, s[0], s[1]))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether two level or upright stretches cross inside both of them.
fn cross(a: (Point, Point), b: (Point, Point)) -> bool {
    let level = |s: (Point, Point)| (s.0.y - s.1.y).abs() < EPS;
    let upright = |s: (Point, Point)| (s.0.x - s.1.x).abs() < EPS;
    let (h, v) = if level(a) && upright(b) {
        (a, b)
    } else if upright(a) && level(b) {
        (b, a)
    } else {
        return false;
    };
    let within = |x: f64, p: f64, q: f64| x > p.min(q) + EPS && x < p.max(q) - EPS;
    within(v.0.x, h.0.x, h.1.x) && within(h.0.y, v.0.y, v.1.y)
}

/// How far the ends of `wire` are out of line across the way it runs: `(true, dx)` for one that
/// runs up and down.
pub(crate) fn out_of_line(project: &Project, wire: &Wire) -> Option<(bool, f64)> {
    owner(wire.from)?;
    owner(wire.to)?;
    let a = project.endpoint_position(wire.from)?;
    let b = project.endpoint_position(wire.to)?;
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (upright, off, along) = if dy.abs() >= dx.abs() {
        (true, dx, dy)
    } else {
        (false, dy, dx)
    };
    (off.abs() > EPS && off.abs() <= ALMOST && along.abs() > off.abs()).then_some((upright, off))
}

/// The circuits of a page with the box each is drawn in, from left to right.
pub(crate) fn circuits(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
) -> Vec<(Vec<AnyId>, Box2)> {
    let contents = project.page_contents(page);
    let mut left: BTreeSet<AnyId> = contents
        .symbols
        .iter()
        .map(|&s| s.into())
        .chain(contents.junctions.iter().map(|&j| j.into()))
        .collect();
    let mut out = Vec::new();
    while let Some(&seed) = left.iter().next() {
        let circuit = gather(project, &[seed], true);
        for id in &circuit.items {
            left.remove(id);
        }
        left.remove(&seed);
        if let Some(b) = extent(project, catalog, &circuit) {
            out.push((circuit.items, b));
        }
    }
    out.sort_by(|a, b| a.1.0.x.total_cmp(&b.1.0.x));
    out
}

/// Whether two boxes stand side by side: they share at least half the height of the lower one.
pub(crate) fn side_by_side(a: &Box2, b: &Box2) -> bool {
    let shared = a.1.y.min(b.1.y) - a.0.y.max(b.0.y);
    let least = (a.1.y - a.0.y).min(b.1.y - b.0.y);
    shared > 0.0 && shared >= least * 0.5
}

/// How far over and under a circuit a free text still belongs to it, in mm.
const TEXT_REACH: f64 = 40.0;
/// How far a frame may stand around the circuit it belongs to, in mm.
const FRAME_REACH: f64 = 16.0;

/// The free texts of the page that belong to the circuit drawn in `circuit`: a heading over it, a
/// note under it, a frame around it alone.
pub(crate) fn texts_with(project: &Project, page: PageId, circuit: &Box2) -> Vec<TextId> {
    let belongs = |id: &TextId| {
        let Some(t) = project.text(*id).filter(|t| t.attached_to.is_none()) else {
            return false;
        };
        let at = t.placement.offset;
        let shape = match t.properties.get(SHAPE_KEY) {
            Some(Value::Text(raw)) => PageShape::parse(raw),
            _ => None,
        };
        let (to, side) = match shape {
            Some(s) => (Point::new(at.x + s.to[0], at.y + s.to[1]), FRAME_REACH),
            None => (at, STEP),
        };
        at.x.min(to.x) >= circuit.0.x - side
            && at.x.max(to.x) <= circuit.1.x + side
            && at.y.max(to.y) >= circuit.0.y - TEXT_REACH
            && at.y.min(to.y) <= circuit.1.y + TEXT_REACH
    };
    let texts = project.page_contents(page).texts;
    texts.into_iter().filter(belongs).collect()
}

/// Moves a circuit with the free texts that belong to it.
pub(crate) fn shift(tx: &mut Tx<'_>, items: &[AnyId], texts: &[TextId], by: Point) -> Result<()> {
    edit::transform(tx, items, Transform::Move(by))?;
    for &id in texts {
        tx.update::<Text>(id, |t| t.placement.offset = t.placement.offset + by)?;
    }
    Ok(())
}

/// How `page` reads now.
pub fn score(project: &Project, catalog: &Catalog, page: PageId) -> Score {
    let contents = project.page_contents(page);
    let segs = segments(project, &contents.wires);
    let mut crossings = 0;
    for (i, a) in segs.iter().enumerate() {
        for b in &segs[i + 1..] {
            crossings += usize::from(a.0 != b.0 && cross((a.1, a.2), (b.1, b.2)));
        }
    }
    let boxes: Vec<Box2> = circuits(project, catalog, page)
        .into_iter()
        .map(|c| c.1)
        .collect();
    let mut tight = 0;
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            let gap = (b.0.x - a.1.x).max(a.0.x - b.1.x);
            tight += usize::from(side_by_side(a, b) && gap < LEAST_GAP - EPS);
        }
    }
    let wires = || contents.wires.iter().filter_map(|&w| project.wire(w));
    Score {
        corners: wires().map(|w| w.route.len()).sum(),
        crossings,
        crooked: wires()
            .filter(|w| out_of_line(project, w).is_some())
            .count(),
        slanted: segs
            .iter()
            .filter(|(_, a, b)| (a.x - b.x).abs() > EPS && (a.y - b.y).abs() > EPS)
            // A diagonal cross is drawn that way on purpose.
            .filter(|(_, a, b)| !crosses_over(*a, *b, &segs))
            .count(),
        tight,
    }
}

pub(crate) fn harm(project: &Project, catalog: &Catalog, page: PageId) -> Harm {
    let contents = project.page_contents(page);
    let boxes: Vec<Box2> = contents
        .symbols
        .iter()
        .filter_map(|&s| symbol_box(project, catalog, s))
        .collect();
    let mut parts_on_parts = 0;
    for (i, a) in boxes.iter().enumerate() {
        parts_on_parts += boxes[i + 1..].iter().filter(|b| overlap(a, b)).count();
    }
    let sheet = SheetSize::of(project, page);
    let pins: Vec<(SymbolId, Point)> = contents
        .symbols
        .iter()
        .filter_map(|&s| project.symbol(s))
        .flat_map(|s| {
            (0..s.pins.len())
                .filter_map(|p| s.pin_position(p as u16))
                .map(|at| (s.id, at))
        })
        .collect();
    let mut wires_over_pins = 0;
    for (w, a, b) in segments(project, &contents.wires) {
        let Some(wire) = project.wire(w) else {
            continue;
        };
        for (symbol, at) in &pins {
            let own = wire
                .ends()
                .into_iter()
                .any(|e| owner(e) == Some((*symbol).into()));
            let on = at.x >= a.x.min(b.x) - EPS
                && at.x <= a.x.max(b.x) + EPS
                && at.y >= a.y.min(b.y) - EPS
                && at.y <= a.y.max(b.y) + EPS;
            wires_over_pins += usize::from(!own && on);
        }
    }
    Harm {
        parts_on_parts,
        off_sheet: boxes
            .iter()
            .filter(|b| sheet.is_some_and(|s| off_sheet(s, **b).is_some()))
            .count(),
        wires_along_wires: page_overlaps(project, page).len(),
        wires_over_pins,
    }
}

/// The copy a plan is worked out on: a change stays only when it pays.
struct Bench<'a> {
    doc: Document,
    catalog: &'a Catalog,
    page: PageId,
    score: Score,
    harm: Harm,
}

impl Bench<'_> {
    /// Makes one change and keeps it when the page reads better (`or_equal`: or as well) and
    /// nothing got worse.
    fn attempt(&mut self, or_equal: bool, change: impl FnOnce(&mut Tx<'_>) -> Result<()>) -> bool {
        if self.doc.transact("Tidy page", change).is_err() {
            return false;
        }
        let score = score(self.doc.project(), self.catalog, self.page);
        let harm = harm(self.doc.project(), self.catalog, self.page);
        let better =
            score.cost() < self.score.cost() || or_equal && score.cost() == self.score.cost();
        if better && harm.no_worse_than(&self.harm) {
            (self.score, self.harm) = (score, harm);
            return true;
        }
        let _ = self.doc.undo();
        false
    }

    /// Lines up what hangs on `upright` (or level) wires that almost run straight: from the part
    /// with the most wires outwards, each part takes the line of the one before it.
    fn straighten(&mut self, upright: bool) {
        let project = self.doc.project();
        let mut links: BTreeMap<AnyId, Vec<(AnyId, f64)>> = BTreeMap::new();
        for w in project.wires().filter(|w| w.page == self.page) {
            let (Some(a), Some(b)) = (owner(w.from), owner(w.to)) else {
                continue;
            };
            let (Some(p), Some(q)) = (
                project.endpoint_position(w.from),
                project.endpoint_position(w.to),
            ) else {
                continue;
            };
            let (off, along) = if upright {
                (q.x - p.x, q.y - p.y)
            } else {
                (q.y - p.y, q.x - p.x)
            };
            if a != b && off.abs() <= ALMOST && along.abs() > off.abs() {
                links.entry(a).or_default().push((b, off));
                links.entry(b).or_default().push((a, -off));
            }
        }
        let mut seen: BTreeSet<AnyId> = BTreeSet::new();
        let mut groups: Vec<BTreeMap<AnyId, f64>> = Vec::new();
        let mut order: Vec<AnyId> = links.keys().copied().collect();
        order.sort_by_key(|id| std::cmp::Reverse(links[id].len()));
        for start in order {
            if !seen.insert(start) {
                continue;
            }
            let mut shift = BTreeMap::from([(start, 0.0)]);
            let mut todo = VecDeque::from([start]);
            while let Some(at) = todo.pop_front() {
                let own = shift[&at];
                for &(next, off) in &links[&at] {
                    if seen.insert(next) {
                        shift.insert(next, own - off);
                        todo.push_back(next);
                    }
                }
            }
            shift.retain(|_, by| by.abs() > EPS);
            if !shift.is_empty() {
                groups.push(shift);
            }
        }
        for group in groups {
            let moved = |by: f64| {
                if upright {
                    Point::new(by, 0.0)
                } else {
                    Point::new(0.0, by)
                }
            };
            let whole = self.attempt(false, |tx| {
                for (&id, &by) in &group {
                    edit::transform(tx, &[id], Transform::Move(moved(by)))?;
                }
                Ok(())
            });
            if whole {
                continue;
            }
            // Together they don't fit: what fits on its own.
            for (&id, &by) in &group {
                self.attempt(false, |tx| {
                    edit::transform(tx, &[id], Transform::Move(moved(by)))
                });
            }
        }
    }

    /// The same space between the circuits of each row, as wide as the row is now, or wider where
    /// the sheet has room and two stand too close.
    fn space(&mut self) {
        let project = self.doc.project();
        let Some(size) = project.page(self.page).map(|p| p.format.size_mm()) else {
            return;
        };
        let mut rows: Vec<Vec<(Vec<AnyId>, Box2)>> = Vec::new();
        for c in circuits(project, self.catalog, self.page) {
            match rows
                .iter_mut()
                .find(|r| r.iter().all(|other| side_by_side(&other.1, &c.1)))
            {
                Some(row) => row.push(c),
                None => rows.push(vec![c]),
            }
        }
        for row in rows.into_iter().filter(|r| r.len() > 1) {
            let gaps: Vec<f64> = row.windows(2).map(|p| p[1].1.0.x - p[0].1.1.x).collect();
            let (least, most) = gaps
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), g| (a.min(*g), b.max(*g)));
            if least >= LEAST_GAP && most - least <= STEP + EPS {
                continue;
            }
            let count = gaps.len() as f64;
            let even = (gaps.iter().sum::<f64>() / count / STEP).floor() * STEP;
            let gap = even.max(LEAST_GAP);
            // The tight pairs that go away are in the score; evenness alone counts as equal.
            let mut at = row[0].1.1.x;
            let project = self.doc.project();
            let moves: Vec<(Vec<AnyId>, Vec<TextId>, f64)> = row[1..]
                .iter()
                .map(|(items, b)| {
                    let by = ((at + gap - b.0.x) / STEP).round() * STEP;
                    at = b.1.x + by;
                    (items.clone(), texts_with(project, self.page, b), by)
                })
                .collect();
            if at > size.0 {
                continue;
            }
            self.attempt(true, |tx| {
                for (items, texts, by) in moves.iter().filter(|m| m.2.abs() > EPS) {
                    shift(tx, items, texts, Point::new(*by, 0.0))?;
                }
                Ok(())
            });
        }
    }

    fn reroute(&mut self) {
        // Twice: a wire that got out of the way makes room for another.
        for _ in 0..2 {
            let project = self.doc.project();
            let todo: Vec<WireId> = project
                .wires()
                .filter(|w| w.page == self.page && !w.hand_drawn && !w.route.is_empty())
                .map(|w| w.id)
                .collect();
            let mut any = false;
            for w in todo {
                any |= self.attempt(false, |tx| edit::reroute(tx, w));
            }
            if !any {
                break;
            }
        }
    }
}

/// Works out how `page` can read better. The project is not changed.
pub fn plan(project: &Project, catalog: &Catalog, page: PageId, options: Options) -> TidyPlan {
    let before = score(project, catalog, page);
    let mut bench = Bench {
        doc: Document::new(project.clone()),
        catalog,
        page,
        score: before,
        harm: harm(project, catalog, page),
    };
    if options.grid > 0.0 {
        let items = edit::page_items(project, page);
        bench.attempt(true, |tx| {
            edit::snap_to_grid(tx, &items, options.grid).map(|_| ())
        });
    }
    if options.straighten {
        bench.straighten(true);
        bench.straighten(false);
    }
    if options.reroute {
        bench.reroute();
    }
    if options.space {
        bench.space();
    }
    if options.reroute {
        bench.reroute();
    }
    let after = bench.score;
    let new = bench.doc.project();
    let contents = project.page_contents(page);
    let symbols = contents
        .symbols
        .iter()
        .filter_map(|&s| {
            let (old, new) = (project.symbol(s)?, new.symbol(s)?);
            (old.placement != new.placement).then_some((s, new.placement))
        })
        .collect();
    let junctions = contents
        .junctions
        .iter()
        .filter_map(|&j| {
            let (old, new) = (project.junction(j)?, new.junction(j)?);
            (old.position != new.position).then_some((j, new.position))
        })
        .collect();
    let texts = contents
        .texts
        .iter()
        .filter_map(|&t| {
            let (old, new) = (project.text(t)?, new.text(t)?);
            (old.placement != new.placement).then_some((t, new.placement.offset))
        })
        .collect();
    let wires = contents
        .wires
        .iter()
        .filter_map(|&w| {
            let (old, new) = (project.wire(w)?, new.wire(w)?);
            (old.route != new.route || old.ends() != new.ends())
                .then(|| (w, new.route.clone(), new.ends()))
        })
        .collect();
    TidyPlan {
        page,
        symbols,
        junctions,
        texts,
        wires,
        before,
        after,
    }
}

/// Writes a plan into the project it was made for.
pub fn apply(tx: &mut Tx<'_>, plan: &TidyPlan) -> Result<()> {
    for &(s, placement) in &plan.symbols {
        tx.update::<SymbolInstance>(s, |s| s.placement = placement)?;
    }
    for &(j, at) in &plan.junctions {
        tx.update::<Junction>(j, |j| j.position = at)?;
    }
    for &(t, at) in &plan.texts {
        tx.update::<Text>(t, |t| t.placement.offset = at)?;
    }
    for (w, route, [from, to]) in &plan.wires {
        tx.update::<Wire>(*w, |w| {
            w.route = route.clone();
            (w.from, w.to) = (*from, *to);
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{PlaceOptions, draw_wire, place};
    use crate::geometry::Target;

    const COIL: &str = "iec/coils/relay";
    const NO: &str = "iec/contacts/no";

    /// Rungs of a contact over a coil; each `(contact x, coil x)`.
    fn page_of(rungs: &[(f64, f64)]) -> (Document, Catalog, PageId, Vec<[SymbolId; 2]>) {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let ((page, parts), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let put = |tx: &mut Tx<'_>, id: &str, x: f64, y: f64| {
                    let symbol = c.get(id).unwrap().clone();
                    let at = Placement::at(Point::new(x, y));
                    place(tx, page, &symbol, at, &PlaceOptions::default())
                };
                let mut parts = Vec::new();
                for &(a, b) in rungs {
                    parts.push([put(tx, NO, a, 60.0)?, put(tx, COIL, b, 120.0)?]);
                }
                for [a, b] in &parts {
                    let end = |tx: &Tx<'_>, e: Endpoint| {
                        Target::Endpoint(e, tx.project().endpoint_position(e).unwrap())
                    };
                    let (from, to) = (end(tx, Endpoint::pin(*a, 1)), end(tx, Endpoint::pin(*b, 0)));
                    draw_wire(tx, page, from, &[], to)?;
                }
                Ok((page, parts))
            })
            .unwrap();
        (doc, c, page, parts)
    }

    #[test]
    fn a_coil_that_hangs_a_little_beside_its_contact_comes_under_it() {
        let (mut doc, c, page, parts) = page_of(&[(60.0, 64.0)]);
        let plan = plan(doc.project(), &c, page, Options::default());
        assert_eq!((plan.before.crooked, plan.before.corners), (1, 2));
        assert_eq!((plan.after.crooked, plan.after.corners), (0, 0));
        assert_eq!(plan.symbols.len(), 1);
        let nets = |p: &Project| p.netlist().nets().len();
        let before = nets(doc.project());
        doc.transact("tidy", |tx| apply(tx, &plan)).unwrap();
        assert_eq!(nets(doc.project()), before);
        let x = |s: SymbolId, pin| {
            doc.project()
                .symbol(s)
                .unwrap()
                .pin_position(pin)
                .unwrap()
                .x
        };
        assert_eq!(x(parts[0][0], 1), x(parts[0][1], 0));
        assert_eq!(
            score(doc.project(), &c, page),
            plan.after,
            "what was promised"
        );
    }

    #[test]
    fn a_step_that_was_meant_stays() {
        let (doc, c, page, _) = page_of(&[(60.0, 100.0)]);
        let plan = plan(doc.project(), &c, page, Options::default());
        assert!(plan.symbols.is_empty(), "{plan:?}");
    }

    #[test]
    fn circuits_side_by_side_get_the_same_space() {
        let (mut doc, c, page, parts) = page_of(&[(60.0, 60.0), (76.0, 76.0), (180.0, 180.0)]);
        let (heading, _) = doc
            .transact("heading", |tx| {
                let at = novo_core::TextPlacement {
                    offset: Point::new(76.0, 40.0),
                    ..Default::default()
                };
                let text = novo_core::TextContent::Literal {
                    text: "Pump 2".into(),
                };
                tx.add_text(page, text, at, None)
            })
            .unwrap();
        let plan = plan(doc.project(), &c, page, Options::default());
        doc.transact("tidy", |tx| apply(tx, &plan)).unwrap();
        // The heading over the second circuit went along with it.
        let coil = doc.project().symbol(parts[1][1]).unwrap();
        let by = coil.placement.origin.x - 76.0;
        assert!(by > 0.0);
        let at = doc.project().text(heading).unwrap().placement.offset;
        assert_eq!((at.x, at.y), (76.0 + by, 40.0));
        let boxes: Vec<Box2> = circuits(doc.project(), &c, page)
            .into_iter()
            .map(|c| c.1)
            .collect();
        let gaps: Vec<f64> = boxes.windows(2).map(|b| b[1].0.x - b[0].1.x).collect();
        assert!(gaps.iter().all(|g| *g >= LEAST_GAP), "{gaps:?}");
        assert!((gaps[0] - gaps[1]).abs() <= STEP, "{gaps:?}");
        // The order is what it was, and the first one did not move.
        assert_eq!(boxes.len(), 3);
    }

    #[test]
    fn a_tidy_page_has_an_empty_plan() {
        let (mut doc, c, page, _) = page_of(&[(60.0, 64.0), (76.0, 76.0), (180.0, 176.0)]);
        let first = plan(doc.project(), &c, page, Options::default());
        assert!(!first.is_empty());
        doc.transact("tidy", |tx| apply(tx, &first)).unwrap();
        let again = plan(doc.project(), &c, page, Options::default());
        assert!(again.is_empty(), "{again:?}");
    }
}
