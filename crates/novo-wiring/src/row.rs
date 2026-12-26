//! Placing a row by press and drag (docs/DESIGN.md §4, "Placing a row").
//!
//! With a symbol on the pointer, a press and drag places evenly spaced
//! copies as far as the pointer stretches. These are the pure pieces: the
//! drag state, the pitch, the count and the stop before a collision.

use novo_core::{DeviceId, PageId, Placement, Point, Project, SymbolRole};
use novo_symbols::Symbol;

use crate::catalog::Catalog;

/// The most symbols one drag places.
pub const MAX_COUNT: usize = 50;

/// Two positions this close along an axis do not overlap (touching is fine).
const TOUCH: f64 = 1e-6;

/// A row drag in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct RowDrag {
    /// Where the button went down, on the grid: the first symbol.
    pub press: Point,
    /// The axis the row runs along; switches only past the hysteresis.
    pub horizontal: bool,
    /// Grid steps added to (or taken from) the default pitch.
    pub extra_steps: i32,
    /// Where the pointer is now.
    pub to: Point,
}

impl RowDrag {
    pub fn new(press: Point) -> Self {
        RowDrag {
            press,
            horizontal: true,
            extra_steps: 0,
            to: press,
        }
    }

    /// Follows the pointer; the axis flips only when the other distance
    /// leads by more than `hysteresis`.
    pub fn follow(&mut self, pointer: Point, hysteresis: f64) {
        self.to = pointer;
        let (dx, dy) = (
            (pointer.x - self.press.x).abs(),
            (pointer.y - self.press.y).abs(),
        );
        if self.horizontal && dy > dx + hysteresis {
            self.horizontal = false;
        } else if !self.horizontal && dx > dy + hysteresis {
            self.horizontal = true;
        }
    }

    /// Signed distance of the pointer from the press along the row's axis.
    fn along(&self) -> f64 {
        if self.horizontal {
            self.to.x - self.press.x
        } else {
            self.to.y - self.press.y
        }
    }
}

/// Distance between neighbouring poles of a multi-pole symbol, which is also
/// the pitch of a terminal strip, in millimetres.
pub const POLE_PITCH: f64 = 8.0;

/// How far short of a position, in pitches, the pointer still places it.
const SHORT_OF_POSITION: f64 = 0.25;

/// Library ids of one device in 1 to 4 poles, in pole order.
const POLE_FAMILIES: [&[&str]; 6] = [
    &[
        "iec/protection/mcb_1p",
        "iec/protection/mcb_2p",
        "iec/protection/mcb_3p",
        "iec/protection/mcb_4p",
    ],
    &[
        "iec/protection/fuse",
        "iec/protection/fuse_2p",
        "iec/protection/fuse_3p",
        "iec/protection/fuse_4p",
    ],
    &[
        "iec/contactors/main_1p",
        "iec/contactors/main_2p",
        "iec/contactors/main_3p",
        "iec/contactors/main_4p",
    ],
    &[
        "nfpa/protection/mcb_1p",
        "nfpa/protection/mcb_2p",
        "nfpa/protection/mcb_3p",
        "nfpa/protection/mcb_4p",
    ],
    &[
        "nfpa/protection/fuse",
        "nfpa/protection/fuse_2p",
        "nfpa/protection/fuse_3p",
        "nfpa/protection/fuse_4p",
    ],
    &[
        "nfpa/contactors/main_1p",
        "nfpa/contactors/main_2p",
        "nfpa/contactors/main_3p",
        "nfpa/contactors/main_4p",
    ],
];

/// The 1 to 4 pole variants of a 1-pole symbol, or `None` for any other
/// symbol.
pub fn pole_family(symbol: &str) -> Option<&'static [&'static str]> {
    POLE_FAMILIES.iter().copied().find(|f| f[0] == symbol)
}

/// A drag with a 1-pole symbol in hand: the multi-pole variant to place
/// instead of a row of single poles, and where its first pole goes.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleRow {
    /// Library id of the 2 to 4 pole variant.
    pub symbol: &'static str,
    pub origin: Point,
    pub poles: usize,
}

