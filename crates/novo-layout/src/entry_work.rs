//! Cable entries in the workshop and the parts list (slice E3 of `docs/design/cable-entries.md`):
//! where each entry's hole is machined, the gland plates, the nut and thread data of the gland
//! sizes, and the parts a set of entries needs. Pure, like [`crate::entries`].
//!
//! Exact to the model: the hole diameter (from the gland table or the typed plain hole) and the
//! position the designer states. Planning rules, marked so in the drill plan: the depth of a
//! hole on the floor, roof or a side wall when no `depth` is stated (mid-depth). Typical figures,
//! marked "typical" in the parts list: gland size data until a part is chosen.

use crate::drill::{CutoutRow, CutoutShape, HoleRow, Surface, mm};
use crate::entries::{Entry, Side, Size};
use crate::state::CabinetLayout;

/// Property prefix of gland plate definitions.
pub const PLATE_PREFIX: &str = "entryplate.";

/// Prefix of the drill sheet of a gland plate (`gland plate gp1`).
pub const PLATE_SHEET_PREFIX: &str = "gland plate ";

/// Thread and nut data of a gland size: typical polyamide gland, the figures differ by maker by
/// a millimetre or two, so the parts list marks rows built from them "typical".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlandDims {
    pub name: &'static str,
    /// Thread pitch, mm (metric fine 1.5, PG 1.27 to 1.59).
    pub pitch_mm: f64,
    /// Wrench size of the lock nut across flats, mm.
    pub wrench_mm: f64,
}

impl GlandDims {
    /// Width of the nut across its corners (a hexagon): the room one gland takes on the wall.
    pub fn across_corners_mm(&self) -> f64 {
        self.wrench_mm / (std::f64::consts::PI / 6.0).cos()
    }
}

const fn d(name: &'static str, pitch_mm: f64, wrench_mm: f64) -> GlandDims {
    GlandDims {
        name,
        pitch_mm,
        wrench_mm,
    }
}

/// Dimensions of every size of [`crate::entries::GLANDS`].
pub const DIMS: [GlandDims; 19] = [
    d("M12", 1.5, 15.0),
    d("M16", 1.5, 20.0),
    d("M20", 1.5, 24.0),
    d("M25", 1.5, 30.0),
    d("M32", 1.5, 36.0),
    d("M40", 1.5, 46.0),
    d("M50", 1.5, 57.0),
    d("M63", 1.5, 68.0),
    d("M75", 1.5, 80.0),
    d("PG7", 1.27, 15.0),
    d("PG9", 1.41, 19.0),
    d("PG11", 1.41, 22.0),
    d("PG13.5", 1.41, 24.0),
    d("PG16", 1.41, 27.0),
    d("PG21", 1.59, 33.0),
    d("PG29", 1.59, 42.0),
    d("PG36", 1.59, 53.0),
    d("PG42", 1.59, 60.0),
    d("PG48", 1.59, 65.0),
];

/// The dimensions of the gland called `name` (any case).
pub fn dims(name: &str) -> Option<GlandDims> {
    DIMS.iter()
        .find(|g| g.name.eq_ignore_ascii_case(name))
        .copied()
}

/// A gland plate: a rectangle on a wall that carries entries.
/// `entryplate.<name>` = `"<wall> X Y W H [cut WxH] [part ORDER] [depth D]"`, the position given
/// like an entry's (the rectangle's top left, plate millimetres); `W` runs along the wall's first
/// direction (across for floor and roof, toward the door for the side walls) and `H` along its
/// second. `cut` is the opening in the wall from the maker's drawing, centred under the plate; it
/// is never worked out from the plate's size. `depth` is from the back wall to the plate's near
/// edge.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryPlate {
    pub name: String,
    pub side: Side,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// The maker's opening in the wall, `(W, H)`; `None` while it is not known.
    pub cut: Option<(f64, f64)>,
    pub part: Option<String>,
    pub depth_mm: Option<f64>,
    /// Holes the plate is delivered with, `(gland size, count)`; the unused ones need blanking
    /// plugs.
    pub punched: Vec<(String, u32)>,
    /// Diameter of the screw holes that fix the plate to the wall; `None` for a plate that
    /// is fixed some other way (`fix none`).
    pub fix_dia_mm: Option<f64>,
}

