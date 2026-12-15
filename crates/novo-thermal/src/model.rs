//! Inputs of the thermal simulation: plain numbers, no project types.
//!
//! **Frame.** Everything is in millimetres in the *interior frame*: origin at
//! the top left of the enclosure interior seen from the front with the door
//! removed, `x` to the right, `y` **down** (the direction gravity pulls), the
//! same orientation as the Cabinet canvas. The caller converts plate
//! coordinates by adding the plate origin. Powers are watts, temperatures
//! degrees Celsius.

use novo_layout::Rect;
use novo_layout::sizing::{Installation, Material};

/// The enclosure and its mounting plate.
#[derive(Debug, Clone, PartialEq)]
pub struct Enclosure {
    /// Outside dimensions, mm. They set the cooling surface (IEC 60890
    /// effective surface, as in `novo_layout::sizing`).
    pub width_mm: f64,
    pub height_mm: f64,
    pub depth_mm: f64,
    /// Wall thickness, mm; the interior is the outside minus this on each side.
    pub wall_mm: f64,
    pub material: Material,
    pub installation: Installation,
    /// The mounting plate in the interior frame.
    pub plate: Rect,
}

impl Enclosure {
    pub fn interior_width_mm(&self) -> f64 {
        self.width_mm - 2.0 * self.wall_mm
    }
    pub fn interior_height_mm(&self) -> f64 {
        self.height_mm - 2.0 * self.wall_mm
    }
    pub fn interior_depth_mm(&self) -> f64 {
        self.depth_mm - 2.0 * self.wall_mm
    }
}

/// One heat-producing device on the plate.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// The caller's id (the project device id), echoed in the results.
    pub id: u64,
    /// Footprint on the plate, interior frame.
    pub footprint: Rect,
    /// How far it stands out from the plate, mm. `None` = 60 mm.
    pub height_mm: Option<f64>,
    /// Effective power loss, W (rated loss times load factor).
    pub loss_w: f64,
    /// Highest air temperature around the device the maker allows (the usual
    /// "ambient operating temperature" of a datasheet), degrees C.
    pub rated_max_ambient_c: Option<f64>,
    /// Highest housing surface temperature allowed, degrees C.
    pub rated_max_surface_c: Option<f64>,
    /// Heat capacity, J/K, for the transient run. `None` = estimated from the
    /// footprint (500 J/K per dm2).
    pub heat_capacity_j_per_k: Option<f64>,
}

impl Device {
    pub fn height(&self) -> f64 {
        self.height_mm.unwrap_or(60.0)
    }
}

/// Something that blocks or slows the air without making heat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObstacleKind {
    /// Slotted wire duct: air passes slowly through the slots.
    Duct,
    /// DIN rail or other low profile part.
    Rail,
    /// A solid partition or bulky part.
    Solid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Obstacle {
    pub kind: ObstacleKind,
    pub rect: Rect,
    /// Share of the air depth it blocks, 0 to 1. `None` = typical for the
    /// kind (duct 0.7, rail 0.15, solid 1.0).
    pub blockage: Option<f64>,
    /// Heat released inside the obstacle, W: the wires lying in a duct
    /// (I²R, see [`crate::wires`]). It enters the air of the cells the
    /// obstacle covers, spread evenly over its footprint. 0 for none.
    pub loss_w: f64,
}

impl Obstacle {
    pub fn blockage(&self) -> f64 {
        self.blockage.unwrap_or(match self.kind {
            ObstacleKind::Duct => 0.7,
            ObstacleKind::Rail => 0.15,
            ObstacleKind::Solid => 1.0,
        })
    }
}

/// Heat released inside the cabinet that is not a device: a busbar system,
/// a transformer's stray heat, wires outside a duct. It enters the air in the
/// cells under `rect` (2D) or in a solid of that footprint (3D), spread
/// evenly. The caller states the part that reaches the cabinet air
/// (for a busbar its `heat_to_air_w`).
#[derive(Debug, Clone, PartialEq)]
pub struct HeatSource {
    /// The caller's id, for the caller's own bookkeeping.
    pub id: u64,
    /// Footprint on the plate, interior frame.
    pub rect: Rect,
    /// Heat into the cabinet air, W.
    pub power_w: f64,
    /// Share of the air depth the body blocks, 0 to 1. `None` = 0.15, a thin
    /// bar or rail.
    pub blockage: Option<f64>,
}

