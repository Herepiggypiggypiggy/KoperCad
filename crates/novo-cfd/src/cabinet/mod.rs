//! The cabinet solver: the real [`Solver`] behind the Heat layer (lane CFD-INT).
//!
//! It strings the engines of this crate together for one scenario: the
//! graded mesh with exact material shares (`mesh`), solids with conjugate
//! heat transfer, slotted ducts as porous media and the enclosure wall films
//! (`solids`), vents and fans (`openings`) and the flow core (`flow`). It
//! marches the flow in time until the stored heat stops changing (see
//! [`march`]), publishes progress while it runs and turns the final state
//! into a [`CfdSnapshot`] (see [`snapshot`]).
//!
//! What is modelled and what is not, per level:
//!
//! - Laminar buoyant flow, conduction in devices, plate, rails and walls,
//!   outside films from IEC 60890, vents and fans, slotted ducts as porous
//!   media. All levels.
//! - Radiation: grey surface-to-surface exchange between devices, plate and
//!   walls (`rad`), on at the Fine level by default ([`RadMode`]); the cheaper
//!   levels keep the 2D engine's film. Result: `CfdSnapshot::heat_paths` and
//!   `radiation_on`.
//! - Turbulence is coupled with [`CabinetSolver::with_turbulence`]; the
//!   default is laminar.
//!
//! Where the user finds it: Cabinet view, Heat layer, Simulate
//! (`cabinet.thermal.simulate`).

mod march;
pub(crate) mod snapshot;
mod statement;
mod steady;
mod transient;
mod tuning;
mod warm;

use std::time::Instant;

use novo_thermal::Scenario;

use crate::large::{AUTO_RATIO, LargeMode, ReduceSettings, expand, reduce_with};
use crate::mesh::{MeshSettings, plan_grid_report};
use crate::result::{CfdSnapshot, CfdSnapshot as Snap, Fidelity};
use crate::solids::{DuctModel, FlowSetup, SolidsSettings};
use crate::solver::{CfdError, Control, Solver};
use crate::turb::{TurbModel, TurbState};

pub use march::{MarchLimits, MarchState, MarchStatus};
pub use statement::{ENCLOSURE_VALIDATED, accuracy_for, accuracy_with_turbulence, mark_radiation};
pub use steady::{CabinetSteady, PREVIEW_NOTE};
pub use tuning::{LevelTuning, Method, Tuning};

/// The solver the app runs for Coarse, Medium and Fine.
#[derive(Debug, Clone, Default)]
pub struct CabinetSolver {
    pub tuning: Tuning,
    /// Turbulence model; `Laminar` (the default) leaves the flow untouched.
    pub turbulence: TurbModel,
    /// Second-order (limited) convection of the turbulence scalars.
    pub second_order_turbulence: bool,
    /// Surface-to-surface radiation between devices, plate and walls.
    pub radiation: RadMode,
    /// How a wire duct is treated: a slotted (porous) duct by default.
    pub duct: DuctModel,
    /// Whether a cabinet whose full grid is far over the cell budget runs
    /// as a reduced model (see [`crate::large`]).
    pub large: LargeMode,
}

/// Whether the cabinet solver couples radiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadMode {
    /// On at the Fine level only (the design: "Fine: turbulence and
    /// radiation on"); the cheaper levels keep the 2D engine's film.
    #[default]
    Auto,
    On,
    Off,
}

impl RadMode {
    fn at(self, f: Fidelity) -> bool {
        match self {
            RadMode::Auto => f == Fidelity::Fine,
            RadMode::On => true,
            RadMode::Off => false,
        }
    }
}

impl CabinetSolver {
    pub fn new(tuning: Tuning) -> CabinetSolver {
        CabinetSolver {
            tuning,
            turbulence: TurbModel::Laminar,
            second_order_turbulence: false,
            radiation: RadMode::Auto,
            duct: DuctModel::default(),
            large: LargeMode::Auto,
        }
    }

    /// The same solver with another large-cabinet mode.
    pub fn with_large(mut self, mode: LargeMode) -> CabinetSolver {
        self.large = mode;
        self
    }

    /// The same solver with another duct model (slot share, porosity): the
    /// comparison cases of the duct study use a closed duct and a free one.
    pub fn with_duct(mut self, duct: DuctModel) -> CabinetSolver {
        self.duct = duct;
        self
    }