/// Diameter of the plate fixing holes unless stated (M5 clearance, like a DIN rail's).
pub const PLATE_FIX_DIA_MM: f64 = 5.5;
/// Distance of a plate fixing hole from the plate edge, mm.
pub const PLATE_FIX_INSET_MM: f64 = 10.0;
/// Largest distance between two fixing holes along a plate edge, mm.
pub const PLATE_FIX_PITCH_MM: f64 = 150.0;

impl EntryPlate {
    /// Fixing hole centres relative to the plate's top left: the four corners and, on a side
    /// longer than the pitch, evenly spaced holes between them (planning rule).
    pub fn fixing_holes(&self) -> Vec<(f64, f64)> {
        if self.fix_dia_mm.is_none() {
            return Vec::new();
        }
        let axis = |len: f64| -> Vec<f64> {
            let span = len - 2.0 * PLATE_FIX_INSET_MM;
            if span <= 0.0 {
                return vec![len / 2.0];
            }
            let n = (span / PLATE_FIX_PITCH_MM).ceil().max(1.0) as usize;
            (0..=n)
                .map(|i| PLATE_FIX_INSET_MM + span * i as f64 / n as f64)
                .collect()
        };
        let (xs, ys) = (axis(self.w), axis(self.h));
        let mut out = Vec::new();
        for (i, &x) in xs.iter().enumerate() {
            for (j, &y) in ys.iter().enumerate() {
                let edge = i == 0 || i + 1 == xs.len() || j == 0 || j + 1 == ys.len();
                if edge {
                    out.push((x, y));
                }
            }
        }
        out
    }

    /// The distance of the plate's centre from the back wall, when `depth` is stated: on a side
    /// wall `W` runs toward the door, on the floor and roof `H` does.
    pub fn centre_depth(&self) -> Option<f64> {
        let toward_door = match self.side {
            Side::Left | Side::Right => self.w,
            _ => self.h,
        };
        self.depth_mm.map(|d| d + toward_door / 2.0)
    }

    /// Whether a planned fixing hole would reach into the opening.
    fn fixing_in_cut(&self, dia: f64) -> bool {
        self.cut.is_some_and(|(cw, ch)| {
            self.fixing_holes().iter().any(|(x, y)| {
                (x - self.w / 2.0).abs() < (cw + dia) / 2.0
                    && (y - self.h / 2.0).abs() < (ch + dia) / 2.0
            })
        })
    }

    /// Whether the entry's hole lies partly over the wall outside the known opening.
    pub fn hole_past_cut(&self, e: &Entry) -> bool {
        self.cut.is_some_and(|(cw, ch)| {
            let r = e.size.hole_mm() / 2.0;
            let (x, y) = (e.x - self.x - self.w / 2.0, e.y - self.y - self.h / 2.0);
            x.abs() + r > cw / 2.0 || y.abs() + r > ch / 2.0
        })
    }

