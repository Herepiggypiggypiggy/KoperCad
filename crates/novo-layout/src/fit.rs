//! Right-sizing a cabinet: pick the enclosure the devices need, place them, and report how well
//! the result fits.
//!
//! [`size_and_place`] is what an example (or a script) calls on a cabinet that has no rails yet;
//! [`report`] reads the same figures off any cabinet, so a test or a gate can hold a project to
//! them. Both are plain functions over the model, and the report is plain data.
//!
//! The reserve is a planning rule, not a standard: the smallest stock enclosure whose usable plate
//! holds the device footprints with their gaps, plus [`SizingRequest::duct_allowance`] for wiring
//! ducts and [`SizingRequest::free_space`] kept free for later additions (20 percent each by
//! default, the usual planning practice for a panel builder; IEC 61439 itself sets no figure).
//! The planner then has to place every device in that plate; if its rows do not fit, the next
//! larger stock size is tried.

use novo_core::{Document, MountingPlate, Project, Result, StructureId, Tx};

use crate::enclosure::Enclosure;
use crate::model::{apply_plan, load, set_enclosure, set_plate};
use crate::rules::RuleSet;
use crate::sizing::{EnclosureCatalog, EnclosureSize, SizingRequest, recommend, thermal};
use crate::sizing_model::sizing_devices;
use crate::state::CabinetLayout;
use crate::{Plate, duct_overlaps};

/// One rail: its length and what its devices use of it.
#[derive(Debug, Clone, PartialEq)]
pub struct RailFit {
    pub id: u64,
    pub length: f64,
    pub used: f64,
    /// From the left edge of the first device to the right edge of the last one (along the rail).
    pub span: f64,
    pub devices: usize,
}

/// How a cabinet's plate is used. Millimetres and mm2.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FitReport {
    /// The mounting plate inside its margin.
    pub usable_area: f64,
    /// The device footprints on the plate.
    pub device_area: f64,
    /// The wiring ducts.
    pub duct_area: f64,
    /// Devices over usable area, 0..1.
    pub device_fill: f64,
    /// Devices and ducts over usable area, 0..1. What is left of 1 is the spare room
    /// (rail and device gaps included).
    pub occupied: f64,
    pub devices: usize,
    pub rails: Vec<RailFit>,
    pub ducts: usize,
    /// Pairs of devices that overlap.
    pub collisions: usize,
    /// Devices outside the usable plate.
    pub outside: usize,
    /// Ducts lying over a duct, a rail or a device.
    pub duct_overlaps: usize,
    /// The busbars on the plate.
    pub busbars: usize,
    /// The busbars' area, mm2 (counted as occupied).
    pub busbar_area: f64,
    /// Devices over a busbar or inside its keep-out.
    pub busbar_hits: usize,
    /// Busbars not wholly inside the usable plate.
    pub busbars_outside: usize,
    /// Rails longer than their devices need by more than a rail end and a device gap.
    pub overlong_rails: usize,
    /// Devices that belong on the plate and have no place on it.
    pub unplaced: usize,
    /// The stock enclosure picked (only from [`size_and_place`]).
    pub enclosure: Option<String>,
    /// Whether that enclosure cools its devices naturally (only from [`size_and_place`]).
    pub cools_naturally: Option<bool>,
    /// Whether the caller's check accepted the box (only from [`size_and_place_where`]).
    pub accepted: Option<bool>,
}

impl FitReport {
    /// Problems that make a layout wrong rather than roomy: overlaps, devices off the plate,
    /// unplaced devices.
    pub fn defects(&self) -> usize {
        self.collisions
            + self.outside
            + self.duct_overlaps
            + self.busbar_hits
            + self.busbars_outside
            + self.unplaced
    }
}

