//! Cabinet layout engine (WS-15). Pure geometry on a mounting plate:
//! footprints, collisions, clearances and fit. See `docs/design/cabinet-layout.md`.
//!
//! Millimetres, origin top left, x right, y down. Nothing here mutates a
//! project; the model storage and commands come later.

pub mod arrange;
pub mod assembly;
pub mod autoplan;
pub mod check;
pub mod collide;
pub mod cutout_cards;
pub mod drill;
pub mod drill_plan;
pub mod enclosure;
pub mod entries;
pub mod entry_project;
pub mod entry_space;
pub mod entry_work;
pub mod fit;
pub mod heat;
pub mod marks;
pub mod model;
pub mod mount;
pub mod openings;
pub mod plan;
pub mod plate_drawing;
pub mod railedit;
pub mod regroup;
pub mod reuse;
pub mod rule_words;
pub mod rules;
pub mod site;
pub mod sizing;
pub mod sizing_model;
pub mod spec;
pub mod spec_cooling;
pub mod spec_fit;
pub mod spec_output;
pub mod state;
pub mod stock;
pub mod surface_rules;
pub mod surface_summary;
pub mod surfaces;
pub mod swing;
pub mod template;
pub mod workpack;

/// Footprint used for a device whose part has no dimensions (marked guessed).
pub const DEFAULT_FOOTPRINT_MM: (f64, f64) = (45.0, 90.0);
/// Default edge-to-edge gap between devices.
pub const DEFAULT_CLEARANCE_MM: f64 = 10.0;

/// Axis-aligned rectangle on the plate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn area(&self) -> f64 {
        self.w * self.h
    }
    /// True when the interiors overlap (touching edges do not count).
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    /// True when `o` lies completely inside `self`.
    pub fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }
    /// Edge-to-edge distance; 0 when overlapping or touching.
    pub fn gap(&self, o: &Rect) -> f64 {
        let dx = (o.x - self.right()).max(self.x - o.right()).max(0.0);
        let dy = (o.y - self.bottom()).max(self.y - o.bottom()).max(0.0);
        dx.hypot(dy)
    }
}

/// Size of a device from its part; `guessed` when the part had no size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
    pub guessed: bool,
}

impl Size {
    /// Size from optional part dimensions; zero or missing falls back to the default.
    pub fn from_part(width: Option<f64>, height: Option<f64>) -> Size {
        match (width, height) {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Size {
                width: w,
                height: h,
                guessed: false,
            },
            _ => Size {
                width: DEFAULT_FOOTPRINT_MM.0,
                height: DEFAULT_FOOTPRINT_MM.1,
                guessed: true,
            },
        }
    }
}

/// A side of a device in the plate's frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// Free space a part asks for on each side, in mm, as in its data sheet
/// (upright). `None` means the part says nothing for that side.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Margins {
    pub above: Option<f64>,
    pub below: Option<f64>,
    pub left: Option<f64>,
    pub right: Option<f64>,
}

impl Margins {
    pub fn is_empty(&self) -> bool {
        *self == Margins::default()
    }
}

/// A device placed on the plate. `rotated` is 90 degrees.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub rotated: bool,
    pub size: Size,
    /// Extra gap this device needs on every side, if more than the default.
    pub clearance: Option<f64>,
    /// Per-side gaps from the part's data; a side set here replaces
    /// `clearance` for that side.
    pub margins: Margins,
    /// The rail the device is mounted on, if any.
    pub rail: Option<u64>,
}

impl Placement {
    /// The gap this device needs on `side` (a side of the plate): its part's
    /// figure for that side, else `clearance`, else the default. A rotated
    /// device turns its sides with it, 90 degrees clockwise: what the data
    /// sheet calls above is then on the right.
    pub fn need(&self, side: Side) -> f64 {
        let m = &self.margins;
        let own = match (self.rotated, side) {
            (false, Side::Above) => m.above,
            (false, Side::Below) => m.below,
            (false, Side::Left) => m.left,
            (false, Side::Right) => m.right,
            (true, Side::Above) => m.left,
            (true, Side::Below) => m.right,
            (true, Side::Left) => m.below,
            (true, Side::Right) => m.above,
        };
        own.or(self.clearance).unwrap_or(DEFAULT_CLEARANCE_MM)
    }

    /// The largest gap this device asks for on any side.
    pub fn max_need(&self) -> f64 {
        [Side::Above, Side::Below, Side::Left, Side::Right]
            .into_iter()
            .map(|s| self.need(s))
            .fold(0.0, f64::max)
    }

    pub fn footprint(&self) -> Rect {
        let (w, h) = if self.rotated {
            (self.size.height, self.size.width)
        } else {
            (self.size.width, self.size.height)
        };
        Rect {
            x: self.x,
            y: self.y,
            w,
            h,
        }
    }
}

