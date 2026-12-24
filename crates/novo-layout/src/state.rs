//! In-memory layout of one panel: what the Cabinet view edits until the
//! model stores placements. Every edit returns nothing and never fails
//! silently: problems are reported by [`CabinetLayout::report`].

use std::collections::BTreeMap;

use crate::enclosure::{DoorReport, Enclosure, check};
use crate::openings::{Opening, OpeningConflict, conflicts};
use crate::plan::{Candidate, Plan, ROW_GAP_MM, place_all_below};
use crate::surfaces::MAIN_PLATE;
use crate::surfaces::Surfaces;
use crate::swing::{DoorDevice, PlateDevice, SweepSettings, SwingReport, sweep};
use crate::{
    Busbar, Duct, DuctOverlap, Margins, Placement, Plate, Rail, Size, busbar_hits,
    clearance_violations, collisions, duct_overlaps, off_centre, outside, rail_overflows,
};

/// Default snap grid for free placement (the Cabinet canvas grid).
pub const DEFAULT_GRID_MM: f64 = 5.0;

/// Why a device may not be put at a spot ([`CabinetLayout::drop_refusal`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropRefusal {
    /// It would lie on this device.
    OnDevice(u64),
    /// It would lie on this duct.
    OnDuct(u64),
    /// Part of it would be off the usable plate.
    OffPlate,
}

/// Everything wrong with a layout, for the warnings strip and Issues.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    pub collisions: Vec<(u64, u64)>,
    pub outside: Vec<u64>,
    pub too_close: Vec<(u64, u64, f64)>,
    pub rail_overflows: Vec<(u64, f64)>,
    /// Devices that cover a wiring opening of the plate.
    pub opening_conflicts: Vec<OpeningConflict>,
    /// Ducts lying over a rail or a device.
    pub duct_overlaps: Vec<DuctOverlap>,
    /// Placed devices whose size is the default guess.
    pub guessed: Vec<u64>,
    /// Devices on a rail but not centred on it: `(device, rail, offset)`.
    pub off_centre: Vec<(u64, u64, f64)>,
    /// Devices that lie over a busbar or inside its keep-out: `(busbar, device)`.
    pub busbar_hits: Vec<(u64, u64)>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.collisions.is_empty()
            && self.outside.is_empty()
            && self.too_close.is_empty()
            && self.rail_overflows.is_empty()
            && self.opening_conflicts.is_empty()
            && self.duct_overlaps.is_empty()
            && self.off_centre.is_empty()
            && self.busbar_hits.is_empty()
    }
}

/// A panel's plate, rails and placements.
#[derive(Debug, Clone, PartialEq)]
pub struct CabinetLayout {
    pub plate: Plate,
    pub rails: Vec<Rail>,
    pub ducts: Vec<Duct>,
    /// Busbars on the plate (solid bars; `keep_out` mm around each stays free of devices).
    pub busbars: Vec<Busbar>,
    pub placements: Vec<Placement>,
    pub grid: f64,
    /// Interior and door of the enclosure, once set.
    pub enclosure: Option<Enclosure>,
    /// Depth of the parts of placed devices, by device id, where known.
    pub depths: BTreeMap<u64, f64>,
    /// Wiring openings (`opening.<name>` structure properties).
    pub openings: Vec<Opening>,
    /// Opening properties that could not be read.
    pub opening_problems: Vec<String>,
    /// Cable entries (`entry.<name>` structure properties).
    pub entries: Vec<crate::entries::Entry>,
    /// Gland plates (`entryplate.<name>` structure properties).
    pub entry_plates: Vec<crate::entry_work::EntryPlate>,
    /// Entry and gland plate properties that could not be read.
    pub entry_problems: Vec<String>,
    /// Devices on the inside of the door (door coordinates), swept when the
    /// door opens.
    pub door_devices: Vec<DoorDevice>,
    /// Placed devices that sit on a surface other than the mounting plate
    /// (door, walls, extra plates), by device id with the surface name. Their
    /// positions are in that surface's millimetres, so the plate checks and
    /// the swing obstacles leave them out.
    pub off_plate: BTreeMap<u64, String>,
    /// Width and height of every surface of the enclosure by name (the
    /// plate, door, walls, roof, floor and extra plates), for the drill
    /// sheets. Empty without an enclosure.
    pub surface_sizes: BTreeMap<String, (f64, f64)>,
    /// Round holes the mounting plate is delivered with (x, y, diameter in
    /// plate mm), from the plate part's maker model. Empty when unknown.
    pub factory_holes: Vec<(f64, f64, f64)>,
}