    pub fn parse(name: &str, text: &str) -> Result<EntryPlate, String> {
        let bad = |why: &str| format!("{PLATE_PREFIX}{name}: {why}");
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.len() < 5 {
            return Err(bad("expected \"<wall> X Y W H\""));
        }
        let side = Side::from_key(&words[0].to_ascii_lowercase())
            .ok_or_else(|| bad("the wall is bottom, top, left, right, roof or floor"))?;
        let num = |s: &str| {
            s.replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        };
        let n: Vec<Option<f64>> = words[1..5].iter().map(|w| num(w)).collect();
        let [Some(x), Some(y), Some(w), Some(h)] = n[..] else {
            return Err(bad("X, Y, W and H are numbers in mm"));
        };
        if w <= 0.0 || h <= 0.0 {
            return Err(bad("the plate has a width and a height above 0"));
        }
        let mut plate = EntryPlate {
            name: name.trim().to_ascii_lowercase(),
            side,
            x,
            y,
            w,
            h,
            cut: None,
            part: None,
            depth_mm: None,
            punched: Vec::new(),
            fix_dia_mm: Some(PLATE_FIX_DIA_MM),
        };
        let mut i = 5;
        while i < words.len() {
            let word = words[i].to_ascii_lowercase();
            let Some(value) = words.get(i + 1) else {
                return Err(bad(&format!("\"{word}\" needs a value")));
            };
            match word.as_str() {
                "part" => plate.part = Some((*value).to_owned()),
                "cut" => {
                    let lower = value.to_ascii_lowercase();
                    let size = lower
                        .split_once('x')
                        .and_then(|(a, b)| Some((num(a)?, num(b)?)))
                        .filter(|&(a, b)| a > 0.0 && b > 0.0 && a < w && b < h)
                        .ok_or_else(|| {
                            bad("\"cut\" is the opening WxH in mm, smaller than the plate")
                        })?;
                    plate.cut = Some(size);
                }
                "depth" => {
                    plate.depth_mm = Some(
                        num(value)
                            .filter(|d| *d >= 0.0)
                            .ok_or_else(|| bad("\"depth\" is a distance in mm, 0 or more"))?,
                    )
                }
                "fix" => {
                    plate.fix_dia_mm =
                        if value.eq_ignore_ascii_case("none") {
                            None
                        } else {
                            Some(num(value).filter(|d| *d > 0.0).ok_or_else(|| {
                                bad("\"fix\" is a hole diameter in mm, or \"none\"")
                            })?)
                        }
                }
                "punched" => {
                    for part in value.split(',') {
                        let parsed = part.split_once(':').and_then(|(size, n)| {
                            Some((crate::entries::gland(size)?.name, n.parse::<u32>().ok()?))
                        });
                        let Some((size, n)) = parsed else {
                            return Err(bad("\"punched\" is sizes and counts like M25:4,M20:2"));
                        };
                        plate.punched.push((size.to_owned(), n));
                    }
                }
                other => return Err(bad(&format!("\"{other}\" is not understood"))),
            }
            i += 2;
        }
        Ok(plate)
    }

    /// The drill sheet that holds this plate's holes.
    pub fn sheet(&self) -> String {
        format!("{PLATE_SHEET_PREFIX}{}", self.name)
    }
}

/// Reads every `entryplate.<name>` property (name with the prefix removed).
pub fn parse_plates(props: &[(String, String)]) -> (Vec<EntryPlate>, Vec<String>) {
    let (mut list, mut problems) = (Vec::new(), Vec::new());
    for (name, text) in props {
        match EntryPlate::parse(name, text) {
            Ok(p) => list.push(p),
            Err(e) => problems.push(e),
        }
    }
    (list, problems)
}

/// Where a point given in plate millimetres lands on a wall: the wall's surface name and the
/// point in that surface's frame (`docs` of [`crate::surfaces`]: floor and roof `u` across and `v`
/// from the back wall; side walls `u` from the back wall and `v` down). `depth` is the distance
/// from the back wall, `None` for mid-depth.
pub fn on_wall(
    layout: &CabinetLayout,
    side: Side,
    x: f64,
    y: f64,
    depth: Option<f64>,
) -> Option<(&'static str, f64, f64)> {
    let e = layout.enclosure.as_ref()?;
    let z = depth.unwrap_or(e.depth / 2.0);
    let plate_x = e.plate_left(&layout.plate);
    let plate_y = ((e.height - layout.plate.height) / 2.0).max(0.0);
    Some(match side {
        Side::Bottom | Side::Floor => ("floor", plate_x + x, z),
        Side::Top | Side::Roof => ("roof", plate_x + x, z),
        Side::Left => ("left", z, plate_y + y),
        Side::Right => ("right", z, plate_y + y),
    })
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The room one entry takes on its wall, mm across: the lock nut's corners, or the plain hole.
pub(crate) fn footprint_mm(size: Size) -> f64 {
    match size {
        Size::Gland(g) => dims(g.name).map_or(g.hole_mm, |d| d.across_corners_mm()),
        Size::Hole { dia_mm } => dia_mm,
    }
}

fn surface_of(layout: &CabinetLayout, name: &str) -> Option<Surface> {
    layout
        .surface_sizes
        .contains_key(name)
        .then(|| Surface::Named(name.to_owned()))
}

/// Why the place of a hole on its wall cannot be given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoPlace {
    /// No enclosure size is set: there is no wall to measure on.
    NoEnclosure,
    /// The entry names a gland plate nobody defined.
    NoSuchPlate(String),
    /// The entry lies outside the gland plate it names.
    OutsidePlate(String),
}