/// The mounting plate: usable area is the plate inside its margin.
#[derive(Debug, Clone, PartialEq)]
pub struct Plate {
    pub width: f64,
    pub height: f64,
    pub margin: f64,
}

impl Plate {
    pub fn usable(&self) -> Rect {
        Rect {
            x: self.margin,
            y: self.margin,
            w: (self.width - 2.0 * self.margin).max(0.0),
            h: (self.height - 2.0 * self.margin).max(0.0),
        }
    }
}

/// Ids of placements whose footprints overlap, each pair once, ordered.
pub fn collisions(placements: &[Placement]) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    for (i, a) in placements.iter().enumerate() {
        for b in &placements[i + 1..] {
            if a.footprint().overlaps(&b.footprint()) {
                out.push((a.id.min(b.id), a.id.max(b.id)));
            }
        }
    }
    out.sort();
    out
}

/// Ids of placements that leave the usable plate area.
pub fn outside(plate: &Plate, placements: &[Placement]) -> Vec<u64> {
    let usable = plate.usable();
    placements
        .iter()
        .filter(|p| !usable.contains(&p.footprint()))
        .map(|p| p.id)
        .collect()
}

/// Float noise below this is not a missing clearance, mm.
pub const GAP_TOLERANCE_MM: f64 = 1e-6;

/// Pairs that do not overlap but are closer than the gap they require, with
/// the actual gap. Side by side or one above the other, the requirement is
/// the larger of the two facing sides' needs ([`Placement::need`]); on a
/// diagonal it is the larger of the horizontal and vertical needs, against
/// the straight distance.
pub fn clearance_violations(placements: &[Placement]) -> Vec<(u64, u64, f64)> {
    let mut out = Vec::new();
    for (i, a) in placements.iter().enumerate() {
        for b in &placements[i + 1..] {
            let (fa, fb) = (a.footprint(), b.footprint());
            if fa.overlaps(&fb) {
                continue;
            }
            let dx = (fb.x - fa.right()).max(fa.x - fb.right());
            let dy = (fb.y - fa.bottom()).max(fa.y - fb.bottom());
            // Needs on the facing sides, horizontal then vertical.
            let (a_h, b_h) = if fb.x >= fa.right() {
                (a.need(Side::Right), b.need(Side::Left))
            } else {
                (a.need(Side::Left), b.need(Side::Right))
            };
            let (a_v, b_v) = if fb.y >= fa.bottom() {
                (a.need(Side::Below), b.need(Side::Above))
            } else {
                (a.need(Side::Above), b.need(Side::Below))
            };
            let (need, gap) = if dx > 0.0 && dy > 0.0 {
                (a_h.max(b_h).max(a_v.max(b_v)), fa.gap(&fb))
            } else if dx > 0.0 {
                (a_h.max(b_h), dx)
            } else {
                (a_v.max(b_v), dy.max(0.0))
            };
            // The planner puts devices exactly the clearance apart; float sums such as 95.4 + 25.2
            // land a hair below it, which is not a violation.
            if gap < need - GAP_TOLERANCE_MM {
                out.push((a.id.min(b.id), a.id.max(b.id), gap));
            }
        }
    }
    out.sort_by_key(|v| (v.0, v.1));
    out
}

/// Plate usage: used and free area of the usable region (overlaps counted twice).
pub fn fits(plate: &Plate, placements: &[Placement]) -> (f64, f64) {
    let used: f64 = placements.iter().map(|p| p.footprint().area()).sum();
    (used, plate.usable().area() - used)
}

/// A horizontal DIN rail or duct on the plate; devices on it are lined up
/// along `length`, starting at `x`. `(x, y)` is the start of the rail's centre
/// line, and the devices on it are centred on that line (a horizontal rail
/// passes through the vertical middle of each device, a vertical one through
/// its horizontal middle), as a DIN rail does behind the devices it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Rail {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub length: f64,
    /// Runs down from `(x, y)` instead of to the right.
    pub vertical: bool,
}

/// How wide a DIN rail lies on the plate across its run: the 35 mm of a
/// TS 35 top-hat rail, centred on [`Rail`]'s line. Ducts and rows keep out of
/// this band, not just off the line. The band is the planner's model of the
/// rail (a TS 35 centred on the line, which runs through the middle of the
/// devices on it), not a measured rail position.
pub const RAIL_BAND_MM: f64 = 35.0;

/// Default duct cross-section in mm when the model has none yet.
pub const DEFAULT_DUCT_MM: f64 = 30.0;

/// A wiring duct on the plate. Like a rail, `(x, y)` is the start of its
/// centre line, running for `length` to the right, or down when `vertical`;
/// `width` is its size across the run, centred on that line.
#[derive(Debug, Clone, PartialEq)]
pub struct Duct {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub length: f64,
    pub width: f64,
    pub vertical: bool,
}