impl CabinetLayout {
    pub fn new(plate: Plate) -> Self {
        CabinetLayout {
            plate,
            rails: Vec::new(),
            ducts: Vec::new(),
            busbars: Vec::new(),
            placements: Vec::new(),
            grid: DEFAULT_GRID_MM,
            enclosure: None,
            depths: BTreeMap::new(),
            openings: Vec::new(),
            opening_problems: Vec::new(),
            entries: Vec::new(),
            entry_plates: Vec::new(),
            entry_problems: Vec::new(),
            door_devices: Vec::new(),
            off_plate: BTreeMap::new(),
            surface_sizes: BTreeMap::new(),
            factory_holes: Vec::new(),
        }
    }

    /// The placements on the mounting plate itself: all of them except those
    /// listed in [`CabinetLayout::off_plate`].
    pub fn on_plate(&self) -> Vec<Placement> {
        self.placements
            .iter()
            .filter(|p| !self.off_plate.contains_key(&p.id))
            .cloned()
            .collect()
    }

    /// The depth and door checks; `None` until the enclosure has an interior.
    pub fn door_report(&self) -> Option<DoorReport> {
        let enclosure = self.enclosure.as_ref()?;
        let depths: Vec<(u64, Option<f64>)> = self
            .placements
            .iter()
            .map(|p| (p.id, self.depths.get(&p.id).copied()))
            .collect();
        Some(check(enclosure, &self.plate, &depths))
    }

    /// Door devices swept against the plate devices and the walls; `None`
    /// until the enclosure has an interior.
    pub fn swing_report(&self) -> Option<SwingReport> {
        let enclosure = self.enclosure.as_ref()?;
        let (surfaces, _) = Surfaces::from_enclosure(enclosure, &self.plate, &[]);
        let plate_devices: Vec<PlateDevice> = self
            .on_plate()
            .iter()
            .filter_map(|p| {
                Some(PlateDevice {
                    id: p.id,
                    surface: crate::surfaces::MAIN_PLATE.into(),
                    rect: p.footprint(),
                    depth: *self.depths.get(&p.id)?,
                    mesh: None,
                })
            })
            .collect();
        let mut report = sweep(
            enclosure,
            &surfaces,
            &self.door_devices,
            &plate_devices,
            &SweepSettings::default(),
        );
        report.unchecked_plate = self
            .on_plate()
            .iter()
            .filter(|p| !self.depths.contains_key(&p.id))
            .map(|p| p.id)
            .collect();
        Some(report)
    }

    /// A position snapped to the grid, for dropping and dragging.
    pub fn snapped(&self, x: f64, y: f64) -> (f64, f64) {
        (self.snap(x), self.snap(y))
    }

