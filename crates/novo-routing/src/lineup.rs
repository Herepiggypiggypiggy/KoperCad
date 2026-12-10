//! Cabinet line-ups: the sections (`+CAB1..N`, each its own enclosure and plate) of one switchgear
//! row, and the wires that run from one section to another through the side walls.
//!
//! A section says which line-up it is in and where in the row it stands with two structure
//! properties, so the model does not change and undo works as for any edit:
//!
//! - `lineup.name`: the row (sections with the same name are neighbours in order),
//! - `lineup.order`: place in the row, left to right,
//! - `lineup.link_y_mm` (optional): the plate height at which wires pass through the side wall; not
//!   stated, the centre line of the first horizontal duct, else the middle of the plate.
//!
//! A wire between two sections leaves its first plate at the side-wall passage facing the other
//! section, crosses the sections between (their full width, in their cross-section ducts), and
//! enters the last one at its own passage. The two plate legs are routed through each section's
//! ducts; the transit is the distance from plate edge to plate edge. See `docs/design/section-wiring.md`.

use novo_core::{ModelError, Project, Result, StructureId, Tx, Value};

use crate::Point;

/// Structure property: the name of the row.
pub const NAME: &str = "lineup.name";
/// Structure property: the section's place in the row (left to right).
pub const ORDER: &str = "lineup.order";
/// Structure property: plate height of the side-wall passage, mm.
pub const LINK_Y: &str = "lineup.link_y_mm";

/// Wire length added for each wall crossed (wall thickness, grommet, the bend into it), mm.
pub const PASSAGE_MM: f64 = 30.0;
/// Width assumed for a section whose enclosure is not known: its plate plus this on both sides, mm.
const UNKNOWN_SIDE_MM: f64 = 50.0;

/// Where a section stands in its row.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub order: i64,
}