impl Duct {
    /// The area Place all keeps rows out of for this duct: a level duct
    /// closes the whole width of the usable plate (rows are level, and a row
    /// beside the end of a short duct would turn the plate into columns that
    /// break the order of the zones); an upright one is just its own area.
    pub fn planning_block(&self, plate: &Plate) -> Rect {
        let f = self.footprint();
        if self.vertical {
            return f;
        }
        let usable = plate.usable();
        Rect {
            x: usable.x.min(f.x),
            w: usable.right().max(f.right()) - usable.x.min(f.x),
            ..f
        }
    }

    /// The plate area the duct covers.
    pub fn footprint(&self) -> Rect {
        if self.vertical {
            Rect {
                x: self.x - self.width / 2.0,
                y: self.y,
                w: self.width,
                h: self.length,
            }
        } else {
            Rect {
                x: self.x,
                y: self.y - self.width / 2.0,
                w: self.length,
                h: self.width,
            }
        }
    }
}

/// Length used on a rail: the footprint extents of its devices along the
/// rail (widths on a horizontal rail, heights on a vertical one) plus the
/// default gap between neighbours.
pub fn rail_used(rail: &Rail, placements: &[Placement]) -> f64 {
    let on: Vec<f64> = placements
        .iter()
        .filter(|p| p.rail == Some(rail.id))
        .map(|p| {
            let f = p.footprint();
            if rail.vertical { f.h } else { f.w }
        })
        .collect();
    let gaps = on.len().saturating_sub(1) as f64 * DEFAULT_CLEARANCE_MM;
    on.iter().sum::<f64>() + gaps
}

/// Rails whose devices need more length than the rail has, with the excess.
pub fn rail_overflows(rails: &[Rail], placements: &[Placement]) -> Vec<(u64, f64)> {
    rails
        .iter()
        .filter_map(|r| {
            let over = rail_used(r, placements) - r.length;
            (over > 0.0).then_some((r.id, over))
        })
        .collect()
}

/// A device whose middle is nearer than this to its rail's line counts as
/// centred on it (millimetres).
pub const RAIL_CENTRE_TOLERANCE_MM: f64 = 1.0;

/// Devices that sit on a DIN rail but not centred on it, as
/// `(device, rail, offset)`: the offset is how far the device's middle lies
/// from the rail's line across the rail (positive below or to the right of
/// it). The planners and the snap centre a device on its rail, so this finds
/// plans made before that, and devices moved by hand without leaving the rail.
/// Devices on a rail that is not in `rails` (a duct, say) are not judged.
pub fn off_centre(rails: &[Rail], placements: &[Placement]) -> Vec<(u64, u64, f64)> {
    placements
        .iter()
        .filter_map(|p| {
            let rail = rails.iter().find(|r| Some(r.id) == p.rail)?;
            let f = p.footprint();
            let off = if rail.vertical {
                f.x + f.w / 2.0 - rail.x
            } else {
                f.y + f.h / 2.0 - rail.y
            };
            (off.abs() > RAIL_CENTRE_TOLERANCE_MM).then_some((p.id, rail.id, off))
        })
        .collect()
}

/// Where a rail's line moves to so that it runs through the middle of its
/// devices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailShift {
    pub rail: u64,
    /// The rail's new start, in mm. Only the coordinate across the run changes.
    pub x: f64,
    pub y: f64,
    /// How far the line moves (positive: down or to the right).
    pub by: f64,
}

/// Moves each DIN rail's line onto the middle of the devices mounted on it,
/// leaving the devices where they are. A rail with devices of different
/// heights follows the tallest one (the one that fills the 35 mm of the
/// rail); the shorter ones stay as placed. Rails without devices, and rails
/// already within 0.05 mm, are left alone.
pub fn centre_rails(rails: &[Rail], placements: &[Placement]) -> Vec<RailShift> {
    rails
        .iter()
        .filter_map(|rail| {
            let (mid, _) = placements
                .iter()
                .filter(|p| p.rail == Some(rail.id))
                .map(|p| {
                    let f = p.footprint();
                    if rail.vertical {
                        (f.x + f.w / 2.0, f.w)
                    } else {
                        (f.y + f.h / 2.0, f.h)
                    }
                })
                .fold(None::<(f64, f64)>, |best, c| match best {
                    Some(b) if b.1 >= c.1 => Some(b),
                    _ => Some(c),
                })?;
            let line = if rail.vertical { rail.x } else { rail.y };
            let by = mid - line;
            (by.abs() > 0.05).then(|| {
                let (x, y) = if rail.vertical {
                    (mid, rail.y)
                } else {
                    (rail.x, mid)
                };
                RailShift {
                    rail: rail.id,
                    x,
                    y,
                    by,
                }
            })
        })
        .collect()
}