/// Where the hole of an entry is on its wall, `(wall, u, v)` in that surface's frame (floor and
/// roof `u` from the left, `v` from the back wall; side walls `u` from the back wall, `v` from the
/// top). A hole in a gland plate is the plate's place plus the hole's place on the plate, the
/// same sum [`drill_rows`] drills: the plate's sheet measures from the plate's top left.
pub fn hole_place(layout: &CabinetLayout, e: &Entry) -> Result<(&'static str, f64, f64), NoPlace> {
    let Some(name) = &e.plate else {
        return on_wall(layout, e.side, e.x, e.y, e.depth_mm).ok_or(NoPlace::NoEnclosure);
    };
    let p = layout
        .entry_plates
        .iter()
        .find(|p| &p.name == name)
        .ok_or_else(|| NoPlace::NoSuchPlate(name.clone()))?;
    let (lx, ly) = (e.x - p.x, e.y - p.y);
    if lx < 0.0 || ly < 0.0 || lx > p.w || ly > p.h {
        return Err(NoPlace::OutsidePlate(name.clone()));
    }
    let (wall, u, v) = on_wall(
        layout,
        p.side,
        p.x + p.w / 2.0,
        p.y + p.h / 2.0,
        p.centre_depth(),
    )
    .ok_or(NoPlace::NoEnclosure)?;
    Ok((wall, u - p.w / 2.0 + lx, v - p.h / 2.0 + ly))
}

/// What the entries add to the drill table: the entry holes as round cut-outs on their wall (on
/// the gland plate's own sheet when the entry names one), the gland plates as rectangular
/// cut-outs of their wall, and a sentence for everything that cannot be drilled. The source of
/// an entry row is `Entry <name>`, of a plate `Gland plate <name>`.
pub fn drill_rows(
    layout: &CabinetLayout,
    holes: &mut Vec<HoleRow>,
    cutouts: &mut Vec<CutoutRow>,
    problems: &mut Vec<String>,
) {
    for p in &layout.entry_plates {
        let Some((wall, u, v)) = on_wall(
            layout,
            p.side,
            p.x + p.w / 2.0,
            p.y + p.h / 2.0,
            p.centre_depth(),
        ) else {
            problems.push(format!(
                "Gland plate {}: no enclosure is set, so its cut-out cannot be placed.",
                p.name
            ));
            continue;
        };
        let Some(surface) = surface_of(layout, wall) else {
            problems.push(format!(
                "Gland plate {} is on the {wall}, which this enclosure does not have.",
                p.name
            ));
            continue;
        };
        let Some((cw, ch)) = p.cut else {
            problems.push(format!(
                "Gland plate {}: the maker's cut-out is not known (add \"cut WxH\"), so neither it nor the fixing holes are drilled.",
                p.name
            ));
            continue;
        };
        if let Some(dia) = p.fix_dia_mm {
            if p.fixing_in_cut(dia) {
                problems.push(format!(
                    "Gland plate {}: the planned fixing holes would reach into the cut-out; take them from the maker's drawing.",
                    p.name
                ));
            } else {
                for (fx, fy) in p.fixing_holes() {
                    holes.push(HoleRow {
                        no: 0,
                        surface: surface.clone(),
                        dia,
                        x: round2(u - p.w / 2.0 + fx),
                        y: round2(v - p.h / 2.0 + fy),
                        source: format!("Gland plate {} fixing", p.name),
                    });
                }
            }
        }
        cutouts.push(CutoutRow {
            no: 0,
            surface,
            shape: CutoutShape::Rect { w: cw, h: ch },
            x: round2(u),
            y: round2(v),
            source: format!("Gland plate {}", p.name),
        });
    }
    for p in &layout.entry_plates {
        for (size, n) in unused_punched(p, &layout.entries) {
            if n < 0 {
                problems.push(format!(
                    "Gland plate {} has {} {size} holes and {} entries of that size.",
                    p.name,
                    p.punched
                        .iter()
                        .find(|(s, _)| *s == size)
                        .map_or(0, |x| x.1),
                    p.punched
                        .iter()
                        .find(|(s, _)| *s == size)
                        .map_or(0, |x| x.1) as i64
                        - n
                ));
            }
        }
    }
    let mut placed: Vec<(Surface, f64, f64, f64, &str)> = Vec::new();
    for e in &layout.entries {
        let dia = e.size.hole_mm();
        let plate = e
            .plate
            .as_ref()
            .and_then(|n| layout.entry_plates.iter().find(|p| &p.name == n));
        if let Some(p) = plate.filter(|p| p.hole_past_cut(e)) {
            problems.push(format!(
                "Entry {}: its hole reaches past the cut-out of gland plate {}.",
                e.name, p.name
            ));
        }
        let (surface, x, y) = match (&e.plate, plate) {
            (Some(name), None) => {
                problems.push(format!(
                    "Entry {}: gland plate {name} is not defined (entryplate.{name}), so the hole is not in the drill table.",
                    e.name
                ));
                continue;
            }
            (_, Some(p)) => {
                let (lx, ly) = (e.x - p.x, e.y - p.y);
                if lx < 0.0 || ly < 0.0 || lx > p.w || ly > p.h {
                    problems.push(format!(
                        "Entry {} lies outside gland plate {}, so the hole is not in the drill table.",
                        e.name, p.name
                    ));
                    continue;
                }
                (Surface::Named(p.sheet()), lx, ly)
            }
            (None, None) => {
                let Some((wall, u, v)) = on_wall(layout, e.side, e.x, e.y, e.depth_mm) else {
                    problems.push(format!(
                        "Entry {}: no enclosure is set, so the hole cannot be placed on a wall.",
                        e.name
                    ));
                    continue;
                };
                let Some(surface) = surface_of(layout, wall) else {
                    problems.push(format!(
                        "Entry {} is on the {wall}, which this enclosure does not have.",
                        e.name
                    ));
                    continue;
                };
                (surface, u, v)
            }
        };
        placed.push((surface.clone(), x, y, footprint_mm(e.size), &e.name));
        cutouts.push(CutoutRow {
            no: 0,
            surface,
            shape: CutoutShape::Round { dia },
            x: round2(x),
            y: round2(y),
            source: format!("Entry {}", e.name),
        });
    }
    for (i, a) in placed.iter().enumerate() {
        for b in &placed[i + 1..] {
            if a.0 != b.0 {
                continue;
            }
            let (dist, need) = ((a.1 - b.1).hypot(a.2 - b.2), (a.3 + b.3) / 2.0);
            if dist < need {
                problems.push(format!(
                    "Entries {} and {} are {} mm apart; their lock nuts need {} mm, so they touch.",
                    a.4,
                    b.4,
                    mm(round2(dist)),
                    mm(round2(need))
                ));
            }
        }
    }
}