/// The report of the cabinet `cab` as it is stored. `None` without a mounting plate.
pub fn report(project: &Project, cab: StructureId) -> Option<FitReport> {
    let layout = load(project, cab)?;
    let mut out = report_of(&layout);
    // Devices that belong on the plate and have no place on it.
    let off = crate::model::off_plate_devices(project, cab);
    out.unplaced = crate::model::belonging(project, cab)
        .into_iter()
        .filter(|d| !off.contains(&d.id.raw()))
        .filter(|d| !layout.placements.iter().any(|p| p.id == d.id.raw()))
        .count();
    Some(out)
}

fn span_of(r: &crate::Rail, placements: &[crate::Placement]) -> f64 {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for p in placements.iter().filter(|p| p.rail == Some(r.id)) {
        let f = p.footprint();
        let (a, b) = if r.vertical {
            (f.y, f.bottom())
        } else {
            (f.x, f.right())
        };
        lo = lo.min(a);
        hi = hi.max(b);
    }
    if hi > lo { hi - lo } else { 0.0 }
}

fn plan_in(
    project: &Project,
    cab: StructureId,
    plate: MountingPlate,
    inside: Enclosure,
    rules: &RuleSet,
) -> (crate::plan::Plan, crate::rules::Explanation) {
    let mut layout = CabinetLayout::new(Plate {
        width: plate.width,
        height: plate.height,
        margin: plate.margin,
    });
    layout.enclosure = Some(inside);
    layout.busbars = crate::model::busbars(project, cab);
    crate::autoplan::plan(project, cab, &layout, rules)
}

/// The report of a layout.
pub fn report_of(l: &CabinetLayout) -> FitReport {
    // Devices on the door or another surface are not on the plate: their coordinates belong to
    // that surface and must not collide with the plate's.
    let on_plate = l.on_plate();
    let usable = l.plate.usable().area();
    let device_area: f64 = on_plate.iter().map(|p| p.footprint().area()).sum();
    let duct_area: f64 = l.ducts.iter().map(|d| d.footprint().area()).sum();
    let busbar_area: f64 = l.busbars.iter().map(|b| b.footprint().area()).sum();
    let usable_rect = l.plate.usable();
    let rails: Vec<RailFit> = l
        .rails
        .iter()
        .map(|r| RailFit {
            id: r.id,
            length: r.length,
            used: crate::rail_used(r, &on_plate),
            span: span_of(r, &on_plate),
            devices: on_plate.iter().filter(|p| p.rail == Some(r.id)).count(),
        })
        .collect();
    let slack = 2.0 * crate::stock::RAIL_END_MM + 2.0 * crate::DEFAULT_CLEARANCE_MM;
    let ratio = |a: f64| if usable > 0.0 { a / usable } else { 0.0 };
    FitReport {
        usable_area: usable,
        device_area,
        duct_area,
        device_fill: ratio(device_area),
        occupied: ratio(device_area + duct_area + busbar_area),
        busbars: l.busbars.len(),
        busbar_area,
        busbar_hits: crate::busbar_hits(&l.busbars, &on_plate).len(),
        busbars_outside: l
            .busbars
            .iter()
            .filter(|b| !usable_rect.contains(&b.footprint()))
            .count(),
        devices: on_plate.len(),
        overlong_rails: rails
            .iter()
            .filter(|r| r.devices > 0 && r.length > r.span + slack + crate::stock::CUT_STEP_MM)
            .count(),
        ducts: l.ducts.len(),
        collisions: crate::collisions(&on_plate).len(),
        outside: crate::outside(&l.plate, &on_plate).len(),
        duct_overlaps: duct_overlaps(&l.ducts, &l.rails, &on_plate).len(),
        rails,
        ..FitReport::default()
    }
}