/// Turns a row drag of a 1-pole symbol along its pole axis into one
/// multi-pole symbol, one pole per [`POLE_PITCH`] dragged. `None` when the
/// symbol has no variants, the drag runs across the pole axis, or it has not
/// reached the second pole yet.
pub fn pole_row(symbol: &str, placement: &Placement, row: &RowDrag) -> Option<PoleRow> {
    let family = pole_family(symbol)?;
    let axis = placement.apply(Point::new(1.0, 0.0)) - placement.apply(Point::ZERO);
    // The poles of a symbol sit side by side along its x axis.
    if (axis.x.abs() > 0.5) != row.horizontal {
        return None;
    }
    let along = (row.to.x - row.press.x) * axis.x + (row.to.y - row.press.y) * axis.y;
    let poles = ((along.abs() / POLE_PITCH).floor() as usize + 1).min(family.len());
    if poles < 2 {
        return None;
    }
    // Dragging backwards grows the symbol the other way.
    let back = if along < 0.0 {
        (poles - 1) as f64 * POLE_PITCH
    } else {
        0.0
    };
    Some(PoleRow {
        symbol: family[poles - 1],
        origin: Point::new(row.press.x - axis.x * back, row.press.y - axis.y * back),
        poles,
    })
}

/// The page-space box `(min, max)` of `symbol` placed as `placement`.
pub fn bounds_on_page(symbol: &Symbol, placement: &Placement) -> (Point, Point) {
    let (lo, hi) = symbol.bounds();
    let corners = [
        placement.apply(Point::new(lo[0], lo[1])),
        placement.apply(Point::new(hi[0], lo[1])),
        placement.apply(Point::new(lo[0], hi[1])),
        placement.apply(Point::new(hi[0], hi[1])),
    ];
    let min = |f: fn(&Point) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
    let max = |f: fn(&Point) -> f64| corners.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    (
        Point::new(min(|p| p.x), min(|p| p.y)),
        Point::new(max(|p| p.x), max(|p| p.y)),
    )
}

/// The spacing of the terminals of `strip` already on `page` in the row the
/// press is on (same line across the row's axis), so a new row of terminals
/// lines up with the strip it joins. `None` with fewer than two there.
pub fn strip_pitch(
    project: &Project,
    page: PageId,
    strip: DeviceId,
    row: &RowDrag,
    grid: f64,
) -> Option<f64> {
    let across = if row.horizontal {
        row.press.y
    } else {
        row.press.x
    };
    let mut at: Vec<f64> = project
        .page_contents(page)
        .symbols
        .iter()
        .filter_map(|id| project.symbol(*id))
        .filter(|s| match &s.role {
            SymbolRole::Terminal { terminals } => terminals
                .iter()
                .any(|t| project.terminal(*t).is_some_and(|t| t.strip == strip)),
            _ => false,
        })
        .filter_map(|s| {
            let o = s.placement.origin;
            let (a, c) = if row.horizontal {
                (o.x, o.y)
            } else {
                (o.y, o.x)
            };
            ((c - across).abs() < grid / 2.0).then_some(a)
        })
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let pitch = at
        .windows(2)
        .map(|w| w[1] - w[0])
        .fold(f64::INFINITY, f64::min);
    pitch.is_finite().then_some(pitch)
}

/// The distance between neighbours: the symbol's extent along the axis plus
/// one grid step (plus the user's `extra_steps`), rounded up to the grid.
pub fn pitch(
    symbol: &Symbol,
    placement: &Placement,
    row: &RowDrag,
    grid: f64,
    strip_pitch: Option<f64>,
) -> f64 {
    if let Some(strip) = strip_pitch {
        return (strip + f64::from(row.extra_steps) * grid).max(grid);
    }
    let (lo, hi) = bounds_on_page(symbol, placement);
    let extent = if row.horizontal {
        hi.x - lo.x
    } else {
        hi.y - lo.y
    };
    let steps = ((extent / grid).ceil() as i32 + 1 + row.extra_steps).max(1);
    f64::from(steps) * grid
}