/// What [`centre_rails_checked`] did and could not do.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Centring {
    /// The rails to move.
    pub shifts: Vec<RailShift>,
    /// Rails left where they are because the move would put them under a duct.
    pub skipped: Vec<u64>,
    /// Devices still more than 1 mm off the middle of their rail afterwards:
    /// the shorter ones on a rail that follows its tallest device, and the
    /// devices of skipped rails.
    pub still_off: usize,
}

impl Centring {
    /// The longest move, in mm.
    pub fn largest(&self) -> f64 {
        self.shifts.iter().map(|s| s.by.abs()).fold(0.0, f64::max)
    }
}

/// [`centre_rails`], leaving out a rail whose move would put it under a duct
/// it did not lie under, and counting the devices that stay off the middle.
pub fn centre_rails_checked(rails: &[Rail], ducts: &[Duct], placements: &[Placement]) -> Centring {
    let under = |rails: &[Rail], rail: u64| -> Vec<u64> {
        duct_overlaps(ducts, rails, &[])
            .iter()
            .filter_map(|o| match o.hit {
                DuctHit::Rail { id, .. } if id == rail => Some(o.duct),
                _ => None,
            })
            .collect()
    };
    let mut out = Centring::default();
    let mut after = rails.to_vec();
    for shift in centre_rails(rails, placements) {
        let before = under(rails, shift.rail);
        let mut moved = rails.to_vec();
        if let Some(r) = moved.iter_mut().find(|r| r.id == shift.rail) {
            (r.x, r.y) = (shift.x, shift.y);
        }
        if under(&moved, shift.rail)
            .iter()
            .any(|d| !before.contains(d))
        {
            out.skipped.push(shift.rail);
            continue;
        }
        if let Some(r) = after.iter_mut().find(|r| r.id == shift.rail) {
            (r.x, r.y) = (shift.x, shift.y);
        }
        out.shifts.push(shift);
    }
    out.still_off = placements
        .iter()
        .filter_map(|p| {
            let rail = after.iter().find(|r| Some(r.id) == p.rail)?;
            let f = p.footprint();
            let off = if rail.vertical {
                f.x + f.w / 2.0 - rail.x
            } else {
                f.y + f.h / 2.0 - rail.y
            };
            (off.abs() > 1.0).then_some(())
        })
        .count();
    out
}

/// What a duct lies over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DuctHit {
    /// A DIN rail runs under the duct for `by` mm of its length.
    Rail { id: u64, by: f64 },
    /// A device footprint overlaps the duct by `across` x `along` mm
    /// (across the duct, then along it).
    Device { id: u64, across: f64, along: f64 },
    /// Another duct covers the duct by `w` x `h` mm (x then y). Ducts cannot
    /// pass through each other: a junction is one duct ending against the
    /// side of the other.
    Duct { id: u64, w: f64, h: f64 },
}

/// A duct that covers part of a rail or of a device: nothing can be mounted
/// there, and the wires of the duct would run through the device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuctOverlap {
    pub duct: u64,
    pub hit: DuctHit,
}

/// How far two plate areas cover each other, in x and in y (negative or zero
/// when they only touch or lie apart).
fn duct_cover(a: &Rect, b: &Rect) -> (f64, f64) {
    (
        a.right().min(b.right()) - a.x.max(b.x),
        a.bottom().min(b.bottom()) - a.y.max(b.y),
    )
}

/// The ducts a duct would lie over, other than itself. Touching edges are
/// clear: a T or a corner is a duct ending against the side of another.
pub fn ducts_in_the_way(ducts: &[Duct], duct: &Duct) -> Vec<u64> {
    let f = duct.footprint();
    ducts
        .iter()
        .filter(|o| o.id != duct.id)
        .filter(|o| {
            let (w, h) = duct_cover(&f, &o.footprint());
            w > 1e-6 && h > 1e-6
        })
        .map(|o| o.id)
        .collect()
}