/// Where an opening is.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Placement {
    /// In the top wall, centred at `x_mm`.
    Top { x_mm: f64 },
    /// In the bottom wall, centred at `x_mm`.
    Bottom { x_mm: f64 },
    /// In the left wall, centred at `y_mm`.
    Left { y_mm: f64 },
    /// In the right wall, centred at `y_mm`.
    Right { y_mm: f64 },
    /// In the door (or rear wall), centred at (`x_mm`, `y_mm`).
    Front { x_mm: f64, y_mm: f64 },
}

/// Size of an opening: `width_mm` along x (or along y for a left or right
/// wall), `height_mm` the other way (for a top or bottom wall: the depth).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Opening {
    pub placement: Placement,
    pub width_mm: f64,
    pub height_mm: f64,
}

impl Opening {
    pub fn area_m2(&self) -> f64 {
        self.width_mm * self.height_mm / 1.0e6
    }
}

/// A passive ventilation opening (grille, louvre).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vent {
    pub opening: Opening,
    /// Free share of the opening, 0 to 1 (a louvred grille is 0.5 to 0.7).
    pub free_area_fraction: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FanMode {
    /// Blows outside air in.
    Intake,
    /// Draws inside air out.
    Exhaust,
}

/// A fan with a straight-line curve from (0 flow, `max_pressure_pa`) to
/// (`free_flow_m3h`, 0 pressure), the way a maker's datasheet is read at the
/// two ends.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fan {
    pub opening: Opening,
    pub mode: FanMode,
    pub free_flow_m3h: f64,
    pub max_pressure_pa: f64,
}

/// Which way an internal fan blows, in the interior frame (`y` is down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlowDirection {
    Right,
    Left,
    Up,
    Down,
    /// Towards the door, across the air depth. The 2D slice is depth averaged,
    /// so such a fan only stirs (like the jet term of an opening fan).
    ToDoor,
    /// Towards the mounting plate (see `ToDoor`).
    ToPlate,
}

/// A circulation fan inside the enclosure: it takes air from one side of its
/// disc and puts it on the other, with no opening to the outside. Its flow
/// is therefore not set by a vent but by the resistance of the loop the air
/// has to find.
///
/// Curve: the same straight line from (0 flow, `max_pressure_pa`) to
/// (`free_flow_m3h`, 0 pressure) as an opening fan. `installed_factor`
/// scales both ends for the losses the datasheet does not show (inlet
/// obstruction, swirl, a bad guard); 1.0 is the free-air curve.
#[derive(Debug, Clone, PartialEq)]
pub struct CirculationFan {
    /// Centre in the interior frame, mm.
    pub x_mm: f64,
    pub y_mm: f64,
    /// Fan disc diameter (outer frame), mm.
    pub diameter_mm: f64,
    pub direction: BlowDirection,
    pub free_flow_m3h: f64,
    pub max_pressure_pa: f64,
    /// 1.0 = datasheet curve, below 1 = installed worse than on the test rig.
    pub installed_factor: f64,
    /// Distance of the fan disc from the mounting plate, mm. `None` = half the
    /// air depth. Sets how a jet meets the devices (it passes over their
    /// fronts, or hits them when the fan blows at the plate).
    pub z_mm: Option<f64>,
}

impl CirculationFan {
    /// Free flow after installation, m3/s.
    pub fn q_max_m3s(&self) -> f64 {
        self.free_flow_m3h / 3600.0 * self.installed_factor
    }
    /// Shut-off pressure after installation, Pa.
    pub fn p_max_pa(&self) -> f64 {
        self.max_pressure_pa * self.installed_factor
    }
}