/// How many symbols a drag of `along` millimetres asks for. A pointer a
/// little short of a position (up to a quarter of a pitch) counts as being on
/// it: a release on the pin itself must not lose the last one.
fn count_for(along: f64, pitch: f64) -> usize {
    (((along.abs() / pitch) + SHORT_OF_POSITION).floor() as usize + 1).min(MAX_COUNT)
}

fn overlaps(a: (Point, Point), b: (Point, Point)) -> bool {
    a.0.x < b.1.x - TOUCH && b.0.x < a.1.x - TOUCH && a.0.y < b.1.y - TOUCH && b.0.y < a.1.y - TOUCH
}

/// The first device symbol among `mine` that lies on another device's symbol
/// (touching is fine): `(mine, other)`. Only devices count; terminals, feeds
/// and interruption points sit on wires and pins by design.
pub fn device_clash(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    mine: &[novo_core::SymbolId],
) -> Option<(novo_core::SymbolId, novo_core::SymbolId)> {
    device_within(project, catalog, page, mine, 0.0)
}

/// [`device_clash`], counting a device closer than `gap` mm on both axes as lying on it.
pub fn device_within(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    mine: &[novo_core::SymbolId],
    gap: f64,
) -> Option<(novo_core::SymbolId, novo_core::SymbolId)> {
    let device_box = |id: novo_core::SymbolId| {
        let s = project.symbol(id)?;
        if !matches!(s.role, SymbolRole::Device { .. }) {
            return None;
        }
        let def = catalog.get(&s.symbol.0)?;
        Some(bounds_on_page(def, &s.placement))
    };
    let others: Vec<_> = project
        .page_contents(page)
        .symbols
        .into_iter()
        .filter(|id| !mine.contains(id))
        .filter_map(|id| device_box(id).map(|b| (id, b)))
        .collect();
    for &m in mine {
        let Some((lo, hi)) = device_box(m) else {
            continue;
        };
        let here = (
            Point::new(lo.x - gap, lo.y - gap),
            Point::new(hi.x + gap, hi.y + gap),
        );
        if let Some((other, _)) = others.iter().find(|(_, b)| overlaps(here, *b)) {
            return Some((m, *other));
        }
    }
    None
}

/// Width of the page frame margin, in mm (the same as the drawn frame's).
const FRAME_MARGIN: f64 = 10.0;
/// Slack for symbol artwork that ends exactly on a frame line.
const FRAME_SLACK: f64 = 0.01;

/// What a symbol has to stay inside of and off: the size of a page and of its title block, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetSize {
    pub page: (f64, f64),
    pub title_block: (f64, f64),
}

impl SheetSize {
    /// The sheet of `page`, with the title block the project uses.
    pub fn of(project: &Project, page: PageId) -> Option<SheetSize> {
        use novo_symbols::title_block::{TITLE_BLOCK_KEY, TitleBlock};
        let (w, h) = project.page(page)?.format.size_mm();
        let stored = match project.info().properties.get(TITLE_BLOCK_KEY) {
            Some(novo_core::Value::Text(t)) => Some(t.as_str()),
            _ => None,
        };
        Some(SheetSize {
            page: (w, h),
            title_block: TitleBlock::stored_size(stored, w, FRAME_MARGIN),
        })
    }
}

/// Why a symbol box may not lie where it does on a sheet: it leaves the inner frame or covers
/// the title block.
pub fn off_sheet(sheet: SheetSize, (lo, hi): (Point, Point)) -> Option<&'static str> {
    let (w, h) = sheet.page;
    if lo.x < FRAME_MARGIN - FRAME_SLACK
        || lo.y < FRAME_MARGIN - FRAME_SLACK
        || hi.x > w - FRAME_MARGIN + FRAME_SLACK
        || hi.y > h - FRAME_MARGIN + FRAME_SLACK
    {
        return Some("It would lie outside the sheet frame");
    }
    let title = (
        Point::new(
            w - FRAME_MARGIN - sheet.title_block.0,
            h - FRAME_MARGIN - sheet.title_block.1,
        ),
        Point::new(w - FRAME_MARGIN, h - FRAME_MARGIN),
    );
    overlaps((lo, hi), title).then_some("It would lie on the title block")
}