/// The row and place of a section, if it has both properties.
pub fn place_of(project: &Project, structure: StructureId) -> Option<Place> {
    let s = project.get::<novo_core::Structure>(structure)?;
    let name = match s.properties.get(NAME)? {
        Value::Text(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ => return None,
    };
    let order = match s.properties.get(ORDER)? {
        Value::Int(i) => *i,
        Value::Float(f) if f.is_finite() => *f as i64,
        _ => return None,
    };
    Some(Place { name, order })
}

/// Puts a section in a row, or takes it out with `place = None`. A stated link height must be a
/// number on the plate.
pub fn set_place(
    tx: &mut Tx<'_>,
    structure: StructureId,
    place: Option<(&str, i64)>,
    link_y: Option<f64>,
) -> Result<()> {
    let refuse = |reason: &str| ModelError::Refused {
        what: "Line-up".into(),
        reason: reason.into(),
    };
    let Some((name, order)) = place else {
        tx.set_property(structure, NAME, None)?;
        tx.set_property(structure, ORDER, None)?;
        return tx.set_property(structure, LINK_Y, None);
    };
    if name.trim().is_empty() {
        return Err(refuse("the row needs a name"));
    }
    if let Some(y) = link_y {
        let plate = tx
            .project()
            .get::<novo_core::Structure>(structure)
            .ok_or(ModelError::NotFound(structure.into()))?
            .plate
            .ok_or_else(|| refuse("the section has no mounting plate yet"))?;
        if !y.is_finite() || !(0.0..=plate.height).contains(&y) {
            return Err(refuse("the passage height must lie on the mounting plate"));
        }
    }
    tx.set_property(structure, NAME, Some(Value::Text(name.trim().to_string())))?;
    tx.set_property(structure, ORDER, Some(Value::Int(order)))?;
    tx.set_property(structure, LINK_Y, link_y.map(Value::Float))
}

/// The sections of a row in order, left to right.
pub fn row(project: &Project, name: &str) -> Vec<(i64, StructureId)> {
    let mut v: Vec<(i64, StructureId)> = project
        .structures()
        .filter_map(|s| {
            place_of(project, s.id)
                .filter(|p| p.name == name)
                .map(|p| (p.order, s.id))
        })
        .collect();
    v.sort();
    v
}

/// Every row with its sections in order, by row name.
pub fn rows(project: &Project) -> Vec<(String, Vec<(i64, StructureId)>)> {
    let mut names: Vec<String> = project
        .structures()
        .filter_map(|s| place_of(project, s.id).map(|p| p.name))
        .collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .map(|n| {
            let r = row(project, &n);
            (n, r)
        })
        .collect()
}

/// The plate height at which wires pass the side wall of a section, mm.
pub fn link_y(project: &Project, structure: StructureId) -> Option<f64> {
    let s = project.get::<novo_core::Structure>(structure)?;
    let plate = s.plate?;
    if let Some(Value::Float(y)) = s.properties.get(LINK_Y)
        && y.is_finite()
        && (0.0..=plate.height).contains(y)
    {
        return Some(*y);
    }
    let duct = crate::model::ducts(project, structure)
        .into_iter()
        .find(|d| (d.a.y - d.b.y).abs() < 1e-6 && (0.0..=plate.height).contains(&d.a.y));
    Some(duct.map_or(plate.height / 2.0, |d| d.a.y))
}

/// The side-wall passage of a section on the plate: its edge on the side facing higher order
/// (`toward_higher`) or lower order.
pub fn link_point(project: &Project, structure: StructureId, toward_higher: bool) -> Option<Point> {
    let plate = project.get::<novo_core::Structure>(structure)?.plate?;
    let y = link_y(project, structure)?;
    Some(Point::new(if toward_higher { plate.width } else { 0.0 }, y))
}

/// A wire's way between two sections of one row.
#[derive(Debug, Clone, PartialEq)]
pub struct Transit {
    /// The row.
    pub row: String,
    /// The section of the wire's `from` end and that of its `to` end.
    pub ends: [StructureId; 2],
    /// The sections the wire crosses without ending in them, in order from the `from` end.
    pub between: Vec<StructureId>,
    /// Walls the wire passes through.
    pub walls: usize,
    /// Wire length between the two plate edges, mm: both side gaps, the full width of every
    /// section between, and the allowance for each wall.
    pub length_mm: f64,
    /// A width in the sum is assumed (an enclosure is not known): the length is an estimate.
    pub estimate: bool,
}

/// Distance from the plate edge to the side wall, mm, and whether it is assumed.
fn side_gap(project: &Project, structure: StructureId) -> (f64, bool) {
    let plate = project
        .get::<novo_core::Structure>(structure)
        .and_then(|s| s.plate);
    match (
        plate,
        novo_layout::model::load(project, structure).and_then(|l| l.enclosure),
    ) {
        (Some(p), Some(e)) => (((e.width - p.width) / 2.0).max(0.0), false),
        _ => (UNKNOWN_SIDE_MM, true),
    }
}

/// Outer width of a section, mm, and whether it is assumed.
fn width(project: &Project, structure: StructureId) -> (f64, bool) {
    let plate = project
        .get::<novo_core::Structure>(structure)
        .and_then(|s| s.plate);
    match novo_layout::model::load(project, structure).and_then(|l| l.enclosure) {
        Some(e) => (e.width, false),
        None => (plate.map_or(0.0, |p| p.width) + 2.0 * UNKNOWN_SIDE_MM, true),
    }
}

/// The way between two different sections of one row; `None` when they are not in the same row or
/// either has no plate.
pub fn transit(project: &Project, from: StructureId, to: StructureId) -> Option<Transit> {
    if from == to {
        return None;
    }
    let (pa, pb) = (place_of(project, from)?, place_of(project, to)?);
    if pa.name != pb.name {
        return None;
    }
    project.get::<novo_core::Structure>(from)?.plate?;
    project.get::<novo_core::Structure>(to)?.plate?;
    let (lo, hi) = (pa.order.min(pb.order), pa.order.max(pb.order));
    let mut between: Vec<StructureId> = row(project, &pa.name)
        .into_iter()
        .filter(|(o, _)| *o > lo && *o < hi)
        .map(|(_, s)| s)
        .collect();
    if pa.order > pb.order {
        between.reverse();
    }
    let ((ga, ea), (gb, eb)) = (side_gap(project, from), side_gap(project, to));
    let mut length = ga + gb;
    let mut estimate = ea || eb;
    for s in &between {
        let (w, e) = width(project, *s);
        length += w;
        estimate |= e;
    }
    let walls = between.len() + 1;
    length += PASSAGE_MM * walls as f64;
    Some(Transit {
        row: pa.name,
        ends: [from, to],
        between,
        walls,
        length_mm: length,
        estimate,
    })
}

/// Which side of the plate of `from` the wire to `to` leaves by: toward higher order or lower.
pub fn leaves_toward_higher(project: &Project, from: StructureId, to: StructureId) -> Option<bool> {
    Some(place_of(project, to)?.order > place_of(project, from)?.order)
}

/// Cross-section of the opening between two neighbouring sections, mm2, when none is stated: a
/// slot of 120 x 50 mm. A stated `lineup.passage_mm2` on either section of the pair wins.
pub const DEFAULT_PASSAGE_MM2: f64 = 6_000.0;
/// Structure property: opening between this section and the next one, mm2.
pub const PASSAGE_AREA: &str = "lineup.passage_mm2";

/// The wires through one wall between two neighbouring sections.
#[derive(Debug, Clone, PartialEq)]
pub struct PassageFill {
    pub row: String,
    /// The sections left and right of the wall.
    pub sections: [StructureId; 2],
    /// Connection ids that pass it.
    pub wires: Vec<u64>,
    /// Wire cross-section area summed, mm2 (insulated outer diameter).
    pub used_mm2: f64,
    /// Opening area, mm2, and whether it is the default.
    pub area_mm2: f64,
    pub default_area: bool,
    /// Used over the allowed part of the area (`fill_limit`, 1.0 = at the limit).
    pub ratio: f64,
}

/// Fill of every wall that routed wires between sections pass: `diameter_of(id)` is a wire's
/// insulated outer diameter, mm (`None` reads as 3 mm).
pub fn passage_fills(
    project: &Project,
    transits: &std::collections::BTreeMap<u64, Transit>,
    diameter_of: &dyn Fn(u64) -> Option<f64>,
    fill_limit: f64,
) -> Vec<PassageFill> {
    let mut walls: std::collections::BTreeMap<(String, i64), Vec<u64>> = Default::default();
    for (id, t) in transits {
        let (Some(a), Some(b)) = (place_of(project, t.ends[0]), place_of(project, t.ends[1]))
        else {
            continue;
        };
        let (lo, hi) = (a.order.min(b.order), a.order.max(b.order));
        for k in lo..hi {
            walls.entry((t.row.clone(), k)).or_default().push(*id);
        }
    }
    let mut out = Vec::new();
    for ((name, k), wires) in walls {
        let sections = row(project, &name);
        let left = sections.iter().rfind(|(o, _)| *o <= k);
        let right = sections.iter().find(|(o, _)| *o > k);
        let (Some(l), Some(r)) = (left, right) else {
            continue;
        };
        let stated = [l.1, r.1].into_iter().find_map(|s| {
            match project
                .get::<novo_core::Structure>(s)?
                .properties
                .get(PASSAGE_AREA)?
            {
                Value::Float(a) if a.is_finite() && *a > 0.0 => Some(*a),
                Value::Int(a) if *a > 0 => Some(*a as f64),
                _ => None,
            }
        });
        let area = stated.unwrap_or(DEFAULT_PASSAGE_MM2);
        let used: f64 = wires
            .iter()
            .map(|w| {
                let d = diameter_of(*w).unwrap_or(3.0);
                std::f64::consts::PI * d * d / 4.0
            })
            .sum();
        out.push(PassageFill {
            row: name,
            sections: [l.1, r.1],
            wires,
            used_mm2: used,
            area_mm2: area,
            default_area: stated.is_none(),
            ratio: used / (area * fill_limit.max(0.01)),
        });
    }
    out
}

/// Structure rail property: the stated current of a busbar, A (`busbar.current_a`).
const BUSBAR_CURRENT: &str = "busbar.current_a";

/// The busbar of a section: its stated current in A (`None`: a bar with no stated current).
/// `None` for the outer option when the section has no busbar. With several bars the largest.
pub fn busbar_of(project: &Project, structure: StructureId) -> Option<Option<f64>> {
    let mut found: Option<Option<f64>> = None;
    for r in project
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == structure && r.kind == novo_core::RailKind::Busbar)
    {
        let a = match r.properties.get(BUSBAR_CURRENT) {
            Some(Value::Float(a)) if a.is_finite() && *a > 0.0 => Some(*a),
            Some(Value::Int(a)) if *a > 0 => Some(*a as f64),
            _ => None,
        };
        found = Some(match (found.flatten(), a) {
            (Some(x), Some(y)) => Some(x.max(y)),
            (x, y) => x.or(y),
        });
    }
    found
}