/// Punched holes of a plate not taken by an entry, `(size, free)`; negative when entries of
/// that size outnumber the holes. Entries of a size the plate has no holes for count too.
pub fn unused_punched(p: &EntryPlate, entries: &[Entry]) -> Vec<(String, i64)> {
    let on_plate = |size: &str| {
        entries
            .iter()
            .filter(|e| {
                e.plate.as_deref() == Some(p.name.as_str())
                    && matches!(e.size, Size::Gland(g) if g.name == size)
            })
            .count() as i64
    };
    p.punched
        .iter()
        .map(|(size, n)| (size.clone(), i64::from(*n) - on_plate(size)))
        .collect()
}

/// The kind of a row of the entries parts list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Gland,
    LockNut,
    Plate,
    /// Blanking plug for a punched hole no entry uses.
    Plug,
    /// Screw, nut and washer that fix a gland plate.
    Fixing,
}

/// One row of the entries parts list.
#[derive(Debug, Clone, PartialEq)]
pub struct PartLine {
    pub kind: LineKind,
    /// Order number of a chosen part; `None` for a row from the size table.
    pub article: Option<String>,
    pub description: String,
    pub quantity: u32,
    /// The row is built from the typical size table, not a chosen part.
    pub typical: bool,
    /// The entries and plates that use it, in name order.
    pub used_by: Vec<String>,
}