/// Modelling choices and the rough values behind them. Every field is a
/// stated assumption; `Params::cooling_favourable` and
/// `Params::cooling_unfavourable` give the two ends of the range used for
/// the uncertainty band.
#[derive(Debug, Clone, PartialEq)]
pub struct Params {
    /// Grid cell size, mm. Coarsened when the grid would exceed `max_cells`.
    pub cell_mm: f64,
    pub max_cells: usize,
    /// Drag of the loose clutter (wires, rails, bundles) on the air, per metre
    /// of path. Quadratic: pressure drop = rho * c * u^2 per metre.
    pub clutter_drag_per_m: f64,
    /// Unresolved mixing (3D eddies the 2D slice cannot show), m2/s.
    pub mixing_m2s: f64,
    /// Plate-to-air heat transfer coefficient (convection plus radiation), W/m2K.
    pub h_in: f64,
    /// Mounting plate thickness, mm, and conductivity, W/mK.
    pub plate_thickness_mm: f64,
    pub plate_k: f64,
    /// Conductance from device footprint to plate, W/m2K of footprint.
    pub plate_contact_h: f64,
    /// Surface emissivity of devices and share of the radiation that finds a
    /// surface at about the surroundings' temperature.
    pub emissivity: f64,
    pub radiation_view_factor: f64,
    /// Take each device's radiation to the walls from the computed view
    /// factors (`radiation::device_radiation`, walls' inner emissivity from
    /// the shell) instead of `emissivity x radiation_view_factor`. The
    /// favourable/unfavourable bands then scale it by
    /// `radiation_view_factor / 0.5`.
    pub radiation_geometry: bool,
    /// Discharge coefficient of vents and fan openings.
    pub discharge_coefficient: f64,
    /// Multiplier on the wall heat transfer coefficient (IEC 60890 k).
    pub wall_k_scale: f64,
    /// The shell as layers (lane H1). `None` = the default shell of the
    /// enclosure, calibrated to the IEC 60890 coefficient of its material, so
    /// results equal the one-number wall.
    pub shell: Option<crate::shell::ShellModel>,
    /// Extra heat sources besides devices and duct wires (additive; the
    /// engines turn each into a solid body with heat, see [`Scenario::lowered`]).
    pub sources: Vec<HeatSource>,
    /// Solver stop: largest temperature change between iterations, K.
    pub tolerance_k: f64,
    pub max_iterations: usize,
    /// Fans inside the enclosure with no opening (lane H8). Empty = none.
    /// Kept here, not in [`Scenario`], so the existing scenario literals stay
    /// valid.
    pub circulation_fans: Vec<CirculationFan>,
    /// Finned surfaces: device id and its heatsink (lane H8). Empty = none.
    pub heatsinks: Vec<(u64, crate::forced::Heatsink)>,
    /// Let the turbulence behind blocking parts and the fan jets lift the
    /// forced film toward the turbulent plate value. Off keeps the clean
    /// laminar plate (the long-standing behaviour).
    pub wake_turbulence: bool,
}

impl Scenario {
    /// Refuses a heat source with a negative or non-finite power, a
    /// non-finite blockage or a footprint that is not a number. Run before
    /// [`Scenario::lowered`], which would otherwise hide the source from the
    /// solver's own checks.
    pub fn check_sources(&self) -> Result<(), crate::Error> {
        for h in &self.params.sources {
            if !(h.power_w.is_finite() && h.power_w >= 0.0) {
                return Err(crate::Error::Invalid(
                    "a heat source is negative or not a number".into(),
                ));
            }
            if h.blockage.is_some_and(|b| !b.is_finite()) {
                return Err(crate::Error::Invalid(
                    "a heat source blockage is not a number".into(),
                ));
            }
            let r = &h.rect;
            if !(r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite())
                || r.w <= 0.0
                || r.h <= 0.0
            {
                return Err(crate::Error::Invalid(
                    "a heat source has no footprint".into(),
                ));
            }
        }
        Ok(())
    }