/// What is wrong with the busbar that runs through a row.
#[derive(Debug, Clone, PartialEq)]
pub enum BusbarFinding {
    /// A section between two sections that carry the bar has none: the bar is not continuous.
    Gap { row: String, section: StructureId },
    /// Two neighbouring sections carry bars of different stated currents: the run is limited to
    /// the lower one.
    Mismatch {
        row: String,
        sections: [StructureId; 2],
        amps: [f64; 2],
    },
}

/// The busbar findings of every row: a gap where the bar stops and starts again, and neighbours
/// whose stated currents differ. A row without a bar, or with the bar in one section, has none.
pub fn busbar_findings(project: &Project) -> Vec<BusbarFinding> {
    let mut out = Vec::new();
    for (name, sections) in rows(project) {
        let bars: Vec<Option<Option<f64>>> = sections
            .iter()
            .map(|(_, s)| busbar_of(project, *s))
            .collect();
        let first = bars.iter().position(Option::is_some);
        let last = bars.iter().rposition(Option::is_some);
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };
        for i in first..=last {
            if bars[i].is_none() {
                out.push(BusbarFinding::Gap {
                    row: name.clone(),
                    section: sections[i].1,
                });
            }
        }
        for i in first..last {
            if let (Some(Some(a)), Some(Some(b))) = (bars[i], bars[i + 1])
                && (a - b).abs() > 1e-6
            {
                out.push(BusbarFinding::Mismatch {
                    row: name.clone(),
                    sections: [sections[i].1, sections[i + 1].1],
                    amps: [a, b],
                });
            }
        }
    }
    out
}