/// The parts the entries need: a gland and a lock nut per entry with a gland size, a plain hole
/// none, and every gland plate. An entry with a `part` gives its gland by that order number
/// (typical only for the nut, which the gland's own part may include: the row says so). Equal
/// rows are one row with the quantity summed. Not built: blanking plugs for unused plate holes
/// (the holes of a plate are not modelled).
pub fn part_lines(entries: &[Entry], plates: &[EntryPlate]) -> Vec<PartLine> {
    let mut out: Vec<PartLine> = Vec::new();
    let mut add = |kind, article: Option<String>, description: String, typical, by: &str| match out
        .iter_mut()
        .find(|l| l.kind == kind && l.article == article && l.description == description)
    {
        Some(l) => {
            l.quantity += 1;
            l.used_by.push(by.to_owned());
        }
        None => out.push(PartLine {
            kind,
            article,
            description,
            quantity: 1,
            typical,
            used_by: vec![by.to_owned()],
        }),
    };
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by(|a, b| natural(&a.name, &b.name));
    for e in sorted {
        let Size::Gland(g) = e.size else { continue };
        let emc = if e.shield { " EMC" } else { "" };
        let thread =
            dims(g.name).map_or(String::new(), |d| format!(", pitch {} mm", mm(d.pitch_mm)));
        add(
            LineKind::Gland,
            e.part.clone(),
            format!(
                "Cable gland{emc} {}, clamps {} to {} mm{thread}",
                g.name,
                mm(g.min_od_mm),
                mm(g.max_od_mm)
            ),
            e.part.is_none(),
            &e.name,
        );
        let wrench = dims(g.name).map_or(String::new(), |d| {
            format!(", {} mm across flats", mm(d.wrench_mm))
        });
        add(
            LineKind::LockNut,
            None,
            format!("Lock nut {}{wrench}", g.name),
            true,
            &e.name,
        );
    }
    let mut sorted: Vec<&EntryPlate> = plates.iter().collect();
    sorted.sort_by(|a, b| natural(&a.name, &b.name));
    for p in sorted {
        add(
            LineKind::Plate,
            p.part.clone(),
            format!("Gland plate {} x {} mm", mm(p.w), mm(p.h)),
            p.part.is_none(),
            &p.name,
        );
        for (size, free) in unused_punched(p, entries) {
            for _ in 0..free.max(0) {
                add(
                    LineKind::Plug,
                    None,
                    format!("Blanking plug {size}"),
                    true,
                    &p.name,
                );
            }
        }
        for _ in p.fixing_holes() {
            add(
                LineKind::Fixing,
                None,
                format!(
                    "Screw, nut and washer for a {} mm hole",
                    mm(p.fix_dia_mm.unwrap_or(0.0))
                ),
                true,
                &p.name,
            );
        }
    }
    out
}

fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    novo_core::natural_cmp(a, b)
}

#[cfg(test)]
mod tests {
    use novo_core::{MountingPlate, Project, Structure, Value};

    use super::*;
    use crate::enclosure::Enclosure;
    use crate::model::{load, set_enclosure};

    /// A hole past one edge of its gland plate is off the plate, whatever the other figure says.
    #[test]
    fn a_hole_past_any_one_edge_of_its_gland_plate_has_no_place() {
        let mut project = Project::new("t");
        let cab = project
            .transact("cabinet", |tx| {
                let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
                tx.update::<Structure>(cab, |s| {
                    s.plate = Some(MountingPlate {
                        width: 900.0,
                        height: 1300.0,
                        margin: 0.0,
                    });
                })?;
                set_enclosure(
                    tx,
                    cab,
                    &Enclosure {
                        width: 1000.0,
                        height: 1400.0,
                        depth: 300.0,
                        plate_setback: 0.0,
                        door: None,
                        front_clearance: None,
                        hinge_side_clearance: None,
                    },
                )?;
                // Covers x 180..300 and y 770..830.
                tx.set_property(
                    cab,
                    "entryplate.gp",
                    Some(Value::Text("bottom 180 770 120 60".into())),
                )?;
                Ok(cab)
            })
            .unwrap()
            .0;
        let layout = load(&project, cab).unwrap();
        let place = |x: f64, y: f64| {
            let e = Entry::parse("e", &format!("bottom {x} {y} M20 plate gp")).unwrap();
            hole_place(&layout, &e)
        };
        for (x, y) in [(200.0, 780.0), (180.0, 770.0), (300.0, 830.0)] {
            assert!(place(x, y).is_ok(), "{x} {y}");
        }
        for (x, y) in [
            (170.0, 780.0),
            (310.0, 780.0),
            (200.0, 760.0),
            (200.0, 840.0),
        ] {
            assert_eq!(
                place(x, y),
                Err(NoPlace::OutsidePlate("gp".into())),
                "{x} {y}"
            );
        }
    }
}