    /// The same solver with radiation forced on or off (the Simulate
    /// dialog's Radiation toggle).
    pub fn with_radiation(mut self, mode: RadMode) -> CabinetSolver {
        self.radiation = mode;
        self
    }

    /// The same solver with a turbulence model (k-omega SST is the
    /// recommended one; k-epsilon is the cross check).
    pub fn with_turbulence(mut self, model: TurbModel) -> CabinetSolver {
        self.turbulence = model;
        self
    }

    /// Limited second-order convection for k and omega/epsilon instead of
    /// first-order upwind.
    pub fn with_second_order_turbulence(mut self, on: bool) -> CabinetSolver {
        self.second_order_turbulence = on;
        self
    }
}

impl CabinetSolver {
    fn mesh_for(&self, fidelity: Fidelity) -> Result<MeshSettings, CfdError> {
        let lvl = self
            .tuning
            .level(fidelity)
            .ok_or(CfdError::Unsupported(fidelity))?;
        MeshSettings::for_fidelity(fidelity)
            .map(|m| MeshSettings {
                target_cells: lvl.target_cells.unwrap_or(m.target_cells),
                ..lvl.mesh.unwrap_or(m)
            })
            .map_err(|e| CfdError::Setup(e.to_string()))
    }

    /// The solver on this scenario exactly as given.
    fn solve_scenario(
        &self,
        scenario: &Scenario,
        fidelity: Fidelity,
        control: &Control,
        publish: &mut dyn FnMut(&CfdSnapshot),
    ) -> Result<CfdSnapshot, CfdError> {
        let lvl = self
            .tuning
            .level(fidelity)
            .ok_or(CfdError::Unsupported(fidelity))?;
        let t0 = Instant::now();
        control.set_phase("Meshing");
        let mesh = self.mesh_for(fidelity)?;
        let st = SolidsSettings {
            mesh,
            solid_speedup: lvl.solid_speedup,
            duct: self.duct,
            ..SolidsSettings::default()
        };
        let mut setup =
            FlowSetup::new(scenario, &st).map_err(|e| CfdError::Setup(e.to_string()))?;
        if control.is_cancelled() {
            return Err(CfdError::Cancelled);
        }
        if self.radiation.at(fidelity) {
            control.set_phase("Radiation view factors");
            setup.enable_radiation(scenario, &crate::rad::RadSettings::default());
        }
        if control.is_cancelled() {
            return Err(CfdError::Cancelled);
        }
        control.set_phase("Building the flow model");
        let mut flow = setup.solver();
        flow.cfg.pressure_tol = lvl.pressure_tol;
        if lvl.warm_start {
            control.set_phase("Starting from the 2D estimate");
        }
        let warm = lvl.warm_start && warm::warm_start(&setup, scenario, &mut flow);
        if control.is_cancelled() {
            return Err(CfdError::Cancelled);
        }
        control.set_phase("Iterating");
        let view = snapshot::View::new(&setup, scenario, fidelity);
        // A level flagged `turbulent` marches; otherwise the steady iteration
        // drives the turbulence model (if any) itself. k-epsilon marches: in
        // the pseudo-time iteration its eddy viscosity runs away (nu_t/nu of
        // 1e4 and more where the march gives 30 to 50).
        let steady_model = matches!(self.turbulence, TurbModel::Laminar | TurbModel::KOmegaSst);
        if lvl.method == Method::Steady && steady_model && flow.nu_t.is_none() && !lvl.turbulent {
            let turb = (self.turbulence != TurbModel::Laminar).then(|| {
                let h = flow.mesh.edges[1].last().copied().unwrap_or(1.0);
                let mut t = TurbState::for_flow(&flow, self.turbulence, 0.1, 0.02 * h);
                t.cfg.second_order = self.second_order_turbulence;
                t
            });
            return solve_steady(
                &setup,
                SteadyJob {
                    fidelity,
                    lvl,
                    model: self.turbulence,
                    turb,
                    warm,
                    fan: !scenario.fans.is_empty(),
                    t0,
                },
                control,
                publish,
                flow,
                view,
            );
        }
        let limits = MarchLimits::from(lvl);
        let mut march = MarchState::new(&setup, &flow);
        if self.turbulence != TurbModel::Laminar {
            let h = flow.mesh.edges[1].last().copied().unwrap_or(1.0);
            // natural convection in a cabinet moves at about 0.1 m/s
            let mut t = TurbState::for_flow(&flow, self.turbulence, 0.1, 0.02 * h);
            t.cfg.second_order = self.second_order_turbulence;
            march.turb = Some(t);
        }
        let model = self.turbulence;
        let finish = |mut s: Snap, march: &MarchState| -> Snap {
            if let Some(t) = &march.turb {
                s.turb_visc_ratio = t.viscosity_ratio();
                s.accuracy = accuracy_with_turbulence(s.progress.fidelity, model);
                if s.radiation_on {
                    statement::mark_radiation(&mut s.accuracy);
                }
            }
            s
        };
        let mut last_full = Instant::now() - lvl.full_snapshot_every;
        let mut snap = finish(
            view.build(&flow, &march.progress(fidelity, 0.0, &flow, &setup)),
            &march,
        );
        loop {
            let mut status = march.advance(&setup, &mut flow, &limits, control, lvl.report_every);
            if !status.finished() && lvl.max_wall.is_some_and(|w| t0.elapsed() >= w) {
                status = MarchStatus::OutOfTime;
            }
            if control.is_cancelled() {
                return Err(CfdError::Cancelled);
            }
            if flow.divergence_max() > 1.0 || !flow.mean_temperature().is_finite() {
                return Err(CfdError::Diverged(march.steps));
            }
            let progress = march.progress(fidelity, t0.elapsed().as_secs_f64(), &flow, &setup);
            if status.finished() {
                let mut done = finish(view.build(&flow, &progress), &march);
                done.progress.converged = march.converged;
                if !scenario.fans.is_empty() {
                    done.notes.push(
                        "Fan case on the transient march: this path can create energy with a fan (3 to 14 % in tests), so read temperatures as an estimate.".into(),
                    );
                }
                done.notes.push(
                    if march.converged {
                        "Steady: the stored heat changes by less than the tolerance."
                    } else {
                        "Stopped before a steady state (time budget): the field is still \
                         developing; temperatures are not final."
                    }
                    .into(),
                );
                if warm {
                    done.notes.push(
                        "Started from the 2D estimate (the end state does not depend on it)."
                            .into(),
                    );
                }
                return Ok(done);
            }
            if last_full.elapsed() >= lvl.full_snapshot_every {
                snap = finish(view.build(&flow, &progress), &march);
                last_full = Instant::now();
            } else {
                snap.progress = progress;
            }
            publish(&snap);
        }
    }
}

