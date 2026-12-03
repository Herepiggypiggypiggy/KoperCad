//! Part of the former single-file `solver.rs`; no behaviour change.

use super::*;

/// Thermal condition on a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThermalBc {
    Adiabatic,
    /// Fixed wall temperature, degrees C.
    Fixed(f64),
    /// Heat leaves through a film to air at `t_out` (degrees C):
    /// `h` is the film coefficient, W/m2K (an outside wall, IEC 60890).
    Convective {
        h: f64,
        t_out: f64,
    },
    /// Heat leaves the air next to the wall as a whole: `u` (W/m2K) is the
    /// overall coefficient from the air to air at `t_out`, inner film, sheet
    /// and outer film together (IEC 60890 `k`). It replaces the half cell of
    /// conduction in `Convective`, so the coarse inner boundary layer is not
    /// counted on top of a coefficient that already contains it.
    Overall {
        u: f64,
        t_out: f64,
    },
}

/// Condition on one of the six domain faces (all walls).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceBc {
    /// Wall velocity, m/s (only the tangential components count).
    pub wall_velocity: [f64; 3],
    /// Free slip instead of no slip (used for the unused depth of 2D cases).
    pub slip: bool,
    pub thermal: ThermalBc,
}

impl FaceBc {
    pub const WALL: FaceBc = FaceBc {
        wall_velocity: [0.0; 3],
        slip: false,
        thermal: ThermalBc::Adiabatic,
    };
    /// Symmetry plane: free slip, adiabatic.
    pub const SYMMETRY: FaceBc = FaceBc {
        wall_velocity: [0.0; 3],
        slip: true,
        thermal: ThermalBc::Adiabatic,
    };
}

/// Face names; the index is `2 * axis + (1 if the max side)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    XMin = 0,
    XMax = 1,
    YMin = 2,
    YMax = 3,
    ZMin = 4,
    ZMax = 5,
}

#[derive(Debug, Clone)]
pub struct FlowConfig {
    /// Kinematic viscosity, m2/s.
    pub nu: f64,
    /// Thermal diffusivity, m2/s.
    pub alpha: f64,
    /// Thermal conductivity of the fluid, W/mK (with `alpha` it gives
    /// rho cp, which turns film coefficients into the cell equation).
    pub conductivity: f64,
    /// Thermal expansion coefficient, 1/K.
    pub beta: f64,
    /// Gravity vector, m/s2, in the frame of the mesh (`y` down: `[0, 9.81, 0]`).
    pub gravity: [f64; 3],
    pub scheme: Scheme,
    pub faces: [FaceBc; 6],
    /// Volumetric heating per cell, K/s (heat / (rho cp)), or none.
    pub heat_source: Option<Vec<f64>>,
    /// Turbulent Prandtl number: the eddy diffusivity is `nu_t / prandtl_t`.
    pub prandtl_t: f64,
    /// Openings to the outside air. Empty = closed box.
    pub openings: Vec<OpenPatch>,
    /// Temperature of the outside air and buoyancy reference, degrees C.
    /// `None` = the volume mean (right for a closed box); with openings set
    /// it to the outside temperature so the stack effect comes out.
    pub t_ref: Option<f64>,
    /// Density, kg/m3: turns fan curves in Pa into the kinematic pressure.
    pub rho: f64,
    /// Solids in the grid (conjugate heat transfer). `None` = all air.
    pub medium: Option<Medium>,
    /// Relative residual the pressure projection solves to each step. The
    /// default is tight (benchmarks); a march to a steady state does not need
    /// the last digits and may loosen it.
    pub pressure_tol: f64,
    /// The mounting plate as a thin sheet on the rear face (`ZMin`), if any.
    /// Where it covers a column, the rear thermal condition acts only on the
    /// bare part and the sheet carries the heat to the outside instead.
    pub plate: Option<PlateSheet>,
    /// Surface film coefficient of each device (by the slot of
    /// [`Medium::dev_slot`]), W/m2K. A face between a device cell and an air
    /// cell then conducts as the half cell of the device in series with this
    /// film; empty keeps plain cell-to-cell conduction.
    pub device_film_h: Vec<f64>,
    /// True exposed surface of each device (to air, without the foot), m2.
    /// The film conducts as if the faces the grid found had this area (the
    /// grid cuts a device in steps), so the result does not depend on how
    /// the mesh meets the device. Missing or 0 = the grid's own area.
    pub device_exposed_m2: Vec<f64>,
    /// True contact area of each device on the plate sheet, m2; same idea.
    pub device_contact_m2: Vec<f64>,
    /// Height of each device (the 2D engine's characteristic length), m, and
    /// the radiation constants: with them the solver refreshes the films
    /// itself every [`FILM_EVERY`] steps or iterations.
    pub device_length_m: Vec<f64>,
    pub device_emissivity: f64,
    pub device_view: f64,
    /// Per device, the computed radiation exchange per m2 of exposed surface
    /// (`novo_thermal::radiation::device_exchanges`); `None` = use
    /// `device_emissivity x device_view`. The view then only scales the
    /// favourable/unfavourable bands (`device_view / 0.5`).
    pub device_rad_exchange: Vec<Option<f64>>,
    /// Surface-to-surface radiation between devices, plate and walls. When
    /// set, the device films are convection only (set `device_emissivity`
    /// to 0) and the solver refreshes the radiative heat every
    /// [`RAD_EVERY`] steps or iterations.
    pub radiation: Option<std::sync::Arc<crate::rad::RadPlan>>,
    /// Fans inside the domain (see [`super::super::InteriorFan`]). Empty = none.
    pub interior_fans: Vec<super::super::InteriorFan>,
}

/// Steps (or steady iterations) between refreshes of the device films.
pub const FILM_EVERY: usize = 10;
/// Steps (or steady iterations) between refreshes of the radiative heat.
pub const RAD_EVERY: usize = 10;

impl FlowConfig {
    /// Air near 25 degrees C with closed no-slip adiabatic walls.
    pub fn air() -> FlowConfig {
        FlowConfig {
            nu: 1.55e-5,
            alpha: 2.2e-5,
            conductivity: 0.026,
            beta: 1.0 / 298.15,
            gravity: [0.0, 9.81, 0.0],
            scheme: Scheme::VanLeer,
            faces: [FaceBc::WALL; 6],
            heat_source: None,
            prandtl_t: 0.85,
            openings: Vec::new(),
            t_ref: None,
            rho: 1.18,
            medium: None,
            pressure_tol: 1e-9,
            plate: None,
            device_film_h: Vec::new(),
            device_exposed_m2: Vec::new(),
            device_contact_m2: Vec::new(),
            device_length_m: Vec::new(),
            device_emissivity: 0.85,
            device_view: 0.5,
            device_rad_exchange: Vec::new(),
            radiation: None,
            interior_fans: Vec::new(),
        }
    }
}

/// What one step did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepInfo {
    pub dt: f64,
    /// Largest velocity change per second over the step (steadiness).
    pub max_accel: f64,
    /// Largest temperature change per second.
    pub max_dtdt: f64,
    pub pressure_iterations: usize,
}
