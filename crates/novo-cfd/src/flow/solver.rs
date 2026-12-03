use super::mesh::Mesh;
use super::par::{for_planes, max_over_planes};
use super::pressure::{PressureSolver, Smoother};
use super::scheme::{Sample, Scheme, face_value};
use super::sheet::{PlateSheet, SheetGeometry};
use crate::openings::{OpenPatch, OpenSet};
use crate::solids::Medium;

mod steady;
pub use steady::{
    RunStatus, SteadyConfig, SteadyInfo, SteadyLimits, SteadyReport, SteadyRun, SteadyState,
};

pub struct FlowSolver {
    pub mesh: Mesh,
    pub cfg: FlowConfig,
    /// Velocity components on their faces, m/s.
    pub vel: [Vec<f64>; 3],
    /// Kinematic pressure (pressure / rho), m2/s2, zero mean.
    pub p: Vec<f64>,
    pub t: Vec<f64>,
    pub time: f64,
    /// Multiplies every heat source (config and medium): the load share of a
    /// transient run. 1 = rated.
    pub heat_scale: f64,
    /// Eddy viscosity per cell, m2/s, set by a turbulence model each step.
    /// Momentum diffuses with `nu + nu_t`, heat with `k + rho cp nu_t / prandtl_t`,
    /// both as the harmonic mean over a face. The cross terms of the stress
    /// tensor (gradients of `nu_t`) are neglected. `None` is laminar flow and
    /// gives bit-identical results.
    pub nu_t: Option<Vec<f64>>,
    /// Wall function values, per cell and face (index `2 * axis + high`, the
    /// order of [`Face`]): the viscosity / diffusivity that replaces `nu` /
    /// `alpha` between the cell centre and the wall (a domain wall or a
    /// solid). `NaN` keeps the molecular value.
    pub wall_nu: Option<Vec<[f64; 6]>>,
    pub wall_alpha: Option<Vec<[f64; 6]>>,
    t_buoyancy_ref: f64,
    pressure: PressureSolver,
    /// The openings resolved on the mesh.
    pub open: OpenSet,
    /// Smoothed speed at each open face, m/s (lags the quadratic losses).
    open_speed: Vec<f64>,
    open_alpha: Vec<f64>,
    /// Inflow temperature of each patch, degrees C.
    t_in: Vec<f64>,
    /// Volumetric heat capacity per cell, J/m3K (air where there is no solid).
    c_cell: Vec<f64>,
    /// Conductivity per cell, W/mK.
    k_cell: Vec<f64>,
    /// Conductivity of the face below each cell along each axis (harmonic
    /// mean of the two cells), W/mK; 0 on the domain boundary.
    k_face: [Vec<f64>; 3],
    /// Convection scale per cell: heat capacity of air over the cell's.
    conv_scale: Vec<f64>,
    /// Heating per cell, K/s (from the config and the medium).
    q_cell: Vec<f64>,
    /// Quadratic drag per cell and axis, 1/m (porous cells), if any.
    drag_cell: Option<[Vec<f64>; 3]>,
    /// Drag rate `F |u|` on each velocity face, 1/s (lagged one step).
    drag_rate: [Vec<f64>; 3],
    /// Plate sheet state, if the configuration has one.
    sheet: Option<Sheet>,
    /// Faces between a device cell and an air cell that carry a film.
    film_faces: Vec<FilmFace>,
    /// Faces (keyed like `k_face`) whose conductance is the device film: the
    /// eddy conductivity must not scale them, the film is the whole wall layer.
    film_mask: [Vec<bool>; 3],
    /// Factor on each device's film coefficient (true area over grid area).
    film_scale: Vec<f64>,
    film_clock: usize,
    /// Heat moved from the device to the air by the film reference, K/s per
    /// cell: the film reads the air at a fixed distance, the face reads the
    /// first cell, and this is the difference (zero where they coincide).
    q_film: Vec<f64>,
    /// Radiation part of each device's film, W/m2K: it does not warm the air,
    /// so only the rest of the film is a boundary layer (see
    /// [`film_conductance`]).
    film_rad: Vec<f64>,
    rad_state: Option<crate::rad::RadState>,
    /// Radiative heat of the last update (see [`crate::rad::RadLoad`]).
    pub rad_load: Option<crate::rad::RadLoad>,
    rad_clock: usize,
}

/// Temperatures and constants of the plate sheet.
struct Sheet {
    geo: SheetGeometry,
    t: Vec<f64>,
    /// Exchange with the cell in front, W/K: contact where a solid stands on
    /// the column, film where it is bare.
    g_col: Vec<f64>,
    /// The contact part of `g_col`, W/K.
    g_contact: Vec<f64>,
}

/// A face between a device cell and an air cell.
struct FilmFace {
    axis: usize,
    /// Cell on the high side (key of `k_face`).
    hi: usize,
    /// Distance between the two cell centres, m.
    dist: f64,
    /// Half cell of the device in series, m2K/W.
    r_dev: f64,
    /// Device slot.
    slot: usize,
    /// The air cell of the face.
    air: usize,
    /// Distance from the device surface to the centre of the air cell, m.
    y_air: f64,
    /// Air temperature the convective film is measured against: the two
    /// cells that enclose the fixed distance [`FILM_REF_M`] from the surface,
    /// and the weight of the second. `None` when the first air cell already
    /// sits at or beyond that distance (the film then reads that cell).
    air_ref: Option<([usize; 2], f64)>,
}

mod build;
mod config;
mod drag_open;
mod film;
#[cfg(test)]
mod film_tests;
mod films;
mod heat_out;
mod queries;
mod stepping;
mod sweep;
mod temperature;

pub use config::*;

use film::*;
use sweep::*;