/// The nearest place for `duct` that crosses no other duct and stays on
/// `within`. Tries moving it in 5 mm steps out to 600 mm, along its run and
/// across it, nearest first; when it has no place at its full length, the
/// same with the duct shortened down to 100 mm: in 10 mm steps up to 1 m, and
/// above that by a hundredth of its length per step. Shortened lengths are
/// whole 10 mm, so they stay clean to cut by hand. `None` when there is no room. The duct itself is returned when it is already clear.
pub fn clear_duct_spot(ducts: &[Duct], duct: &Duct, within: &Rect) -> Option<Duct> {
    let fits = |d: &Duct| {
        let f = d.footprint();
        f.x >= within.x - 1e-6
            && f.y >= within.y - 1e-6
            && f.right() <= within.right() + 1e-6
            && f.bottom() <= within.bottom() + 1e-6
            && ducts_in_the_way(ducts, d).is_empty()
    };
    if fits(duct) {
        return Some(duct.clone());
    }
    if !duct.length.is_finite() || duct.length > 100_000.0 {
        return None;
    }
    let mut length = duct.length;
    while length >= 100.0 {
        for step in 0..=120 {
            let by = f64::from(step) * 5.0;
            for (dx, dy) in [
                (0.0, by),
                (0.0, -by),
                (by, 0.0),
                (-by, 0.0),
                (by, by),
                (-by, by),
                (by, -by),
                (-by, -by),
            ] {
                let moved = Duct {
                    x: duct.x + dx,
                    y: duct.y + dy,
                    length,
                    ..duct.clone()
                };
                if fits(&moved) {
                    return Some(moved);
                }
            }
        }
        // 10 mm steps for ducts up to 1 m; a longer duct is shortened by a
        // hundredth of its length per step, so the search stays bounded.
        // Rounded down to a whole 10 mm; the step is at least 10 mm, so the
        // length always falls.
        let step = if length > 1000.0 {
            length / 100.0
        } else {
            10.0
        };
        length = ((length - step) / 10.0).floor() * 10.0;
    }
    None
}

/// Ducts that lie over another duct, a rail or a device. A rail is its band
/// ([`RAIL_BAND_MM`] across, centred on its line); touching edges do not
/// count, so a duct may sit against a rail.
pub fn duct_overlaps(ducts: &[Duct], rails: &[Rail], placements: &[Placement]) -> Vec<DuctOverlap> {
    const EPS: f64 = 1e-6;
    let mut out = Vec::new();
    for (i, d) in ducts.iter().enumerate() {
        let f = d.footprint();
        // Each pair of ducts once, reported on the first of the two.
        for other in &ducts[i + 1..] {
            let (w, h) = duct_cover(&f, &other.footprint());
            if w > EPS && h > EPS {
                out.push(DuctOverlap {
                    duct: d.id,
                    hit: DuctHit::Duct { id: other.id, w, h },
                });
            }
        }
        for r in rails {
            let half = RAIL_BAND_MM / 2.0;
            let band = if r.vertical {
                Rect {
                    x: r.x - half,
                    y: r.y,
                    w: RAIL_BAND_MM,
                    h: r.length,
                }
            } else {
                Rect {
                    x: r.x,
                    y: r.y - half,
                    w: r.length,
                    h: RAIL_BAND_MM,
                }
            };
            let w = band.right().min(f.right()) - band.x.max(f.x);
            let h = band.bottom().min(f.bottom()) - band.y.max(f.y);
            if w > EPS && h > EPS {
                // How far the duct lies over the rail along the rail's run.
                let by = if r.vertical { h } else { w };
                out.push(DuctOverlap {
                    duct: d.id,
                    hit: DuctHit::Rail { id: r.id, by },
                });
            }
        }
        for p in placements {
            let o = p.footprint();
            let w = o.right().min(f.right()) - o.x.max(f.x);
            let h = o.bottom().min(f.bottom()) - o.y.max(f.y);
            if w > EPS && h > EPS {
                let (across, along) = if d.vertical { (w, h) } else { (h, w) };
                out.push(DuctOverlap {
                    duct: d.id,
                    hit: DuctHit::Device {
                        id: p.id,
                        across,
                        along,
                    },
                });
            }
        }
    }
    out
}

/// Planning keep-out around a busbar, mm: the clearance to a neighbouring device plus room for a
/// touch-protection cover. A planning figure, not a value of IEC 61439 (which sets clearances by
/// the rated impulse voltage); a bar can carry its own in the `busbar.keepout_mm` property.
pub const BUSBAR_KEEPOUT_MM: f64 = 20.0;

/// A busbar on the plate: the bar itself (`bar`, centred on its run like a duct) and the keep-out
/// around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Busbar {
    pub bar: Duct,
    pub keep_out: f64,
}

impl Busbar {
    /// The area of the bar.
    pub fn footprint(&self) -> Rect {
        self.bar.footprint()
    }

    /// The bar and its keep-out: what no device may touch.
    pub fn keep_out_rect(&self) -> Rect {
        let f = self.footprint();
        Rect {
            x: f.x - self.keep_out,
            y: f.y - self.keep_out,
            w: f.w + 2.0 * self.keep_out,
            h: f.h + 2.0 * self.keep_out,
        }
    }

