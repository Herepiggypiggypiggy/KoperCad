//! Several copies in a row (`edit.copies`): the same circuit again and again, each copy one step
//! further and with the next free tags. The rules of a copy are those of [`crate::duplicate`].

use novo_core::{AnyId, Document, ModelError, PageId, Point, Project, Result, SymbolId, Tx};
use novo_wiring::catalog::Catalog;
use novo_wiring::geometry::wire_points;
use novo_wiring::row::{bounds_on_page, sheet_clash};

use crate::duplicate::{TagMode, duplicate};

/// The most copies one command makes.
pub const MOST: usize = 50;

/// What to make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub count: usize,
    /// From one copy to the next, in mm.
    pub step: Point,
    /// New symbols go on this grid; 0 leaves them where the step puts them.
    pub grid: f64,
}

/// What a row would become.
#[derive(Debug, Clone)]
pub struct Tried {
    /// How many copies fit.
    pub fits: usize,
    /// Why the next one does not.
    pub stopped: Option<String>,
    /// The project with the copies that fit.
    pub after: Project,
    /// The new objects in `after`.
    pub new: Vec<AnyId>,
}

/// Whether a straight piece of wire runs through the inside of a box.
fn crosses((lo, hi): (Point, Point), a: Point, b: Point) -> bool {
    const EDGE: f64 = 0.1;
    let (left, right) = (a.x.min(b.x), a.x.max(b.x));
    let (top, foot) = (a.y.min(b.y), a.y.max(b.y));
    left < hi.x - EDGE && right > lo.x + EDGE && top < hi.y - EDGE && foot > lo.y + EDGE
}

/// The symbol already on the page that one of `mine` would lie on, by its tag, or a wire that would
/// run through one of them. `new` are all the new objects.
fn lies_on(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    mine: &[SymbolId],
    new: &[AnyId],
) -> Option<String> {
    let area = |id: SymbolId| {
        let s = project.symbol(id)?;
        Some(bounds_on_page(catalog.get(&s.symbol.0)?, &s.placement))
    };
    let here: Vec<_> = mine.iter().filter_map(|id| area(*id)).collect();
    let there = project.page_contents(page).symbols;
    let hit = there
        .into_iter()
        .filter(|id| !mine.contains(id))
        .find(|id| {
            area(*id).is_some_and(|(lo, hi)| {
                here.iter()
                    .any(|(l, h)| l.x < hi.x && lo.x < h.x && l.y < hi.y && lo.y < h.y)
            })
        });
    let Some(hit) = hit else {
        let wire = (project.page_contents(page).wires.into_iter())
            .filter(|w| !new.contains(&(*w).into()))
            .find(|&w| {
                let points = wire_points(project, w).unwrap_or_default();
                (points.windows(2)).any(|p| here.iter().any(|&area| crosses(area, p[0], p[1])))
            })?;
        let number = project.wire(wire).and_then(|w| w.number.as_deref());
        return Some(match number.filter(|n| !n.is_empty()) {
            Some(number) => format!("Wire {number} would run through it"),
            None => "A wire would run through it".to_owned(),
        });
    };
    let tag = project
        .symbol(hit)
        .and_then(novo_core::SymbolInstance::device)
        .and_then(|d| project.device(d))
        .map(|d| d.tag.to_string());
    Some(match tag {
        Some(tag) => format!("It would lie on {tag}"),
        None => "It would lie on another symbol".to_owned(),
    })
}

/// Copy number `n` (the first is 1) of `items`; the new objects.
fn one(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    items: &[AnyId],
    page: PageId,
    row: Row,
    n: usize,
) -> Result<Vec<AnyId>> {
    #[allow(clippy::cast_precision_loss)]
    let n = n as f64;
    let offset = Point::new(row.step.x * n, row.step.y * n);
    let new = duplicate(tx, items, page, offset, TagMode::NextFree)?.new_ids();
    novo_wiring::edit::snap_to_grid(tx, &new, row.grid)?;
    let symbols: Vec<SymbolId> = new
        .iter()
        .filter_map(|id| match id {
            AnyId::Symbol(s) => Some(*s),
            _ => None,
        })
        .collect();
    let project = tx.project();
    match sheet_clash(project, catalog, page, &symbols)
        .or_else(|| lies_on(project, catalog, page, &symbols, &new))
    {
        Some(why) => Err(ModelError::Format(why)),
        None => Ok(new),
    }
}

/// Makes the copies on a project of its own, as far as they fit.
pub fn try_row(
    project: &Project,
    catalog: &Catalog,
    items: &[AnyId],
    page: PageId,
    row: Row,
) -> Tried {
    let mut doc = Document::new(project.clone());
    let mut new = Vec::new();
    let mut stopped = None;
    let mut fits = 0;
    for n in 1..=row.count.min(MOST) {
        match doc.transact("Copy", |tx| one(tx, catalog, items, page, row, n)) {
            Ok((ids, _)) => {
                new.extend(ids);
                fits = n;
            }
            Err(e) => {
                let said = e.to_string();
                let why = said.strip_prefix("invalid project data: ").unwrap_or(&said);
                stopped = Some(why.to_owned());
                break;
            }
        }
    }
    Tried {
        fits,
        stopped,
        after: doc.project().clone(),
        new,
    }
}

/// The step to begin with: that of `row`, or the first a little longer at which one copy fits.
pub fn free_step(
    project: &Project,
    catalog: &Catalog,
    items: &[AnyId],
    page: PageId,
    row: Row,
) -> Point {
    let by = if row.grid > 0.0 { row.grid } else { 2.5 };
    let along = |step: f64| if step > 0.0 { by } else { 0.0 };
    let mut step = row.step;
    for _ in 0..16 {
        let row = Row {
            count: 1,
            step,
            ..row
        };
        if try_row(project, catalog, items, page, row).fits == 1 {
            return step;
        }
        step = Point::new(step.x + along(step.x), step.y + along(step.y));
    }
    row.step
}

/// Makes the copies as part of the caller's transaction; the new objects. Refuses the whole row
/// when one does not fit.
pub fn make_row(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    items: &[AnyId],
    page: PageId,
    row: Row,
) -> Result<Vec<AnyId>> {
    let mut new = Vec::new();
    for n in 1..=row.count.min(MOST) {
        new.extend(one(tx, catalog, items, page, row, n)?);
    }
    Ok(new)
}