/// One section's part of a busbar run.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSection {
    pub structure: StructureId,
    /// Longest bar of the section, mm (0 while the bar has no length).
    pub length_mm: f64,
    /// Stated current of the section's bar, A.
    pub amps: Option<f64>,
}

/// The busbar of a row seen as one connection: the bars of the sections from the first to the
/// last that carry one, joined through the side walls.
#[derive(Debug, Clone, PartialEq)]
pub struct BarRun {
    pub row: String,
    pub sections: Vec<BarSection>,
    /// The way between each two neighbouring bar sections (one fewer than the sections).
    pub links: Vec<Transit>,
    /// Bar metal plus the links, mm.
    pub length_mm: f64,
    /// The lowest stated current of the run, A: what the whole run can carry.
    pub limit_a: Option<f64>,
    /// A width is assumed or a section states no current: the run's figures are estimates.
    pub estimate: bool,
}

fn bar_length(project: &Project, structure: StructureId) -> f64 {
    project
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == structure && r.kind == novo_core::RailKind::Busbar)
        .map(|r| r.length)
        .fold(0.0, f64::max)
}

/// The busbar run of every row that has bars in two or more sections.
pub fn bar_runs(project: &Project) -> Vec<BarRun> {
    let mut out = Vec::new();
    for (name, sections) in rows(project) {
        let bars: Vec<(StructureId, Option<f64>)> = sections
            .iter()
            .filter_map(|(_, s)| busbar_of(project, *s).map(|a| (*s, a)))
            .collect();
        if bars.len() < 2 {
            continue;
        }
        let links: Vec<Transit> = bars
            .windows(2)
            .filter_map(|w| transit(project, w[0].0, w[1].0))
            .collect();
        let secs: Vec<BarSection> = bars
            .iter()
            .map(|(s, a)| BarSection {
                structure: *s,
                length_mm: bar_length(project, *s),
                amps: *a,
            })
            .collect();
        let limit_a = secs.iter().filter_map(|s| s.amps).reduce(f64::min);
        let estimate = links.iter().any(|t| t.estimate)
            || links.len() + 1 != secs.len()
            || secs.iter().any(|s| s.amps.is_none());
        out.push(BarRun {
            row: name,
            length_mm: secs.iter().map(|s| s.length_mm).sum::<f64>()
                + links.iter().map(|t| t.length_mm).sum::<f64>(),
            sections: secs,
            links,
            limit_a,
            estimate,
        });
    }
    out
}

/// The run that passes through a section, if any.
pub fn bar_run_of(project: &Project, structure: StructureId) -> Option<BarRun> {
    bar_runs(project)
        .into_iter()
        .find(|r| r.sections.iter().any(|s| s.structure == structure))
}