/// The plate and the inside of a stock enclosure, with the door and the front room of
/// `template`. The inside is the outside less the wall.
pub fn enclosure_of(size: &EnclosureSize, template: &Enclosure) -> (MountingPlate, Enclosure) {
    let wall = size.wall_or_default().0;
    (
        MountingPlate {
            width: size.plate_width,
            height: size.plate_height,
            margin: size.margin,
        },
        Enclosure {
            width: (size.width - 2.0 * wall).max(1.0),
            height: (size.height - 2.0 * wall).max(1.0),
            depth: (size.depth - 2.0 * wall).max(1.0),
            ..*template
        },
    )
}

/// A stock enclosure whose plate takes every device, with the plan that places them.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub size: EnclosureSize,
    pub plan: crate::plan::Plan,
    /// The plan has short rows sharing a rail band: this size holds the devices only more densely
    /// than the rules' usual layout. A caller may check that nothing gets worse before it takes it.
    pub shared_rows: bool,
}

/// The stock sizes, smallest first, that hold the reserve and in which `rules` place every
/// device of `cab`. Empty when none does (or the list is).
pub fn candidates(
    project: &Project,
    cab: StructureId,
    catalog: &EnclosureCatalog,
    req: &SizingRequest,
    rules: &RuleSet,
    template: &Enclosure,
) -> Vec<Candidate> {
    let devices = sizing_devices(project, cab);
    let rec = recommend(&devices, catalog, req);
    let mut sorted: Vec<&EnclosureSize> = catalog.items.iter().collect();
    sorted.sort_by(|a, b| {
        a.plate_area()
            .total_cmp(&b.plate_area())
            .then((a.width * a.height * a.depth).total_cmp(&(b.width * b.height * b.depth)))
    });
    // A busbar is a fixed piece of the plate: its area comes on top of what the devices need,
    // and a plate that does not hold it whole (keep-out included) is no candidate.
    let bars = crate::model::busbars(project, cab);
    let bar_area: f64 = bars.iter().map(|b| b.keep_out_rect().area()).sum();
    let holds_devices = |e: &EnclosureSize| {
        room_refusal(e, &devices, &bars, rec.required_plate_area + bar_area, req).is_none()
    };
    sorted
        .into_iter()
        .filter(|e| holds_devices(e))
        .filter_map(|e| {
            let (plate, inside) = enclosure_of(e, template);
            // The rules' usual layout first (one band per group, the separation relaxed as the
            // last resort); rows that share a band only where that does not place everything.
            let usual = RuleSet {
                share_rows: false,
                ..rules.clone()
            };
            let (plan, _) = plan_in(project, cab, plate, inside, &usual);
            if plan.unplaced.is_empty() {
                return Some(Candidate {
                    size: e.clone(),
                    plan,
                    shared_rows: false,
                });
            }
            if !rules.share_rows {
                return None;
            }
            let (plan, why) = plan_in(project, cab, plate, inside, rules);
            // Shared rows that fit only without the trunk duct have ducts that never meet: no wire
            // could leave its own row's duct, so such a size does not take the devices.
            (plan.unplaced.is_empty() && !why.trunk_dropped).then(|| Candidate {
                size: e.clone(),
                plan,
                shared_rows: why.shared_rows,
            })
        })
        .collect()
}

/// Why [`candidates`] does not list a stock size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Its plate is smaller than the devices with their gaps, the duct allowance and the spare
    /// room, or does not hold a busbar whole.
    Reserve,
    /// A device (its id) is wider or taller than the usable plate, turned either way.
    TooBig(u64),
    /// A device (its id) is too deep for the box.
    TooDeep(u64),
    /// The planner leaves this many devices without a place.
    Unplaced(usize),
}