    /// Like [`Self::snapped`], but a grid step that would put device `id`
    /// (of `size` when it is not placed yet) on a neighbour, or closer to one
    /// than their clearances allow, is not taken when a grid point less than
    /// one step from the raw point keeps clear (else the raw point, if that does), so
    /// the snap never makes a warning or a refusal of its own. A raw point
    /// further inside a clearance than that was meant: the device stays there
    /// and the too-close warning says so.
    pub fn snapped_clear(&self, id: u64, size: Size, x: f64, y: f64) -> (f64, f64) {
        let grid_point = self.snapped(x, y);
        if self.grid <= 0.0 {
            return grid_point;
        }
        let base = self
            .placements
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .unwrap_or(Placement {
                id,
                x,
                y,
                rotated: false,
                size,
                clearance: None,
                margins: Margins::default(),
                rail: None,
            });
        let others: Vec<Placement> = self
            .placements
            .iter()
            .filter(|p| p.id != id)
            .cloned()
            .collect();
        let spot = |at: (f64, f64)| Placement {
            x: at.0,
            y: at.1,
            ..base.clone()
        };
        let overlaps = |at: (f64, f64)| -> bool {
            let f = spot(at).footprint();
            others.iter().any(|o| o.footprint().overlaps(&f))
        };
        let close = |at: (f64, f64)| -> bool {
            let mut all = others.clone();
            all.push(spot(at));
            crate::clearance_violations(&all)
                .iter()
                .any(|v| v.0 == id || v.1 == id)
        };
        let clear = |at: (f64, f64)| !overlaps(at) && !close(at);
        if clear(grid_point) {
            return grid_point;
        }
        let g = self.grid;
        let mut tries: Vec<(f64, f64)> = Vec::new();
        for ix in -1..=2 {
            for iy in -1..=2 {
                tries.push((
                    ((x / g).floor() + f64::from(ix)) * g,
                    ((y / g).floor() + f64::from(iy)) * g,
                ));
            }
        }
        // Less than a step: a device dragged one full step closer stays there.
        tries.retain(|t| (t.0 - x).abs() < g && (t.1 - y).abs() < g);
        tries.sort_by(|a, b| {
            (a.0 - x)
                .hypot(a.1 - y)
                .total_cmp(&(b.0 - x).hypot(b.1 - y))
        });
        if let Some(&at) = tries.iter().find(|&&t| clear(t)) {
            return at;
        }
        if clear((x, y)) {
            return (x, y);
        }
        if !overlaps(grid_point) || overlaps((x, y)) {
            return grid_point;
        }
        tries.into_iter().find(|&t| !overlaps(t)).unwrap_or((x, y))
    }

    fn snap(&self, v: f64) -> f64 {
        if self.grid > 0.0 {
            (v / self.grid).round() * self.grid
        } else {
            v
        }
    }

    /// Places a device from the drawer at `(x, y)`, snapped to the grid.
    /// A device already placed is moved instead.
    pub fn drop_device(&mut self, id: u64, size: Size, x: f64, y: f64) {
        let (x, y) = (self.snap(x), self.snap(y));
        if let Some(p) = self.placements.iter_mut().find(|p| p.id == id) {
            p.x = x;
            p.y = y;
            p.rail = None;
        } else {
            self.placements.push(Placement {
                id,
                x,
                y,
                rotated: false,
                size,
                clearance: None,
                margins: Margins::default(),
                rail: None,
            });
        }
    }

    /// Moves a placed device (drag), snapped; dragging takes it off its rail.
    pub fn move_to(&mut self, id: u64, x: f64, y: f64) {
        let (x, y) = (self.snap(x), self.snap(y));
        if let Some(p) = self.placements.iter_mut().find(|p| p.id == id) {
            p.x = x;
            p.y = y;
            p.rail = None;
        }
    }