    /// The scenario with `Params::sources` turned into obstacles that carry
    /// their heat, which is the form both engines solve (a porous body, like a
    /// duct with wires). Borrowed unchanged when there are no sources.
    ///
    /// **Call [`Scenario::check_sources`] and then this once at the entry of
    /// every solver.** A caller that skips it silently drops the sources: the
    /// engines below it only see obstacles.
    pub fn lowered(&self) -> std::borrow::Cow<'_, Scenario> {
        if self.params.sources.is_empty() && !self.fans_cannot_move_air() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut s = self.clone();
        if self.fans_cannot_move_air() {
            // A sealed box with air pushed in (or drawn out) has no flow to
            // solve: the fan sits at its shut-off pressure and moves nothing.
            // Solving it as an inflow with no outlet makes the pressure
            // iteration blow up ("diverged at iteration 15").
            s.fans.clear();
        }
        for h in std::mem::take(&mut s.params.sources) {
            // A porous body that carries heat: the only obstacle kind whose
            // heat both engines place (ducts with wires).
            s.obstacles.push(Obstacle {
                kind: ObstacleKind::Duct,
                rect: h.rect,
                blockage: Some(match h.blockage {
                    Some(b) if b.is_finite() => b.clamp(0.0, 1.0),
                    _ => 0.15,
                }),
                loss_w: h.power_w,
            });
        }
        std::borrow::Cow::Owned(s)
    }

    /// True when the opening fans (every one of them blowing the same way)
    /// have no passive vent to take the air in or out: with nothing to carry
    /// the air through, they move none. [`Scenario::lowered`] drops them.
    pub fn fans_cannot_move_air(&self) -> bool {
        let Some(first) = self.fans.first() else {
            return false;
        };
        self.vents.is_empty() && self.fans.iter().all(|f| f.mode == first.mode)
    }

    /// The line a result carries when its fans were dropped for that reason.
    pub const FANS_STALLED_NOTE: &'static str = "The fan has no opening to move air through, so it moves none here. Add a grille or an exhaust fan (or turn on the door leaks) and run again.";

    /// The shell in use: the user's, or the default one of the enclosure.
    pub fn shell(&self) -> crate::shell::ShellModel {
        self.params
            .shell
            .clone()
            .unwrap_or_else(|| crate::shell::ShellModel::from_enclosure(&self.enclosure))
    }
}

impl Default for Params {
    fn default() -> Self {
        Params {
            cell_mm: 20.0,
            max_cells: 25_000,
            clutter_drag_per_m: 1.5,
            mixing_m2s: 2.0e-3,
            h_in: 7.0,
            plate_thickness_mm: 2.5,
            plate_k: 50.0,
            plate_contact_h: 15.0,
            emissivity: 0.85,
            radiation_view_factor: 0.5,
            radiation_geometry: false,
            discharge_coefficient: 0.6,
            wall_k_scale: 1.0,
            shell: None,
            sources: Vec::new(),
            tolerance_k: 0.01,
            max_iterations: 60,
            circulation_fans: Vec::new(),
            heatsinks: Vec::new(),
            wake_turbulence: false,
        }
    }
}

impl Params {
    /// The end of the plausible range that cools best.
    pub fn cooling_favourable(&self) -> Params {
        Params {
            clutter_drag_per_m: self.clutter_drag_per_m * 0.5,
            mixing_m2s: self.mixing_m2s * 2.0,
            h_in: self.h_in * 1.4,
            plate_contact_h: self.plate_contact_h * 2.0,
            radiation_view_factor: (self.radiation_view_factor * 1.5).min(1.0),
            wall_k_scale: self.wall_k_scale * 1.1,
            ..self.clone()
        }
    }

    /// The end of the plausible range that cools worst.
    pub fn cooling_unfavourable(&self) -> Params {
        Params {
            clutter_drag_per_m: self.clutter_drag_per_m * 2.0,
            mixing_m2s: self.mixing_m2s * 0.5,
            h_in: self.h_in * 0.6,
            plate_contact_h: self.plate_contact_h * 0.5,
            radiation_view_factor: self.radiation_view_factor * 0.5,
            wall_k_scale: self.wall_k_scale * 0.9,
            ..self.clone()
        }
    }
}