/// The part of [`Refusal`] that needs no plan: room, size and depth.
fn room_refusal(
    e: &EnclosureSize,
    devices: &[crate::sizing::SizingDevice],
    bars: &[crate::Busbar],
    required_area: f64,
    req: &SizingRequest,
) -> Option<Refusal> {
    let (pw, ph) = e.plate_usable();
    let usable = crate::Rect {
        x: e.margin,
        y: e.margin,
        w: pw,
        h: ph,
    };
    let fits = |w: f64, h: f64| w <= pw && h <= ph;
    if let Some(i) = devices
        .iter()
        .position(|d| !fits(d.width, d.height) && !fits(d.height, d.width))
    {
        return Some(Refusal::TooBig(i as u64));
    }
    if let Some(i) = devices
        .iter()
        .position(|d| d.depth > 0.0 && d.depth + req.depth_reserve > e.depth)
    {
        return Some(Refusal::TooDeep(i as u64));
    }
    let bars_fit = bars.iter().all(|b| usable.contains(&b.footprint()));
    (e.plate_area() < required_area || !bars_fit).then_some(Refusal::Reserve)
}

/// Why `size` is not among the [`candidates`] of `cab`; `None` when it is.
pub fn refusal(
    project: &Project,
    cab: StructureId,
    size: &EnclosureSize,
    catalog: &EnclosureCatalog,
    req: &SizingRequest,
    rules: &RuleSet,
    template: &Enclosure,
) -> Option<Refusal> {
    let devices = sizing_devices(project, cab);
    let bars = crate::model::busbars(project, cab);
    let bar_area: f64 = bars.iter().map(|b| b.keep_out_rect().area()).sum();
    let required = recommend(&devices, catalog, req).required_plate_area + bar_area;
    if let Some(why) = room_refusal(size, &devices, &bars, required, req) {
        // The room check names a device by its place in the list; the caller gets its id.
        let off = crate::model::off_plate_devices(project, cab);
        let ids: Vec<u64> = crate::model::belonging(project, cab)
            .into_iter()
            .map(|d| d.id.raw())
            .filter(|id| !off.contains(id))
            .collect();
        let id = |i: u64| ids.get(i as usize).copied().unwrap_or_default();
        return Some(match why {
            Refusal::TooBig(i) => Refusal::TooBig(id(i)),
            Refusal::TooDeep(i) => Refusal::TooDeep(id(i)),
            other => other,
        });
    }
    let mut alone = EnclosureCatalog::new();
    alone.items = vec![size.clone()];
    if !candidates(project, cab, &alone, req, rules, template).is_empty() {
        return None;
    }
    let (plate, inside) = enclosure_of(size, template);
    let (plan, _) = plan_in(project, cab, plate, inside, rules);
    Some(Refusal::Unplaced(plan.unplaced.len()))
}

/// Sets the plate and inside of `candidate` and applies its plan.
pub fn apply(
    tx: &mut Tx<'_>,
    cab: StructureId,
    candidate: &Candidate,
    template: &Enclosure,
) -> Result<()> {
    let (plate, inside) = enclosure_of(&candidate.size, template);
    set_plate(tx, cab, plate)?;
    set_enclosure(tx, cab, &inside)?;
    apply_plan(tx, cab, &candidate.plan)?;
    // Door parts (a catalogue lamp or button that says `door_cutout`) go on the door, as the
    // Cabinet's Accept does.
    crate::model::place_other_surfaces(tx, cab)
}

/// [`size_and_place_where`] with every candidate accepted: the smallest that places all.
pub fn size_and_place(
    tx: &mut Tx<'_>,
    cab: StructureId,
    catalog: &EnclosureCatalog,
    req: &SizingRequest,
    rules: &RuleSet,
    template: &Enclosure,
) -> Result<FitReport> {
    size_and_place_where(tx, cab, catalog, req, rules, template, &mut |_| true)
}