    pub fn rotate(&mut self, id: u64) {
        if let Some(p) = self.placements.iter_mut().find(|p| p.id == id) {
            p.rotated = !p.rotated;
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.placements.retain(|p| p.id != id);
    }

    /// Devices from `all` that are not placed yet, in the given order: the
    /// drawer's unplaced list.
    pub fn unplaced<'a>(&self, all: &'a [Candidate]) -> Vec<&'a Candidate> {
        all.iter()
            .filter(|c| !self.placements.iter().any(|p| p.id == c.id))
            .collect()
    }

    /// Proposes a layout for the unplaced devices on the empty plate. The
    /// plan sits below everything already placed and is only a proposal;
    /// [`Self::accept`] applies it.
    pub fn preview(&self, all: &[Candidate]) -> Plan {
        let unplaced: Vec<Candidate> = self.unplaced(all).into_iter().cloned().collect();
        let top = self
            .on_plate()
            .iter()
            .map(|p| p.footprint().bottom() + ROW_GAP_MM)
            .fold(0.0, f64::max);
        place_all_below(
            &self.plate,
            &unplaced,
            self.rails.iter().map(|r| r.id + 1).max().unwrap_or(1),
            top,
        )
    }

    /// Applies a plan. Because it is one call, it is one undo step in the UI.
    pub fn accept(&mut self, plan: &Plan, all: &[Candidate]) {
        self.rails.extend(plan.rails.iter().cloned());
        // Arrange tools: devices that move, and ducts that are added.
        let mut next = self
            .rails
            .iter()
            .map(|r| r.id)
            .chain(self.ducts.iter().map(|d| d.id))
            .max()
            .unwrap_or(0)
            + 1;
        if plan.title.is_some() {
            for d in &plan.ducts {
                self.ducts.push(Duct {
                    id: next,
                    x: d.x,
                    y: d.y,
                    length: d.length,
                    width: d.width,
                    vertical: d.vertical,
                });
                next += 1;
            }
        }
        for m in &plan.moves {
            if let Some(p) = self.placements.iter_mut().find(|p| p.id == m.id) {
                p.x = m.x;
                p.y = m.y;
                p.rail = Some(m.rail);
            } else if let Some(c) = all.iter().find(|c| c.id == m.id) {
                self.placements.push(Placement {
                    id: m.id,
                    x: m.x,
                    y: m.y,
                    rotated: m.rotated,
                    size: c.size,
                    clearance: None,
                    margins: Margins::default(),
                    rail: Some(m.rail),
                });
            }
        }
        for p in &plan.placements {
            if self.placements.iter().any(|q| q.id == p.id) {
                continue;
            }
            if let Some(c) = all.iter().find(|c| c.id == p.id) {
                self.placements.push(Placement {
                    id: p.id,
                    x: p.x,
                    y: p.y,
                    rotated: false,
                    size: c.size,
                    clearance: None,
                    margins: Margins::default(),
                    rail: Some(p.rail),
                });
            }
        }
    }

    /// Why a device may not stand with its top left at `(x, y)` (`rotated` as
    /// asked): another device is there, a duct is, or part of it would be off
    /// the plate. `None` when the spot is free; being close to a neighbour is a
    /// problem the checks name, not a reason to refuse. `size` is its own
    /// (unrotated) size, used when the device is not on the plate yet.
    pub fn drop_refusal(
        &self,
        id: u64,
        size: Size,
        x: f64,
        y: f64,
        rotated: bool,
    ) -> Option<DropRefusal> {
        let mut trial = self.clone();
        trial.placements.retain(|p| p.id != id);
        trial.off_plate.remove(&id);
        trial.placements.push(Placement {
            id,
            x,
            y,
            rotated,
            size,
            clearance: None,
            margins: Margins::default(),
            rail: None,
        });
        let me = trial.placements.last()?.footprint();
        let on_plate = trial.on_plate();
        if let Some(other) = on_plate
            .iter()
            .find(|p| p.id != id && p.footprint().overlaps(&me))
        {
            return Some(DropRefusal::OnDevice(other.id));
        }
        if let Some(duct) = trial.ducts.iter().find(|d| d.footprint().overlaps(&me)) {
            return Some(DropRefusal::OnDuct(duct.id));
        }
        if outside(&trial.plate, &on_plate).contains(&id) {
            return Some(DropRefusal::OffPlate);
        }
        None
    }

    pub fn report(&self) -> Report {
        let on_plate = self.on_plate();
        Report {
            collisions: collisions(&on_plate),
            outside: outside(&self.plate, &on_plate),
            too_close: clearance_violations(&on_plate),
            rail_overflows: rail_overflows(&self.rails, &on_plate),
            opening_conflicts: conflicts(&self.openings, MAIN_PLATE, &on_plate),
            duct_overlaps: duct_overlaps(&self.ducts, &self.rails, &on_plate),
            busbar_hits: busbar_hits(&self.busbars, &on_plate),
            off_centre: off_centre(&self.rails, &on_plate),
            guessed: on_plate
                .iter()
                .filter(|p| p.size.guessed)
                .map(|p| p.id)
                .collect(),
        }
    }
}
