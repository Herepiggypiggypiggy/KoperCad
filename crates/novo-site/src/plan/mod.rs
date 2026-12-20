//! The site plan (lane S5): trays, trenches and pipe corridors drawn between machines, the
//! routing of site links through them, and the plan checks `SPLAN-xx`.
//!
//! Design: `docs/design/site-plan.md`. The geometry lives in its own block (`plan`) under the
//! add-on id `novo-site`, so S3's `Instance` and `Area` records stay as they are. Routes and
//! fills are derived from the geometry and the links and are never stored.
//!
//! **Planning aid.** Slack, aisle width and fill limit are labelled planning values the engineer
//! can change; a route follows the drawn trays, not a surveyed building.

pub mod checks;
pub mod route;
pub mod store;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::LinkKind;

/// Format number of the stored plan block.
pub const PLAN_FORMAT: u32 = 1;

/// Identifier of a tray, trench or pipe corridor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TrayId(pub u32);

impl fmt::Display for TrayId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "T{}", self.0)
    }
}

/// What a route is built as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayKind {
    /// A cable tray or ladder above the floor.
    Tray,
    /// A trench in the floor.
    Trench,
    /// A pipe corridor (carries process links only).
    PipeCorridor,
}

/// A polyline route for links.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tray {
    pub id: TrayId,
    pub name: String,
    pub kind: TrayKind,
    /// Vertices in millimetres, at least two.
    pub points: Vec<(f64, f64)>,
    /// Usable cross-section (mm2) the fill is measured against.
    pub section_mm2: f64,
    /// A divider keeps power and signal apart inside the tray.
    #[serde(default)]
    pub divider: bool,
}

impl Tray {
    /// Length of the polyline in millimetres.
    pub fn length_mm(&self) -> f64 {
        self.points.windows(2).map(|w| dist(w[0], w[1])).sum()
    }

    /// Whether this route may carry links of that kind.
    pub fn carries(&self, kind: LinkKind) -> bool {
        match self.kind {
            TrayKind::PipeCorridor => kind == LinkKind::Process,
            TrayKind::Tray | TrayKind::Trench => kind != LinkKind::Process,
        }
    }
}

/// Planning values, all changeable (project settings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanSettings {
    /// Highest fill of a tray (fraction of its section).
    pub fill_limit: f64,
    /// Spare cable at each end (m).
    pub slack_m: f64,
    /// Narrowest aisle between two machines (mm).
    pub min_aisle_mm: f64,
    /// Distance within which points count as the same node (mm).
    pub snap_mm: f64,
    /// Farthest a machine may be from the nearest tray before a link is called unrouted (mm).
    pub reach_mm: f64,
    /// Cross-section a link takes in a tray (mm2), per link kind.
    pub link_section_mm2: BTreeMap<LinkKind, f64>,
}

impl Default for PlanSettings {
    fn default() -> Self {
        let mut link_section_mm2 = BTreeMap::new();
        link_section_mm2.insert(LinkKind::Power, 1200.0);
        link_section_mm2.insert(LinkKind::Signal, 200.0);
        link_section_mm2.insert(LinkKind::Interlock, 100.0);
        link_section_mm2.insert(LinkKind::Safety, 150.0);
        link_section_mm2.insert(LinkKind::Bus, 100.0);
        // A DN100 pipe.
        link_section_mm2.insert(LinkKind::Process, 7854.0);
        Self {
            fill_limit: 0.40,
            slack_m: 1.5,
            min_aisle_mm: 800.0,
            snap_mm: 300.0,
            reach_mm: 20_000.0,
            link_section_mm2,
        }
    }
}

impl PlanSettings {
    /// Cross-section a link of this kind takes (mm2).
    pub fn section_of(&self, kind: LinkKind) -> f64 {
        self.link_section_mm2.get(&kind).copied().unwrap_or(200.0)
    }
}

/// The plan geometry of a site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanData {
    pub format: u32,
    pub settings: PlanSettings,
    pub trays: BTreeMap<TrayId, Tray>,
    next_id: u32,
}

impl Default for PlanData {
    fn default() -> Self {
        Self {
            format: PLAN_FORMAT,
            settings: PlanSettings::default(),
            trays: BTreeMap::new(),
            next_id: 1,
        }
    }
}

/// A refused plan edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanError(pub String);

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PlanError {}

impl PlanData {
    /// Adds a tray. Needs two finite points that are not all the same and a positive section.
    pub fn add_tray(
        &mut self,
        name: &str,
        kind: TrayKind,
        points: Vec<(f64, f64)>,
        section_mm2: f64,
        divider: bool,
    ) -> Result<TrayId, PlanError> {
        if points.len() < 2 {
            return Err(PlanError("A tray needs at least two points".into()));
        }
        if points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
            return Err(PlanError("A tray point is not a number".into()));
        }
        if points.windows(2).all(|w| dist(w[0], w[1]) < 1.0) {
            return Err(PlanError("A tray cannot have zero length".into()));
        }
        if section_mm2.is_nan() || section_mm2 <= 0.0 {
            return Err(PlanError("A tray needs a positive section".into()));
        }
        let id = TrayId(self.next_id);
        self.next_id += 1;
        self.trays.insert(
            id,
            Tray {
                id,
                name: name.into(),
                kind,
                points,
                section_mm2,
                divider,
            },
        );
        Ok(id)
    }

    /// Removes a tray.
    pub fn remove_tray(&mut self, id: TrayId) -> Result<(), PlanError> {
        self.trays
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| PlanError(format!("Tray {id} does not exist")))
    }

    /// Moves one vertex of a tray (a drag on the plan).
    pub fn move_point(
        &mut self,
        id: TrayId,
        index: usize,
        to: (f64, f64),
    ) -> Result<(), PlanError> {
        if !to.0.is_finite() || !to.1.is_finite() {
            return Err(PlanError("A tray point is not a number".into()));
        }
        let tray = self
            .trays
            .get_mut(&id)
            .ok_or_else(|| PlanError(format!("Tray {id} does not exist")))?;
        let p = tray
            .points
            .get_mut(index)
            .ok_or_else(|| PlanError(format!("Tray {id} has no point {index}")))?;
        *p = to;
        Ok(())
    }
}

pub(crate) fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

pub(crate) fn manhattan(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

#[cfg(test)]
mod tests;