/// Picks the enclosure for the devices of `cab`, sets its plate and inside, and places the
/// devices by `rules` (rails and ducts sized to their rows). `template` gives the door and the
/// room in front. Returns what [`report`] says of the result, with the enclosure's name.
///
/// Candidates are [`candidates`], smallest first. Each is tried on a copy of the project and
/// handed to `accept` (the caller's own check, for example the heat result); the first accepted
/// one is applied. When none is accepted the smallest is applied and the report says
/// `accepted == Some(false)`. With no candidate that places every device, the largest stock
/// size is used and the report counts the unplaced. `cools_naturally` is the sizing helper's
/// simple heat balance for the chosen box.
pub fn size_and_place_where(
    tx: &mut Tx<'_>,
    cab: StructureId,
    catalog: &EnclosureCatalog,
    req: &SizingRequest,
    rules: &RuleSet,
    template: &Enclosure,
    accept: &mut dyn FnMut(&Project) -> bool,
) -> Result<FitReport> {
    size_and_place_judged(tx, cab, catalog, req, rules, template, &mut |p, _| {
        accept(p)
    })
}

/// [`size_and_place_where`] where `accept` also gets, for a size that holds the devices only with
/// shared rows ([`Candidate::shared_rows`]), the cabinet at the first larger size that needs no
/// sharing, to compare with: a denser plate is taken only where nothing gets worse.
pub fn size_and_place_judged(
    tx: &mut Tx<'_>,
    cab: StructureId,
    catalog: &EnclosureCatalog,
    req: &SizingRequest,
    rules: &RuleSet,
    template: &Enclosure,
    accept: &mut dyn FnMut(&Project, Option<&Project>) -> bool,
) -> Result<FitReport> {
    let loss = recommend(&sizing_devices(tx.project(), cab), catalog, req).loss;
    let list = candidates(tx.project(), cab, catalog, req, rules, template);
    let mut chosen = None;
    let mut baseline: Option<Document> = None;
    for c in &list {
        let mut trial = Document::new(tx.project().clone());
        trial.transact("Fit", |t| apply(t, cab, c, template))?;
        let against = if c.shared_rows {
            if baseline.is_none()
                && let Some(plain) = list.iter().find(|o| !o.shared_rows)
            {
                let mut doc = Document::new(tx.project().clone());
                doc.transact("Fit", |t| apply(t, cab, plain, template))?;
                baseline = Some(doc);
            }
            baseline.as_ref().map(|d| d.project())
        } else {
            None
        };
        if accept(trial.project(), against) {
            chosen = Some(c.clone());
            break;
        }
    }
    let accepted = chosen.is_some();
    let candidate = match chosen.or_else(|| list.first().cloned()) {
        Some(c) => c,
        None => {
            // Nothing places them all: take the largest and say what is left out.
            let mut sorted: Vec<&EnclosureSize> = catalog.items.iter().collect();
            sorted.sort_by(|a, b| a.plate_area().total_cmp(&b.plate_area()));
            let Some(e) = sorted.last().copied() else {
                return Ok(FitReport::default());
            };
            let (plate, inside) = enclosure_of(e, template);
            let (plan, _) = plan_in(tx.project(), cab, plate, inside, rules);
            Candidate {
                size: e.clone(),
                plan,
                shared_rows: false,
            }
        }
    };
    apply(tx, cab, &candidate, template)?;
    let mut out = report(tx.project(), cab).unwrap_or_default();
    out.enclosure = Some(candidate.size.name.clone());
    out.cools_naturally = Some(thermal(&candidate.size, loss, req).natural_ok);
    out.accepted = Some(accepted);
    Ok(out)
}

/// Whether each device of the cabinet, taken off the plate alone, goes back by Place all on the
/// plate as it is (the person drags a device off and presses Place all again).
pub fn every_device_goes_back(project: &Project, cab: StructureId, rules: &RuleSet) -> bool {
    let Some(layout) = crate::model::load(project, cab) else {
        return true;
    };
    // Only the devices on the plate: the coordinates of a device on the door or another surface
    // belong to that surface, and Place all of the plate does not plan it.
    layout.on_plate().iter().all(|p| {
        let mut without = layout.clone();
        without.placements.retain(|q| q.id != p.id);
        let (plan, _) = crate::autoplan::plan(project, cab, &without, rules);
        plan.unplaced.is_empty()
    })
}