/// Everything the simulation needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub enclosure: Enclosure,
    /// Air temperature outside, degrees C (use the highest ambient).
    pub ambient_c: f64,
    pub devices: Vec<Device>,
    pub obstacles: Vec<Obstacle>,
    pub vents: Vec<Vent>,
    pub fans: Vec<Fan>,
    pub params: Params,
}

/// How a transient run starts and runs.
#[derive(Debug, Clone, PartialEq)]
pub struct TransientSettings {
    pub duration_s: f64,
    /// Number of time steps (implicit, so any number is stable).
    pub steps: usize,
    /// Start from the steady state at `initial_load` instead of a cold
    /// cabinet at ambient.
    pub start_from_steady: bool,
    /// Load factor (0 to 1, multiplies every loss) applied from the given
    /// time on, as `(from_s, factor)`. Empty = full load for the whole run.
    pub load_schedule: Vec<(f64, f64)>,
    /// Keep a field snapshot this often, s. `None` = first, middle, last.
    pub snapshot_every_s: Option<f64>,
}

impl Default for TransientSettings {
    fn default() -> Self {
        TransientSettings {
            duration_s: 3600.0,
            steps: 120,
            start_from_steady: false,
            load_schedule: Vec::new(),
            snapshot_every_s: None,
        }
    }
}

#[cfg(test)]
mod stalled_fan_tests {
    use super::*;

    fn fan(mode: FanMode) -> Fan {
        Fan {
            opening: Opening {
                placement: Placement::Front {
                    x_mm: 300.0,
                    y_mm: 700.0,
                },
                width_mm: 150.0,
                height_mm: 150.0,
            },
            mode,
            free_flow_m3h: 100.0,
            max_pressure_pa: 60.0,
        }
    }

    fn scenario(fans: Vec<Fan>, vents: usize) -> Scenario {
        let mut s = Scenario {
            enclosure: Enclosure {
                width_mm: 600.0,
                height_mm: 800.0,
                depth_mm: 300.0,
                wall_mm: 2.0,
                material: novo_layout::sizing::Material::Steel,
                installation: novo_layout::sizing::Installation::Wall,
                plate: novo_layout::Rect {
                    x: 40.0,
                    y: 40.0,
                    w: 510.0,
                    h: 700.0,
                },
            },
            ambient_c: 25.0,
            devices: vec![],
            obstacles: vec![],
            vents: vec![],
            fans: vec![],
            params: Params::default(),
        };
        s.fans = fans;
        for _ in 0..vents {
            s.vents.push(Vent {
                opening: Opening {
                    placement: Placement::Top { x_mm: 300.0 },
                    width_mm: 200.0,
                    height_mm: 100.0,
                },
                free_area_fraction: 0.6,
            });
        }
        s
    }

    #[test]
    fn only_fans_that_all_blow_one_way_into_a_sealed_box_are_stalled() {
        assert!(scenario(vec![fan(FanMode::Intake)], 0).fans_cannot_move_air());
        assert!(scenario(vec![fan(FanMode::Exhaust)], 0).fans_cannot_move_air());
        assert!(!scenario(vec![], 0).fans_cannot_move_air());
        assert!(!scenario(vec![fan(FanMode::Intake)], 1).fans_cannot_move_air());
        assert!(
            !scenario(vec![fan(FanMode::Intake), fan(FanMode::Exhaust)], 0).fans_cannot_move_air()
        );
    }

    #[test]
    fn lowering_drops_the_stalled_fans_and_keeps_the_others() {
        assert!(
            scenario(vec![fan(FanMode::Intake)], 0)
                .lowered()
                .fans
                .is_empty()
        );
        assert_eq!(
            scenario(vec![fan(FanMode::Intake)], 1).lowered().fans.len(),
            1
        );
    }
}