impl Solver for CabinetSolver {
    fn solve(
        &self,
        scenario: &Scenario,
        fidelity: Fidelity,
        control: &Control,
        publish: &mut dyn FnMut(&CfdSnapshot),
    ) -> Result<CfdSnapshot, CfdError> {
        scenario
            .check_sources()
            .map_err(|e| CfdError::Setup(e.to_string()))?;
        let stalled = scenario.fans_cannot_move_air();
        let lowered = scenario.lowered();
        let scenario = &*lowered;
        let note = |mut s: CfdSnapshot| {
            if stalled {
                s.notes.push(Scenario::FANS_STALLED_NOTE.into());
            }
            s
        };
        control.set_phase("Planning the grid");
        let mesh = self.mesh_for(fidelity)?;
        let reduce_it = match self.large {
            LargeMode::Off => false,
            LargeMode::Force => true,
            LargeMode::Auto => plan_grid_report(scenario, &mesh)
                .is_ok_and(|p| p.grid.cells() as f64 > AUTO_RATIO * mesh.target_cells as f64),
        };
        if !reduce_it {
            return self
                .solve_scenario(scenario, fidelity, control, publish)
                .map(note);
        }
        control.set_phase("Reducing the cabinet");
        let Some(red) = reduce_with(
            scenario,
            &ReduceSettings {
                mesh,
                ..ReduceSettings::for_cells(mesh.target_cells)
            },
            &|| control.is_cancelled(),
        ) else {
            return Err(CfdError::Cancelled);
        };
        let mut inner = |s: &CfdSnapshot| publish(&expand(s, &red, scenario));
        let done = self.solve_scenario(&red.scenario, fidelity, control, &mut inner)?;
        Ok(note(expand(&done, &red, scenario)))
    }
}