    /// The area Place all keeps rows out of: like a duct, a level bar closes the whole width of
    /// the usable plate (rows are level), an upright one is its own keep-out.
    pub fn planning_block(&self, plate: &Plate) -> Rect {
        let k = self.keep_out_rect();
        if self.bar.vertical {
            return k;
        }
        let usable = plate.usable();
        Rect {
            x: usable.x.min(k.x),
            w: usable.right().max(k.right()) - usable.x.min(k.x),
            ..k
        }
    }
}

/// Devices that lie over a busbar or inside its keep-out, as `(busbar id, device id)`.
pub fn busbar_hits(busbars: &[Busbar], placements: &[Placement]) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    for b in busbars {
        let zone = b.keep_out_rect();
        for p in placements {
            if zone.overlaps(&p.footprint()) {
                out.push((b.bar.id, p.id));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: u64, x: f64, y: f64, w: f64, h: f64) -> Placement {
        Placement {
            id,
            x,
            y,
            rotated: false,
            size: Size::from_part(Some(w), Some(h)),
            clearance: None,
            margins: Margins::default(),
            rail: None,
        }
    }

    #[test]
    fn a_shortened_duct_has_a_whole_10_mm_length() {
        let mine = Duct {
            id: 1,
            x: 10.0,
            y: 50.0,
            length: 1234.0,
            width: 50.0,
            vertical: false,
        };
        let within = Rect {
            x: 0.0,
            y: 0.0,
            w: 1105.0,
            h: 200.0,
        };
        let spot = clear_duct_spot(&[], &mine, &within).unwrap();
        assert!(spot.length < 1234.0);
        assert_eq!(spot.length % 10.0, 0.0);
    }

    #[test]
    fn a_very_long_duct_with_no_room_is_given_up_on_quickly() {
        let wall = |id: u64, y: f64| Duct {
            id,
            x: 0.0,
            y,
            length: 100_000.0,
            width: 50.0,
            vertical: false,
        };
        // Every spot within reach is covered by a long duct.
        let ducts: Vec<Duct> = (0..40)
            .map(|i| wall(i + 1, 10.0 + f64::from(i as u32) * 30.0))
            .collect();
        let mine = Duct {
            id: 99,
            x: 0.0,
            y: 600.0,
            length: 99_000.0,
            width: 50.0,
            vertical: false,
        };
        let within = Rect {
            x: 0.0,
            y: 0.0,
            w: 100_000.0,
            h: 1300.0,
        };
        let t = std::time::Instant::now();
        let spot = clear_duct_spot(&ducts, &mine, &within);
        assert!(spot.is_none());
        // Generous: it only guards against the search running for minutes.
        assert!(t.elapsed().as_secs_f64() < 30.0);
    }

    #[test]
    fn a_device_off_the_middle_of_its_rail_is_found() {
        let rail = |vertical| Rail {
            id: 1,
            x: 100.0,
            y: 100.0,
            length: 300.0,
            vertical,
        };
        let on = |x: f64, y: f64| Placement {
            rail: Some(1),
            ..p(5, x, y, 40.0, 90.0)
        };
        // Horizontal rail at y 100: a 90 mm device is centred at top 55.
        assert!(off_centre(&[rail(false)], &[on(120.0, 55.0)]).is_empty());
        // Within the 1 mm tolerance.
        assert!(off_centre(&[rail(false)], &[on(120.0, 55.8)]).is_empty());
        // The old convention: the line on the device's top edge, 45 mm off.
        assert_eq!(
            off_centre(&[rail(false)], &[on(120.0, 100.0)]),
            vec![(5, 1, 45.0)]
        );
        // Vertical rail at x 100: a 40 mm wide device is centred at left 80.
        assert!(off_centre(&[rail(true)], &[on(80.0, 120.0)]).is_empty());
        assert_eq!(
            off_centre(&[rail(true)], &[on(100.0, 120.0)]),
            vec![(5, 1, 20.0)]
        );
        // Not on a rail, or on one that is not a DIN rail here: not judged.
        let mut free = on(120.0, 100.0);
        free.rail = None;
        assert!(off_centre(&[rail(false)], &[free]).is_empty());
        let mut on_duct = on(120.0, 100.0);
        on_duct.rail = Some(9);
        assert!(off_centre(&[rail(false)], &[on_duct]).is_empty());
    }

    #[test]
    fn a_rail_moves_to_the_middle_of_its_devices_which_stay_put() {
        let rails = [
            Rail {
                id: 1,
                x: 10.0,
                y: 100.0,
                length: 300.0,
                vertical: false,
            },
            Rail {
                id: 2,
                x: 50.0,
                y: 20.0,
                length: 200.0,
                vertical: true,
            },
            Rail {
                id: 3,
                x: 0.0,
                y: 400.0,
                length: 100.0,
                vertical: false,
            },
        ];
        let mut a = p(1, 20.0, 100.0, 40.0, 90.0);
        a.rail = Some(1);
        let mut small = p(2, 80.0, 110.0, 20.0, 20.0);
        small.rail = Some(1);
        let mut v = p(3, 60.0, 30.0, 40.0, 50.0);
        v.rail = Some(2);
        let shifts = centre_rails(&rails, &[a.clone(), small, v]);
        // Rail 1 follows the tallest device (middle 145); rail 2 runs down
        // through the middle of its device (x 80); rail 3 has no devices.
        assert_eq!(shifts.len(), 2);
        assert_eq!((shifts[0].rail, shifts[0].x, shifts[0].y), (1, 10.0, 145.0));
        assert_eq!(shifts[0].by, 45.0);
        assert_eq!((shifts[1].rail, shifts[1].x, shifts[1].y), (2, 80.0, 20.0));
        // Centred already: nothing to do.
        let done = [Rail {
            y: 145.0,
            ..rails[0]
        }];
        assert!(centre_rails(&done, &[a]).is_empty());
    }

    #[test]
    fn a_rail_that_would_move_under_a_duct_stays_and_mixed_heights_are_counted() {
        let rail = Rail {
            id: 1,
            x: 0.0,
            y: 100.0,
            length: 300.0,
            vertical: false,
        };
        let mut tall = p(1, 20.0, 100.0, 40.0, 90.0);
        tall.rail = Some(1);
        let mut small = p(2, 80.0, 100.0, 20.0, 20.0);
        small.rail = Some(1);
        // No duct: the rail follows the tall device (middle 145); the small
        // device (middle 110) stays 35 mm off.
        let free = centre_rails_checked(
            std::slice::from_ref(&rail),
            &[],
            &[tall.clone(), small.clone()],
        );
        assert_eq!(free.shifts.len(), 1);
        assert_eq!(free.largest(), 45.0);
        assert_eq!(free.still_off, 1);
        assert!(free.skipped.is_empty());
        // A duct just below the rail's band (band 82.5 to 117.5): moving the
        // line to 145 would put the band (127.5 to 162.5) over the duct.
        let duct = Duct {
            id: 9,
            x: 0.0,
            y: 150.0,
            length: 300.0,
            width: 25.0,
            vertical: false,
        };
        let blocked =
            centre_rails_checked(std::slice::from_ref(&rail), &[duct], &[tall.clone(), small]);
        assert!(blocked.shifts.is_empty());
        assert_eq!(blocked.skipped, vec![1]);
        assert_eq!(blocked.still_off, 2);
    }

    #[test]
    fn a_duct_over_the_rail_band_overlaps_though_not_the_line() {
        let rail = Rail {
            id: 1,
            x: 0.0,
            y: 100.0,
            length: 300.0,
            vertical: false,
        };
        let duct = |y: f64| Duct {
            id: 9,
            x: 0.0,
            y,
            length: 300.0,
            width: 25.0,
            vertical: false,
        };
        // Centre 70: the duct spans 57.5 to 82.5, the band starts at 82.5.
        assert!(duct_overlaps(&[duct(70.0)], std::slice::from_ref(&rail), &[]).is_empty());
        // Centre 75 reaches 87.5: 5 mm into the band, though 12.5 mm from the line.
        let hit = duct_overlaps(&[duct(75.0)], std::slice::from_ref(&rail), &[]);
        assert_eq!(
            hit,
            vec![DuctOverlap {
                duct: 9,
                hit: DuctHit::Rail { id: 1, by: 300.0 }
            }]
        );
    }

    #[test]
    fn touching_is_not_a_collision_overlap_is() {
        let v = [p(1, 0.0, 0.0, 50.0, 50.0), p(2, 50.0, 0.0, 50.0, 50.0)];
        assert!(collisions(&v).is_empty());
        let v = [p(1, 0.0, 0.0, 50.0, 50.0), p(2, 49.0, 0.0, 50.0, 50.0)];
        assert_eq!(collisions(&v), vec![(1, 2)]);
    }

    #[test]
    fn rotation_swaps_the_footprint() {
        let mut a = p(1, 0.0, 0.0, 20.0, 80.0);
        a.rotated = true;
        let f = a.footprint();
        assert_eq!((f.w, f.h), (80.0, 20.0));
    }

    #[test]
    fn missing_size_is_guessed_never_zero() {
        let s = Size::from_part(None, Some(30.0));
        assert!(s.guessed);
        assert_eq!((s.width, s.height), DEFAULT_FOOTPRINT_MM);
        assert!(!Size::from_part(Some(10.0), Some(10.0)).guessed);
    }

    #[test]
    fn clearance_uses_the_larger_requirement() {
        let mut a = p(1, 0.0, 0.0, 50.0, 50.0);
        let b = p(2, 0.0, 70.0, 50.0, 50.0);
        assert!(clearance_violations(&[a.clone(), b.clone()]).is_empty());
        a.clearance = Some(30.0);
        let v = clearance_violations(&[a, b]);
        assert_eq!(v, vec![(1, 2, 20.0)]);
    }

    #[test]
    fn part_margins_apply_to_the_facing_sides_only() {
        let mut drive = p(1, 0.0, 0.0, 50.0, 50.0);
        drive.margins.above = Some(100.0);
        drive.margins.below = Some(100.0);
        // 20 mm to the right: the drive asks nothing sideways.
        let right = p(2, 70.0, 0.0, 50.0, 50.0);
        assert!(clearance_violations(&[drive.clone(), right]).is_empty());
        // 20 mm below: its 100 mm below clears nothing.
        let below = p(3, 0.0, 70.0, 50.0, 50.0);
        assert_eq!(
            clearance_violations(&[drive.clone(), below.clone()]),
            vec![(1, 3, 20.0)]
        );
        // The neighbour's own figure for the facing side counts too.
        let mut above = p(4, 0.0, -70.0, 50.0, 50.0);
        above.margins.below = Some(40.0);
        let plain = p(5, 0.0, 70.0, 50.0, 50.0);
        assert_eq!(clearance_violations(&[above, plain.clone()]).len(), 0);
        let mut tall = p(6, 0.0, 0.0, 50.0, 50.0);
        tall.margins.below = Some(40.0);
        assert_eq!(clearance_violations(&[tall, plain]), vec![(5, 6, 20.0)]);
    }

    #[test]
    fn a_rotated_device_turns_its_margins() {
        let mut a = p(1, 0.0, 0.0, 20.0, 80.0);
        a.margins.above = Some(30.0);
        assert_eq!(a.need(Side::Above), 30.0);
        assert_eq!(a.need(Side::Right), DEFAULT_CLEARANCE_MM);
        a.rotated = true;
        assert_eq!(a.need(Side::Right), 30.0);
        assert_eq!(a.need(Side::Above), DEFAULT_CLEARANCE_MM);
        assert_eq!(a.max_need(), 30.0);
    }

    #[test]
    fn diagonal_gap_is_euclidean() {
        let a = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let b = Rect {
            x: 13.0,
            y: 14.0,
            w: 10.0,
            h: 10.0,
        };
        assert_eq!(a.gap(&b), 5.0);
    }

    #[test]
    fn outside_respects_the_margin() {
        let plate = Plate {
            width: 200.0,
            height: 200.0,
            margin: 10.0,
        };
        let v = [
            p(1, 10.0, 10.0, 50.0, 50.0),
            p(2, 5.0, 10.0, 50.0, 50.0),
            p(3, 150.0, 150.0, 50.0, 50.0),
        ];
        assert_eq!(outside(&plate, &v), vec![2, 3]);
    }

    #[test]
    fn fits_reports_used_and_free() {
        let plate = Plate {
            width: 120.0,
            height: 120.0,
            margin: 10.0,
        };
        let (used, free) = fits(&plate, &[p(1, 10.0, 10.0, 50.0, 50.0)]);
        assert_eq!((used, free), (2500.0, 10000.0 - 2500.0));
    }

    #[test]
    fn rail_overflow_counts_gaps() {
        let rail = Rail {
            vertical: false,
            id: 7,
            x: 0.0,
            y: 0.0,
            length: 100.0,
        };
        let mut a = p(1, 0.0, 0.0, 45.0, 90.0);
        let mut b = p(2, 55.0, 0.0, 45.0, 90.0);
        a.rail = Some(7);
        b.rail = Some(7);
        assert_eq!(rail_used(&rail, &[a.clone(), b.clone()]), 100.0);
        assert!(rail_overflows(std::slice::from_ref(&rail), &[a.clone(), b.clone()]).is_empty());
        let mut c = p(3, 110.0, 0.0, 20.0, 90.0);
        c.rail = Some(7);
        assert_eq!(rail_overflows(&[rail], &[a, b, c]), vec![(7, 30.0)]);
    }

    #[test]
    fn vertical_rail_counts_heights() {
        let rail = Rail {
            id: 7,
            x: 0.0,
            y: 0.0,
            length: 100.0,
            vertical: true,
        };
        let mut a = p(1, 0.0, 0.0, 20.0, 40.0);
        let mut b = p(2, 0.0, 50.0, 60.0, 40.0);
        a.rail = Some(7);
        b.rail = Some(7);
        assert_eq!(rail_used(&rail, &[a.clone(), b.clone()]), 90.0);
        let mut c = p(3, 0.0, 90.0, 10.0, 30.0);
        c.rail = Some(7);
        assert_eq!(rail_overflows(&[rail], &[a, b, c]), vec![(7, 30.0)]);
    }
}