/// The refusal for the first of `mine` that leaves the sheet, covers the
/// title block, or (a terminal) lies on another terminal.
pub fn sheet_clash(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    mine: &[novo_core::SymbolId],
) -> Option<String> {
    let sheet = SheetSize::of(project, page)?;
    let boxed = |id: novo_core::SymbolId| {
        let s = project.symbol(id)?;
        let def = catalog.get(&s.symbol.0)?;
        Some((
            bounds_on_page(def, &s.placement),
            matches!(s.role, SymbolRole::Terminal { .. }),
        ))
    };
    let others: Vec<_> = project
        .page_contents(page)
        .symbols
        .into_iter()
        .filter(|id| !mine.contains(id))
        .filter_map(|id| match boxed(id)? {
            (b, true) => Some(b),
            _ => None,
        })
        .collect();
    for &m in mine {
        let Some((here, terminal)) = boxed(m) else {
            continue;
        };
        if let Some(why) = off_sheet(sheet, here) {
            return Some(why.to_owned());
        }
        if terminal && others.iter().any(|o| overlaps(here, *o)) {
            return Some("It would lie on another terminal".to_owned());
        }
    }
    None
}

/// Where the symbols of the row go, and the first position that was left
/// out because it would overlap another device (if the row stopped short).
pub fn positions(
    project: &Project,
    catalog: &Catalog,
    page: PageId,
    symbol: &Symbol,
    placement: Placement,
    row: &RowDrag,
    pitch: f64,
) -> (Vec<Point>, Option<Point>) {
    let along = row.along();
    let sign = if along < 0.0 { -1.0 } else { 1.0 };
    let wanted = count_for(along, pitch);
    let others: Vec<(Point, Point)> = project
        .page_contents(page)
        .symbols
        .iter()
        .filter_map(|id| project.symbol(*id))
        .filter_map(|s| {
            catalog
                .get(&s.symbol.0)
                .map(|def| bounds_on_page(def, &s.placement))
        })
        .collect();
    let sheet = SheetSize::of(project, page);
    let mut out = Vec::new();
    for k in 0..wanted {
        let step = k as f64 * pitch * sign;
        let origin = if row.horizontal {
            Point::new(row.press.x + step, row.press.y)
        } else {
            Point::new(row.press.x, row.press.y + step)
        };
        let lifted = crate::edit::feed_onto_pin(
            project,
            page,
            symbol,
            Placement {
                origin,
                ..placement
            },
        );
        let here = bounds_on_page(symbol, &lifted);
        if others.iter().any(|o| overlaps(here, *o))
            || sheet.is_some_and(|s| off_sheet(s, here).is_some())
        {
            return (out, Some(lifted.origin));
        }
        out.push(origin);
    }
    (out, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_drag_a_little_short_of_a_position_still_places_it() {
        assert_eq!(count_for(0.0, 8.0), 1);
        assert_eq!(count_for(5.0, 8.0), 1, "a drag of less than a pitch is one");
        assert_eq!(count_for(15.0, 8.0), 3, "1 mm short of the third");
        assert_eq!(count_for(-15.9, 8.0), 3, "to the left too");
        assert_eq!(count_for(13.0, 8.0), 2, "3 mm short is too far");
    }

    #[test]
    fn the_axis_flips_only_past_the_hysteresis() {
        let mut row = RowDrag::new(p(0.0, 0.0));
        row.follow(p(20.0, 5.0), 8.0);
        assert!(row.horizontal);
        // The vertical distance leads by 6: still horizontal.
        row.follow(p(10.0, 16.0), 8.0);
        assert!(row.horizontal);
        // By 14: it switches, and back only past 8 again.
        row.follow(p(10.0, 24.0), 8.0);
        assert!(!row.horizontal);
        row.follow(p(30.0, 24.0), 8.0);
        assert!(!row.horizontal);
        row.follow(p(40.0, 24.0), 8.0);
        assert!(row.horizontal);
    }
}