/// What a result with a fan may claim about its heat balance. The jets of a
/// second-order fan model fluctuate, so heat in and out agree to about 3 % on
/// one window of means (a longer window gives better), and the transient
/// march can create energy with a fan (open defect, see the validation notes).
pub const FAN_BALANCE_NOTE: &str = "Fan case: the heat balance is good to about 3 % on one window of means (the fan jets fluctuate), so temperatures are an estimate to that extent.";

/// What `solve_steady` needs besides the setup and the flow.
struct SteadyJob<'a> {
    fidelity: Fidelity,
    lvl: &'a LevelTuning,
    model: TurbModel,
    turb: Option<TurbState>,
    warm: bool,
    /// The scenario has a fan: see [`FAN_BALANCE_NOTE`].
    fan: bool,
    t0: Instant,
}

/// The steady path: iterate, publish progress, finish with window means.
fn solve_steady(
    setup: &FlowSetup,
    job: SteadyJob,
    control: &Control,
    publish: &mut dyn FnMut(&CfdSnapshot),
    mut flow: crate::flow::FlowSolver,
    view: snapshot::View,
) -> Result<CfdSnapshot, CfdError> {
    use crate::flow::RunStatus;
    let SteadyJob {
        fidelity,
        lvl,
        model,
        turb,
        warm,
        fan,
        t0,
    } = job;
    let mut run = CabinetSteady::new(setup, &flow, lvl).with_turbulence(turb);
    let finish = |mut s: Snap, run: &CabinetSteady| -> Snap {
        if let Some(t) = &run.turb {
            s.turb_visc_ratio = t.viscosity_ratio();
            s.accuracy = accuracy_with_turbulence(s.progress.fidelity, model);
            if s.radiation_on {
                statement::mark_radiation(&mut s.accuracy);
            }
        }
        s
    };
    let mut last_full = Instant::now() - lvl.full_snapshot_every;
    let mut snap = finish(view.build(&flow, &run.progress(fidelity, 0.0, &flow)), &run);
    loop {
        let mut status = run.advance(&mut flow, lvl.report_every.max(5));
        let out_of_time = lvl.max_wall.is_some_and(|w| t0.elapsed() >= w);
        if status == RunStatus::Running && out_of_time {
            status = RunStatus::OutOfIterations;
        }
        if control.is_cancelled() {
            return Err(CfdError::Cancelled);
        }
        if flow.divergence_max() > 1.0 || !flow.mean_temperature().is_finite() {
            return Err(CfdError::Diverged(run.run.report().iterations));
        }
        let progress = run.progress(fidelity, t0.elapsed().as_secs_f64(), &flow);
        if status != RunStatus::Running {
            let mut done = finish(view.build(&flow, &progress), &run);
            done.progress.converged = status == RunStatus::Converged;
            done.notes.push(if status == RunStatus::Converged {
                "Steady: heat in and out balance and the temperatures stopped drifting \
                     (means over the last window)."
                    .to_string()
            } else {
                steady::unconverged_note(&run.run.report())
            });
            let imbalance = run.run.report().imbalance.abs();
            if imbalance > 0.02 {
                done.notes.push(format!(
                    "Heat balance off by {:.1} %: the result is an estimate to that extent \
                     (heat in and out of the means over the last window).",
                    100.0 * imbalance
                ));
            }
            if fan {
                done.notes.push(format!(
                    "{FAN_BALANCE_NOTE} Heat balance here: {:+.1} %.",
                    100.0 * run.run.report().imbalance
                ));
            }
            if status != RunStatus::Converged && run.run.report().stage == 0 {
                // stopped inside the first-order stage: say so
                done.notes.push(PREVIEW_NOTE.into());
            }
            if warm {
                done.notes.push(
                    "Started from the 2D estimate (the end state does not depend on it).".into(),
                );
            }
            return Ok(done);
        }
        if last_full.elapsed() >= lvl.full_snapshot_every {
            snap = finish(view.build(&flow, &progress), &run);
            if run.is_preview() {
                snap.notes.push(PREVIEW_NOTE.into());
            }
            last_full = Instant::now();
        } else {
            snap.progress = progress;
        }
        publish(&snap);
    }
}
