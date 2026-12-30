//! The Heat view of the Cabinet plate: a temperature map, contours, hot
//! spots, airflow and device badges drawn over the plate. Spec:
//! `docs/design/thermal-visuals.md`.
//!
//! Before a run the field comes from the synthetic model of `novo-heatview`
//! built from the placed devices and their `power_loss_w`; the view says so.
//! "Simulate" (`heat.simulate`) builds a scenario from the project, runs the
//! solver on a worker thread and replaces the synthetic field with the
//! result; the legend names the fidelity. Drawing is thin: all numbers come
//! from `novo-heatview`.

pub(in crate::app) mod arrows;
pub(in crate::app) mod busbars;
pub(in crate::app) mod carry;
pub(in crate::app) mod cloud;
pub(in crate::app) mod compare;
pub(in crate::app) mod cooling;
pub(in crate::app) mod export;
pub(in crate::app) mod flow;
pub(in crate::app) mod inside_fans;
pub(in crate::app) mod layout;
pub(in crate::app) mod legend;
pub(in crate::app) mod live;
pub(in crate::app) mod model_bridge;
pub(in crate::app) mod modes;
pub(in crate::app) mod numbers;
pub(in crate::app) mod openings;
pub(in crate::app) mod openings_store;
pub(in crate::app) mod pick;
pub(in crate::app) mod preview_air;
pub(in crate::app) mod probe;
pub(in crate::app) mod progress;
pub(in crate::app) mod run;
pub(in crate::app) mod saved;
pub(in crate::app) mod scale_store;
pub(in crate::app) mod settings;
pub(in crate::app) mod shell;
pub(in crate::app) mod spots;
pub(in crate::app) mod status;
pub(in crate::app) mod surfaces;
pub(in crate::app) mod sweep;
pub(in crate::app) mod three_d;
pub(in crate::app) mod time;
pub(in crate::app) mod verdict;
pub(in crate::app) mod whatif;
pub(in crate::app) mod wires;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2};
use novo_canvas::Viewport;
use novo_heatview::cfd::{self, Window};
use novo_heatview::contour::{self, Contour};
use novo_heatview::hotspot::{self, Peak};
use novo_heatview::range::{self, Range};
use novo_heatview::streamline::{self, Spacing, Streamline};
use novo_heatview::synthetic::{SynthDevice, SynthScene};
use novo_heatview::{Scalar, Vector};
use novo_theme::heat::{self, Verdict};
use novo_theme::icons;
use novo_theme::tokens as t;
use novo_thermal::Status;

use crate::app::heat::compare::Diff;
use crate::app::heat::flow::FlowMode;
use crate::app::heat::run::{Event, Runner, Solution};
use crate::app::heat::settings::HeatSettings;
use novo_cfd::sched::Outcome;
use novo_cfd::{CfdError, Progress};

/// Opacity of the map over the drawing; the devices stay readable through it.
const MAP_ALPHA: f32 = 0.62;
/// Solver cell for the synthetic model, mm.
const CELL_MM: f64 = 10.0;
/// Gap between the two plates of the side by side compare, mm.
const SIDE_GAP_MM: f64 = 80.0;

/// One placed device as the view needs it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Item {
    pub id: u64,
    pub tag: String,
    /// Footprint in plate mm, `y` down.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub loss_w: f64,
    /// False when no loss figure exists for the device (drawn as "no data",
    /// not as a cool 0 W device).
    pub loss_known: bool,
    /// True when the loss figure is a planning estimate, not a maker value.
    pub loss_estimated: bool,
    /// The loss comes from a part whose values no second reader has checked.
    pub loss_unconfirmed: bool,
}

/// What the view draws from: the plate and its devices.
pub(super) struct Input {
    pub plate: (f64, f64),
    /// Outside air temperature, degrees C (the sizing request's).
    pub ambient: f64,
    pub items: Vec<Item>,
    /// The latest solver result, if a run has produced one.
    pub solution: Option<Arc<Solution>>,
    /// The result kept as A for comparison.
    pub kept: Option<Arc<Solution>>,
    /// Mean air rise over ambient from a quick lumped model of the actual
    /// enclosure, K (an estimate): scales the preview to the cabinet's size.
    pub air_rise_k: Option<f64>,
}

/// What a run needs to remember about the moment it started.
#[derive(Debug, Clone)]
pub(super) struct Meta {
    /// The scenario the run solves; a result is out of date once the
    /// cabinet's scenario differs from it.
    pub scenario_key: u64,
    pub layout_key: u64,
    pub ambient: f64,
    pub plate: [f64; 4],
    pub messages: Vec<String>,
    /// The enclosure the run solved (outside size, wall, installation), for
    /// the cooling selection.
    pub enclosure: Option<novo_thermal::Enclosure>,
    /// Heat of the wires in the ducts, W: part of what a cooling product carries.
    pub duct_loss_w: f64,
    /// What the heat of the wires in the ducts rests on (information, not a
    /// warning).
    pub wire_notes: Vec<String>,
}

pub(super) struct HeatState {
    pub on: bool,
    /// Show the difference map B minus A instead of the temperature.
    pub delta: bool,
    /// Wipe: A left of the split, B right of it.
    pub wipe: bool,
    /// Side by side: B on the plate, A on a copy of it to the right.
    pub side: bool,
    /// The view should fit both plates on the next frame.
    fit_wanted: bool,
    /// Where the wipe splits the plate, 0 to 1 of its width.
    pub split: f32,
    pub map: bool,
    pub contours: bool,
    pub airflow: bool,
    /// The Flow control: how the airflow is drawn and how much of it. `airflow`
    /// is on while the mode is not Off.
    pub flow: crate::app::heat::flow::FlowView,
    pub badges: bool,
    cache: Option<Cache>,
    /// Follows the cabinet while a result is shown: out of date marking and
    /// the automatic re-solve.
    pub(super) live: crate::app::heat::live::Live,
    /// Which machine copy the project given to `sync_live` is
    /// (`NovoApp::machine_generation`; 0 for the working project): a copy has
    /// revision numbers of its own.
    pub(super) machine: u64,
    /// Counts the snapshots, so each one gets its own cache key.
    snap_seq: u64,
    #[cfg(test)]
    test_solver: Option<Arc<dyn novo_cfd::Solver>>,
    /// `heat.simulate` was asked for; the Cabinet view starts the run on its
    /// next frame, when it has the project.
    requested: bool,
    pub(super) run: Option<Runner>,
    /// When Cancel was pressed on the run in flight. A worker that does not
    /// end within [`CANCEL_GRACE`] is let go: the controls come back at once
    /// and the worker ends by itself.
    cancel_at: Option<std::time::Instant>,
    /// [`CANCEL_GRACE`]; tests shorten it.
    cancel_grace: std::time::Duration,
    /// What the log last said about the run's stage, and when the level began (run seconds), for the heat log lines.
    log_phase: &'static str,
    log_level_from: f64,
    /// Levels of the current run that have finished: between two levels the label names the next one.
    levels_done: usize,
    /// Latest iteration report of the running level, with the residuals seen
    /// so far in this level for the sparkline.
    pub(super) progress: Option<Progress>,
    history: Vec<f64>,
    pub(super) solution: Option<Arc<Solution>>,
    /// The summary of the last result the project file kept, shown where a
    /// result would be until a new run brings one (see `heat_saved`).
    pub(super) saved: Option<crate::app::heat::saved::SavedHeat>,
    /// The id of the result whose summary was last handed to the project file.
    pub(super) saved_id: u64,
    /// Result kept as A for comparison.
    pub(super) kept: Option<Arc<Solution>>,
    /// The quick lumped model's air rise for the preview, by scenario key.
    pub(super) preview_air: crate::app::heat::preview_air::PreviewAir,
    pub(super) pending: Option<Meta>,
    runs: u64,
    /// The last run's outcome in words: failed, cancelled or the bridge's
    /// complaint.
    pub(super) notice: Option<String>,
    /// Quality level, turbulence model and vents of the next run.
    pub settings: HeatSettings,
    /// Target and product lists of the cooling selection.
    pub(super) cooling: crate::app::heat::cooling::CoolingSettings,
    /// The heat-up over time: frames and the slider over them.
    pub(super) time: crate::app::heat::time::TimeLine,
    /// The next run is a heat-up over time, not a steady state.
    transient_wanted: bool,
    /// The vent and fan sweep (`heat.cooling_advice`).
    pub(super) advice: crate::app::heat::sweep::CoolingAdvice,
    /// The search for a cooler layout of the rails (`heat.cooler_layout`).
    pub(super) layout: crate::app::heat::layout::LayoutSearch,
    /// Moves the 3D view's Cooler layout window asked for; the app applies
    /// them at the start of the next frame (it needs the project for edits).
    pub(super) layout_apply: Option<(novo_core::StructureId, Vec<novo_thermal::placement::Move>)>,
    /// The cooling what-if wizard (`heat.cooling_whatif`).
    pub(super) whatif: crate::app::heat::whatif::Wizard,
    /// A lesson step points at this button: scroll it into view once drawn.
    pub(in crate::app) reveal: Option<&'static str>,
    /// Commands the panel asks the app to run (the panel has no file access).
    pub(super) app_commands: Vec<&'static str>,
    /// Commands a button of this pane just ran by itself, for the shell to report to a lesson.
    pub(super) ran: Vec<&'static str>,
}

/// See [`HeatState::no_data`].
fn no_loss_data(cache: &Cache, input: &Input) -> bool {
    matches!(cache.source, Source::Synthetic)
        && !input.items.iter().any(|i| i.loss_known && i.loss_w > 0.0)
}

/// How long a cancelled run may take to end before the Heat view lets go of it.
const CANCEL_GRACE: std::time::Duration = std::time::Duration::from_secs(3);

/// Where a cached picture came from.
enum Source {
    /// The synthetic model of the part losses.
    Synthetic,
    /// A solver result: per device reading, fidelity and the honesty text.
    Solved(Arc<Solution>),
}

struct Cache {
    key: u64,
    ambient: f64,
    /// Plate size, mm.
    size: (f64, f64),
    source: Source,
    smooth: Scalar,
    range: Range,
    contours: Vec<(Contour, bool)>,
    peaks: Vec<(Peak, String)>,
    /// B minus A when a result is kept and a different one is shown.
    diff: Option<Diff>,
    mean: f32,
    streams: Vec<Streamline>,
    /// The in-plane air speed, m/s, and the top of the speed scale for it.
    speed: Scalar,
    speed_top: f32,
    /// The in-plane velocity the arrows sample.
    velocity: Vector,
    /// The preview's estimate for each device (at its centre), by device id;
    /// empty for a solver result.
    preview: std::collections::HashMap<u64, f64>,
}

impl HeatState {
    /// Tells the heat results whether the option choice leaves devices out.
    pub(super) fn set_left_out(&mut self, on: bool) {
        self.cooling.left_out = on;
        self.advice.left_out = on;
        self.layout.left_out = on;
    }

    /// Tells the cooling selection which enclosure the cabinet has chosen.
    pub(super) fn set_spec(&mut self, spec: Option<novo_layout::spec::EnclosureSpec>) {
        self.cooling.set_spec(spec);
    }

    pub(super) fn new() -> HeatState {
        HeatState {
            on: false,
            delta: false,
            wipe: false,
            side: false,
            fit_wanted: false,
            split: 0.5,
            kept: None,
            preview_air: Default::default(),
            map: true,
            contours: true,
            airflow: false,
            flow: crate::app::heat::flow::FlowView::default(),
            badges: true,
            cache: None,
            requested: false,
            run: None,
            cancel_at: None,
            cancel_grace: CANCEL_GRACE,
            log_phase: "",
            log_level_from: 0.0,
            levels_done: 0,
            progress: None,
            history: Vec::new(),
            solution: None,
            saved: None,
            saved_id: 0,
            pending: None,
            runs: 0,
            live: crate::app::heat::live::Live::default(),
            machine: 0,
            snap_seq: 0,
            #[cfg(test)]
            test_solver: None,
            notice: None,
            settings: HeatSettings::default(),
            cooling: crate::app::heat::cooling::CoolingSettings::default(),
            time: crate::app::heat::time::TimeLine::new(),
            transient_wanted: false,
            advice: Default::default(),
            layout: Default::default(),
            layout_apply: None,
            whatif: Default::default(),
            reveal: None,
            app_commands: Vec::new(),
            ran: Vec::new(),
        }
    }

    /// The difference map to draw, when Δ is on and there is one.
    fn delta_diff<'a>(&self, cache: &'a Cache) -> Option<&'a Diff> {
        if self.delta && !self.side {
            cache.diff.as_ref()
        } else {
            None
        }
    }

    /// The pair to show side by side, when Side is on and there is one.
    fn side_diff<'a>(&self, cache: &'a Cache) -> Option<&'a Diff> {
        if self.side { cache.diff.as_ref() } else { None }
    }

    /// True once after Side was switched on or off: fit the view to what
    /// is shown.
    pub(super) fn take_fit(&mut self) -> bool {
        std::mem::take(&mut self.fit_wanted)
    }

    /// Width of what the Heat view draws, in plate widths (2 with Side).
    pub(super) fn extent_mm(&self, plate_w: f64) -> f64 {
        if self.side {
            plate_w * 2.0 + SIDE_GAP_MM
        } else {
            plate_w
        }
    }

    /// The pair to wipe between, when Wipe is on and there is one.
    fn wipe_diff<'a>(&self, cache: &'a Cache) -> Option<&'a Diff> {
        if self.wipe && !self.delta && !self.side {
            cache.diff.as_ref()
        } else {
            None
        }
    }

    /// Keeps the shown result as A, to compare the next run against.
    pub(super) fn keep(&mut self) {
        self.kept = self.solution.clone();
        self.delta = false;
        self.wipe = false;
        self.set_side(false);
    }

    fn set_side(&mut self, on: bool) {
        if self.side != on {
            self.side = on;
            self.fit_wanted = true;
        }
    }

    /// A different project was opened: a result, a kept comparison, a run in flight and the
    /// heat-up frames belong to the old cabinet. Left in place they are drawn over the new
    /// cabinet's plate (a result of the previous lesson's transformer shows as a hot spot where
    /// the new project has no device), so the picture starts from the preview again. What the
    /// person chose to see (map, contours, airflow, badges, quality) stays.
    pub(super) fn forget_results(&mut self) {
        self.cancel();
        self.run = None;
        // The run it was told to stop is gone: a run started later is not "stopping".
        self.cancel_at = None;
        self.pending = None;
        self.solution = None;
        self.clear_kept();
        self.progress = None;
        self.history.clear();
        self.notice = None;
        self.requested = false;
        self.transient_wanted = false;
        let minutes = self.time.minutes;
        self.time = crate::app::heat::time::TimeLine::new();
        self.time.minutes = minutes;
        self.live = crate::app::heat::live::Live::default();
        self.cache = None;
        self.layout.close();
    }

    pub(super) fn clear_kept(&mut self) {
        self.kept = None;
        self.delta = false;
        self.wipe = false;
        self.set_side(false);
    }

    /// The result the picture draws from.
    pub(super) fn solution(&self) -> Option<Arc<Solution>> {
        self.solution.clone()
    }

    pub(super) fn kept(&self) -> Option<Arc<Solution>> {
        self.kept.clone()
    }

    pub(super) fn running(&self) -> bool {
        self.run.is_some() || self.time.running()
    }

    /// `heat.simulate`: show the Heat view and start a run on the next frame.
    pub(super) fn request_run(&mut self) {
        self.on = true;
        self.requested = true;
    }

    /// "Heat-up": show the Heat view and start a run over time on the next
    /// frame.
    pub(super) fn request_transient(&mut self) {
        self.request_run();
        self.transient_wanted = true;
    }

    /// True once per request; the caller then calls [`HeatState::start`].
    pub(super) fn take_request(&mut self) -> bool {
        std::mem::take(&mut self.requested)
    }

    /// Starts a run unless one is going. The model can change while it
    /// runs; the result is then marked out of date.
    pub(super) fn start(&mut self, scenario: novo_thermal::Scenario, meta: Meta) {
        self.start_to(scenario, meta, self.settings.top);
    }

    /// [`HeatState::start`] with the highest level to go up to.
    pub(super) fn start_to(
        &mut self,
        scenario: novo_thermal::Scenario,
        meta: Meta,
        top: novo_cfd::Fidelity,
    ) {
        if self.running() {
            self.transient_wanted = false;
            return;
        }
        self.notice = None;
        if std::mem::take(&mut self.transient_wanted) {
            let spec = crate::app::heat::time::spec_for_minutes(f64::from(self.time.minutes));
            self.time.start(
                crate::app::heat::time::default_solver(),
                scenario,
                spec,
                meta,
            );
            return;
        }
        self.time.clear();
        self.live.clear_superseded();
        self.runs += 1;
        self.pending = Some(meta);
        #[cfg(test)]
        let solver = self
            .test_solver
            .clone()
            .unwrap_or_else(|| self.settings.solver());
        #[cfg(not(test))]
        let solver = self.settings.solver();
        log::info!(
            "Heat: run {} started up to {top:?} on {} worker threads (of {} logical); enclosure {:.0} x {:.0} x {:.0} mm, {} devices, {} openings",
            self.runs,
            novo_cfd::sched::default_threads(),
            std::thread::available_parallelism().map_or(1, |n| n.get()),
            scenario.enclosure.width_mm,
            scenario.enclosure.height_mm,
            scenario.enclosure.depth_mm,
            scenario.devices.len(),
            scenario.vents.len() + scenario.fans.len(),
        );
        self.run = Some(Runner::start(solver, scenario, top));
        self.cancel_at = None;
        self.progress = None;
        self.history.clear();
        self.log_phase = "";
        self.log_level_from = 0.0;
        self.levels_done = 0;
    }

    #[cfg(test)]
    pub(super) fn set_solver_for_test(&mut self, s: Arc<dyn novo_cfd::Solver>) {
        self.test_solver = Some(s);
    }

    /// Why a run could not start, shown next to the Simulate button.
    pub(super) fn fail(&mut self, text: String) {
        self.notice = Some(text);
    }

    /// The picture would be built on no loss data at all: no device with a
    /// known loss and no solver result. It then draws no field, no contours,
    /// no badges and no hot spots, only the layout and a line saying why.
    fn no_data(&self, cache: &Cache, input: &Input) -> bool {
        no_loss_data(cache, input)
    }

    /// The run could not start and nothing was solved, so the picture is the
    /// preview: its numbers would pass for a result.
    fn preview_cannot_simulate(&self, cache: &Cache) -> bool {
        !matches!(cache.source, Source::Solved(_))
            && self
                .notice
                .as_deref()
                .is_some_and(|n| n.starts_with("Cannot simulate"))
    }

    /// The cabinet can be simulated now: drops a "Cannot simulate" line left
    /// from before it was sized.
    pub(super) fn clear_cannot_simulate(&mut self) {
        if self
            .notice
            .as_deref()
            .is_some_and(|n| n.starts_with("Cannot simulate"))
        {
            self.notice = None;
        }
    }

    /// Stops the run and keeps the latest result, labelled not converged.
    pub(super) fn cancel(&mut self) {
        if let Some(r) = &self.run {
            if self.cancel_at.is_none() {
                log::info!("Heat: cancel asked after {:.1} s", r.elapsed_s());
            }
            r.cancel();
            self.cancel_at.get_or_insert_with(std::time::Instant::now);
        }
        self.time.cancel();
    }

    /// Cancel was pressed and the run is still ending.
    pub(super) fn stopping(&self) -> bool {
        self.run.is_some() && self.cancel_at.is_some()
    }

    /// The notice after Cancel: with an earlier result on screen it is the one
    /// that stays; without one there is nothing to show and it says so.
    fn stopped_notice(&self) -> String {
        if self.solution.is_some() {
            "Stopped: the last result is not converged".into()
        } else {
            "Stopped: no result yet".into()
        }
    }

    /// A run ended: its notice, and a failed run leaves no numbers behind
    /// (the last snapshot of a diverged solve holds absurd values).
    pub(super) fn finished(&mut self, outcome: Outcome) {
        log::info!(
            "Heat: run {} ended after {:.1} s: {}",
            self.runs,
            self.run.as_ref().map_or(0.0, Runner::elapsed_s),
            match &outcome {
                Outcome::Completed => "completed".to_owned(),
                Outcome::Cancelled => "cancelled".to_owned(),
                Outcome::Failed(e) => format!("failed ({e})"),
            }
        );
        if matches!(outcome, Outcome::Failed(_)) {
            self.solution = None;
        }
        self.notice = match outcome {
            Outcome::Completed => None,
            // A run replaced by one for the edited cabinet is not worth a warning.
            Outcome::Cancelled if self.live.take_superseded() => None,
            Outcome::Cancelled => Some(self.stopped_notice()),
            Outcome::Failed(e) => Some(format!("The simulation failed: {e}")),
        };
    }

    /// Takes in what the worker has published. Called every frame.
    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        self.poll_time(ctx);
        let Some(run) = self.run.as_mut() else {
            return;
        };
        let mut done = false;
        let elapsed = run.elapsed_s();
        let phase = run.phase();
        if phase != self.log_phase {
            self.log_phase = phase;
            log::info!("Heat: stage \"{phase}\" at {elapsed:.1} s");
        }
        for e in run.poll() {
            match e {
                Event::Snapshot(snapshot) => {
                    if let Some(m) = &self.pending {
                        self.snap_seq += 1;
                        self.solution = Some(Arc::new(Solution {
                            snapshot,
                            id: self.snap_seq,
                            scenario_key: m.scenario_key,
                            layout_key: m.layout_key,
                            ambient: m.ambient,
                            plate: m.plate,
                            messages: m.messages.clone(),
                            enclosure: m.enclosure.clone(),
                            duct_loss_w: m.duct_loss_w,
                            wire_notes: m.wire_notes.clone(),
                            heat_up_frame: false,
                        }));
                    }
                }
                Event::Progress(p) => {
                    if self
                        .progress
                        .as_ref()
                        .is_some_and(|q| q.fidelity != p.fidelity)
                    {
                        self.history.clear();
                    }
                    crate::app::heat::progress::push(&mut self.history, &p);
                    self.progress = Some(p);
                }
                Event::LevelDone => {
                    log::info!(
                        "Heat: level done after {:.1} s{}",
                        elapsed,
                        self.progress.as_ref().map_or_else(String::new, |p| format!(
                            ": {:?}, {} iterations in {:.1} s ({:.1} per s), residual {:.1e}, converged {}",
                            p.fidelity,
                            p.iteration,
                            elapsed - self.log_level_from,
                            p.iteration as f64 / (elapsed - self.log_level_from).max(1e-3),
                            p.residuals.max(),
                            p.converged
                        ))
                    );
                    self.log_level_from = elapsed;
                    // The next level meshes and builds its model before it reports
                    // an iteration: say so instead of showing the finished level
                    // at its last percentage.
                    self.progress = None;
                    self.levels_done += 1;
                    self.history.clear();
                }
                Event::Lost => {
                    done = true;
                    self.notice = Some("The simulation stopped unexpectedly".into());
                }
                Event::Finished(outcome) => {
                    done = true;
                    self.finished(outcome);
                }
            }
        }
        if !done
            && self
                .cancel_at
                .is_some_and(|t| t.elapsed() >= self.cancel_grace)
        {
            // The worker is deep in a step that does not look at the cancel
            // flag: let it go (dropping the run cancels it once more) so the
            // person is not left with a Cancel that does nothing.
            done = true;
            log::warn!(
                "Heat: the worker did not stop within {:?} of Cancel; let go after {:.1} s",
                self.cancel_grace,
                elapsed
            );
            self.notice = Some(self.stopped_notice());
        }
        if done {
            self.run = None;
            self.cancel_at = None;
            self.pending = None;
            self.progress = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Takes in the frames of a heat-up and steps the playback.
    fn poll_time(&mut self, ctx: &egui::Context) {
        use crate::app::heat::time::Event as T;
        for e in self.time.poll() {
            match e {
                T::Frame(f) => {
                    let Some(m) = self.time.meta().cloned() else {
                        continue;
                    };
                    self.snap_seq += 1;
                    let solution = Arc::new(Solution {
                        snapshot: f.snapshot,
                        id: self.snap_seq,
                        scenario_key: m.scenario_key,
                        layout_key: m.layout_key,
                        ambient: m.ambient,
                        plate: m.plate,
                        messages: m.messages,
                        enclosure: m.enclosure,
                        duct_loss_w: m.duct_loss_w,
                        wire_notes: m.wire_notes,
                        heat_up_frame: true,
                    });
                    self.time.push(f.time_s, f.load_factor, solution);
                }
                T::Finished(result) => {
                    self.notice = match &result {
                        Ok(_) => None,
                        Err(CfdError::Cancelled) => {
                            Some("Stopped: the heat-up ends where it was cancelled".into())
                        }
                        Err(e) => Some(format!("The heat-up failed: {e}")),
                    };
                    self.time.finish(result.ok());
                }
                T::Lost => {
                    self.notice = Some("The heat-up stopped unexpectedly".into());
                    self.time.finish(None);
                }
            }
        }
        self.time.tick(ctx.input(|i| i.time));
        if let Some(sol) = self.time.take_selection() {
            self.solution = Some(sol);
        }
        if self.time.running() || self.time.playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// `heat.toggle`, `heat.airflow` and `heat.contours`: the layer commands
    /// switch the Heat view on when they show something.
    pub(super) fn command(&mut self, id: &str) {
        match id {
            "heat.toggle" => self.on = !self.on,
            "heat.simulate" => self.request_run(),
            "heat.cooling_advice" => self.advice.request(),
            "heat.cooling_whatif" => {
                self.advice.close();
                self.whatif.request();
            }
            "heat.cooler_layout" => {
                self.on = true;
                self.layout.request();
            }
            "heat.airflow" => {
                let mode = if self.on && self.airflow {
                    FlowMode::Off
                } else {
                    FlowMode::Streamlines
                };
                self.set_flow_mode(mode);
                self.on |= self.airflow;
            }
            "heat.contours" => {
                self.contours = !(self.on && self.contours);
                self.on |= self.contours;
            }
            _ => {}
        }
    }

    /// Sets the Flow mode and the `airflow` switch that follows it.
    pub(super) fn set_flow_mode(&mut self, mode: FlowMode) {
        self.flow.mode = mode;
        self.airflow = mode != FlowMode::Off;
    }

    /// The map is drawn under the canvas, which then must not paint its own
    /// background. A speed map is a map: it is drawn even with Map off.
    pub(super) fn under_canvas(&self) -> bool {
        self.on && (self.map || self.flow.mode == FlowMode::SpeedMap)
    }

    fn refresh(&mut self, input: &Input, dragging: bool) -> bool {
        // A device being dragged changes the layout every frame: keep the
        // last field until it lands.
        let stale = self.cache.as_ref().is_none_or(|c| c.key != key(input));
        if stale && (!dragging || self.cache.is_none()) {
            self.cache = Some(build(input));
        }
        self.cache.is_some()
    }
}

/// Hash of the layout and loads: what a result is valid for.
pub(super) fn layout_key(input: &Input) -> u64 {
    let mut h = DefaultHasher::new();
    (
        input.plate.0.to_bits(),
        input.plate.1.to_bits(),
        input.ambient.to_bits(),
    )
        .hash(&mut h);
    for i in &input.items {
        (
            i.id,
            i.x.to_bits(),
            i.y.to_bits(),
            i.w.to_bits(),
            i.h.to_bits(),
            i.loss_w.to_bits(),
            i.loss_known,
            i.loss_estimated,
            i.loss_unconfirmed,
        )
            .hash(&mut h);
    }
    h.finish()
}

/// Cache key: the layout and which result is drawn.
fn key(input: &Input) -> u64 {
    let mut h = DefaultHasher::new();
    (
        layout_key(input),
        input.solution.as_ref().map(|s| s.id),
        input.kept.as_ref().map(|s| s.id),
        input.air_rise_k.map(f64::to_bits),
    )
        .hash(&mut h);
    h.finish()
}

fn build(input: &Input) -> Cache {
    if let Some(sol) = &input.solution
        && let Some(cache) = build_solved(input, sol)
    {
        return cache;
    }
    let scene = SynthScene {
        width: input.plate.0,
        height: input.plate.1,
        ambient: input.ambient,
        air_rise_k: input.air_rise_k,
        devices: input
            .items
            .iter()
            .map(|i| SynthDevice {
                id: i.id,
                x: i.x,
                y: i.y,
                w: i.w,
                h: i.h,
                // A device with no loss data makes no heat here: its planning
                // figure is not data, and a picture built on it reads as one.
                loss_w: if i.loss_known { i.loss_w } else { 0.0 },
            })
            .collect(),
    };
    let smooth = scene.temperature_field(CELL_MM).filled();
    let velocity: Vector = scene.velocity_field(CELL_MM);
    let mut cache = assemble(
        input,
        smooth,
        velocity,
        input.ambient,
        &|x, y| scene.solid(x, y),
        Source::Synthetic,
    );
    // The map under a device is filled in from the air around it; the device's own reading
    // comes from the model at its centre, so a hot neighbour does not lend it its temperature.
    cache.preview = scene
        .devices
        .iter()
        .map(|d| (d.id, scene.temperature(d.x + d.w / 2.0, d.y + d.h / 2.0)))
        .collect();
    cache
}

/// The picture of a solver result: the slice at the device front plane over
/// the plate. `None` when the snapshot cannot be sliced.
fn build_solved(input: &Input, sol: &Arc<Solution>) -> Option<Cache> {
    let [x, y, w, h] = sol.plate;
    let window = Window { u0: x, v0: y, w, h };
    let slice = cfd::as_2d(&sol.snapshot, window, CELL_MM)?;
    let smooth = slice.temperature.clone();
    let flow = slice.flow.clone();
    let diff = input
        .kept
        .as_ref()
        .filter(|a| a.id != sol.id)
        .and_then(|a| crate::app::heat::compare::diff(a, sol, &smooth, CELL_MM));
    let mut cache = assemble(
        input,
        smooth,
        flow,
        sol.ambient,
        &|px, py| slice.is_solid(px + x, py + y),
        Source::Solved(sol.clone()),
    );
    cache.diff = diff;
    Some(cache)
}

/// Range, contours, hot spots and streamlines of a temperature and flow
/// field; the same for the synthetic model and a solver result.
fn assemble(
    input: &Input,
    smooth: Scalar,
    velocity: Vector,
    ambient: f64,
    solid: &dyn Fn(f64, f64) -> bool,
    source: Source,
) -> Cache {
    let (_, hottest) = smooth.extent().unwrap_or((35.0, 45.0));
    let range = range::map_range(ambient, f64::from(hottest), None);
    let levels = range::contour_levels(range, 8);
    let mut contours = Vec::new();
    for (level, lab) in levels {
        for c in contour::contours_at(&smooth, level as f32) {
            contours.push((c, lab));
        }
    }
    let mean = smooth.values.iter().sum::<f32>() / smooth.values.len().max(1) as f32;
    // One card per device: a big hot device makes several peaks on its own body.
    let mut peaks: Vec<(Peak, String)> = Vec::new();
    for p in hotspot::peaks(&smooth, 6, 60.0, 2.0) {
        let tag = input
            .items
            .iter()
            .min_by(|a, b| distance(a, &p).total_cmp(&distance(b, &p)))
            .map(|i| i.tag.clone())
            .unwrap_or_default();
        if tag.is_empty() || !peaks.iter().any(|(_, t)| *t == tag) {
            peaks.push((p, tag));
        }
    }
    peaks.truncate(3);
    let mut seeds: Vec<(f64, f64)> = Vec::new();
    let (w, h) = input.plate;
    seeds.extend((0..6).map(|i| (2.0, h - 20.0 - i as f64 * 30.0)));
    seeds.extend((0..8).map(|i| (40.0 + i as f64 * w / 8.0, h - 2.0)));
    for d in &input.items {
        if d.loss_w > 20.0 {
            seeds.extend([0.2, 0.5, 0.8].map(|f| (d.x + d.w * f, d.y - 3.0)));
        }
    }
    let streams = streamline::evenly_spaced(&velocity, &seeds, Spacing::default(), solid);
    let speed = Scalar {
        grid: velocity.grid,
        values: velocity
            .vx
            .iter()
            .zip(&velocity.vy)
            .map(|(x, y)| x.hypot(*y))
            .collect(),
    };
    let speed_top = crate::app::heat::flow::speed_scale_of(&speed.values);
    Cache {
        speed,
        speed_top,
        velocity,
        key: key(input),
        ambient,
        size: input.plate,
        source,
        smooth,
        mean,
        range,
        contours,
        peaks,
        diff: None,
        streams,
        preview: std::collections::HashMap::new(),
    }
}

/// Distance from a peak to a device rectangle, mm (0 inside).
fn distance(i: &Item, p: &Peak) -> f64 {
    let dx = (i.x - p.x).max(0.0).max(p.x - (i.x + i.w));
    let dy = (i.y - p.y).max(0.0).max(p.y - (i.y + i.h));
    dx.hypot(dy)
}

/// `c` with its opacity set to `alpha` (0 to 1).
fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    rgb([r, g, b], alpha)
}

fn rgb(c: [u8; 3], alpha: f32) -> Color32 {
    // ui-lint: allow colour-literal (a colour computed from the heat ramp or a result value)
    Color32::from_rgba_unmultiplied(
        c[0],
        c[1],
        c[2],
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// The Heat toggle of the Cabinet bar (View group).
pub(super) fn toggle(ui: &mut egui::Ui, state: &mut HeatState) -> egui::Response {
    state.poll(ui.ctx());
    let r = ui
        .add(egui::Button::new(format!("{}  Heat", icons::FLAME)).selected(state.on))
        .on_hover_text(super::tips::hover(
            ui.ctx(),
            "Show how heat spreads over the plate",
            "heat.toggle",
        ));
    if r.clicked() {
        state.on = !state.on;
    }
    r
}

/// The Display section: what the canvas draws (map, contours, flow lines,
/// badges). The same chips in the Cabinet strip and the Heat panel.
pub(in crate::app) fn display_controls(ui: &mut egui::Ui, state: &mut HeatState) {
    let chip = |ui: &mut egui::Ui, on: &mut bool, label: &str| {
        let r = novo_theme::widgets::filter_toggle(ui, label, *on);
        if r.clicked() {
            *on = !*on;
        }
        r.rect
    };
    let mut chips = chip(ui, &mut state.map, "Map");
    chips = chips.union(chip(ui, &mut state.contours, "Contours"));
    let mut flow = state.flow;
    let control = ui.scope(|ui| crate::app::heat::flow::control(ui, "Flow", &mut flow, true));
    if control.inner {
        state.flow.strength = flow.strength;
        state.set_flow_mode(flow.mode);
    }
    chips = chips.union(control.response.rect);
    chips = chips.union(chip(ui, &mut state.badges, "Badges"));
    // The Colours choice is a compound widget and does not wrap: on a new row when the rest of
    // this one is too short (it was cut at the right edge of the docked pane at 1920).
    if ui.max_rect().right() - ui.cursor().left() < 250.0 {
        ui.end_row();
    }
    chips = chips.union(colours_control(ui));
    super::cabinet::bar::note_rect_in(ui, "heat.chips", "Heat chips", chips, false);
}

/// The Colours choice: the map the temperature and air speed scales are
/// painted with. Per user (`Settings::heat_colours`); the numbers never change.
pub(crate) fn colours_control(ui: &mut egui::Ui) -> egui::Rect {
    let scope = ui.scope(|ui| {
        ui.label("Colours");
        let labels: Vec<&str> = heat::HeatMap::ALL.iter().map(|m| m.label()).collect();
        let mut index = heat::HeatMap::ALL
            .iter()
            .position(|m| *m == heat::map())
            .unwrap_or(0);
        let (changed, rects) = novo_theme::widgets::segmented_with_rects(ui, &mut index, &labels);
        for (rect, _) in &rects {
            ui.interact(*rect, ui.id().with("heat_colours_tip"), egui::Sense::hover())
                .on_hover_text(
                    "Colours of the temperature and air speed scales; only the painting changes, never a number",
                );
        }
        if changed {
            heat::set_map(heat::HeatMap::ALL[index]);
        }
    });
    scope.response.rect
}

/// Keep as A, the Δ chip and Clear A.
fn compare_controls(ui: &mut egui::Ui, state: &mut HeatState) {
    let Some(shown) = state.solution.as_ref().map(|s| s.id) else {
        return;
    };
    match state.kept.as_ref().map(|a| a.id) {
        None => {
            if ui
                .button("Keep as A")
                .on_hover_text("Keep this result, change the cabinet, run again and compare")
                .clicked()
            {
                state.keep();
            }
        }
        Some(a) => {
            if a != shown
                && ui
                    .selectable_label(state.delta, "Δ B − A")
                    .on_hover_text("Show how the new result differs from the kept one")
                    .clicked()
            {
                state.delta = !state.delta;
                state.wipe = false;
                state.set_side(false);
            }
            if a != shown
                && ui
                    .selectable_label(state.wipe, "Wipe A | B")
                    .on_hover_text("Drag the split: A on the left, B on the right")
                    .clicked()
            {
                state.wipe = !state.wipe;
                state.delta = false;
                state.set_side(false);
            }
            if a != shown
                && ui
                    .selectable_label(state.side, "Side")
                    .on_hover_text("Two plates next to each other, same pan and zoom")
                    .clicked()
            {
                let on = !state.side;
                state.set_side(on);
                state.delta = false;
                state.wipe = false;
            }
            if ui
                .button("Clear A")
                .on_hover_text("Forget the kept result")
                .clicked()
            {
                state.clear_kept();
            }
        }
    }
}

/// "Heat balance 0.8 % off" for a converged result: how far heat in and heat
/// out are apart. Empty when there is no balance to report.
pub(super) fn balance_line(snap: &novo_cfd::CfdSnapshot) -> Option<String> {
    let p = &snap.progress;
    if !p.converged || !p.energy_balance_rel.is_finite() {
        return None;
    }
    Some(format!(
        "Heat balance {:.1} % off",
        100.0 * p.energy_balance_rel.abs()
    ))
}

/// Fidelity as the header and legend say it: a result that has not been
/// checked against benchmarks is a preview, never just "converged".
/// The accuracy headline without the level's name, which the status line
/// above it already shows ("Coarse 3D" and "Coarse grid:" are the same level).
fn without_level_name(headline: &str, label: &str) -> String {
    let rest = headline
        .strip_prefix(label)
        .unwrap_or(headline)
        .trim_start();
    let rest = match rest.split_once(':') {
        Some((name, tail)) if name.ends_with(" grid") && name.split(' ').count() <= 3 => {
            tail.trim_start()
        }
        _ => rest,
    };
    let mut chars = rest.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// What a run says when no device in it gives off heat.
pub(super) const NOTHING_TO_HEAT: &str = "Nothing to heat: no device gives off heat.";

/// True when the result has no device that loses power, so there is no heat
/// balance to be off by.
pub(super) fn nothing_to_heat(snap: &novo_cfd::CfdSnapshot) -> bool {
    snap.devices.iter().all(|d| d.loss_w <= 0.0)
}

pub(super) fn status_label(p: &novo_cfd::Progress, validated: bool) -> String {
    let state = if !validated {
        "not validated"
    } else if p.converged {
        "converged"
    } else {
        "not converged"
    };
    format!("{} · {state}", p.fidelity.label())
}

/// Total loss of the devices that have a figure, the number that have one,
/// and how many have none. The total is never negative zero (the sum of no
/// terms is -0.0 in Rust and would print as "-0 W").
fn totals(input: &Input) -> (f64, usize, usize) {
    let known = input.items.iter().filter(|i| i.loss_known);
    let (total, n) = known.fold((0.0_f64, 0), |(t, n), i| (t + i.loss_w, n + 1));
    (
        total + 0.0,
        n,
        input.items.iter().filter(|i| !i.loss_known).count(),
    )
}

/// Tells a first-time user that some loss figures are planning estimates, so
/// the temperatures follow from them and are not maker-verified. `None` when
/// every known loss is a maker or typed value.
/// The enclosure source line and the estimate sentence of the bridge
/// (`BridgeReport::messages_with_enclosure`): caveats, so they sit behind
/// the panel's "?" and not as orange lines.
pub(super) fn is_enclosure_line(m: &str) -> bool {
    m.starts_with("Enclosure ") || m == novo_layout::spec::ESTIMATE_NOTICE
}

fn estimate_note(input: &Input) -> Option<String> {
    let known = input.items.iter().filter(|i| i.loss_known).count();
    let count = |f: fn(&Item) -> bool| input.items.iter().filter(|i| i.loss_known && f(i)).count();
    let (estimated, unconfirmed) = (count(|i| i.loss_estimated), count(|i| i.loss_unconfirmed));
    let mut notes = Vec::new();
    if estimated > 0 {
        notes.push(format!(
            "{estimated} of {known} loss figures are planning estimates; \
             check them against maker data."
        ));
    }
    if unconfirmed > 0 {
        notes.push(format!(
            "{unconfirmed} of {known} loss figures are not confirmed: no second \
             reader has checked them."
        ));
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

/// Which of the run controls a caller wants: the Heat panel keeps the bar
/// (Simulate, Cancel, progress, Auto) with Run and puts the actions on a
/// result (advice, what-if, heat-up, compare, ParaView) in Result.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::app) enum Part {
    Bar,
    Extras,
}

/// The run bar of the Heat panel.
pub(in crate::app) fn run_bar(ui: &mut egui::Ui, state: &mut HeatState) {
    controls_part(ui, state, false, Part::Bar);
}

/// The actions on a result, for the Result section.
pub(in crate::app) fn result_actions(ui: &mut egui::Ui, state: &mut HeatState) {
    controls_part(ui, state, false, Part::Extras);
}

/// A docked Heat window (cooling advice, cooler layout) that has just opened unfolds, and the
/// other panes of its stack fold up, as the fold arrow does: a pane left folded at the bottom
/// of the stack hides the buttons the result asks the person to press.
pub(super) fn unfold_when_opened(ctx: &egui::Context, title: &'static str) {
    // A dialog docks under the name `window:<title>`.
    let dock = format!("window:{title}");
    let name = dock.as_str();
    let seen = egui::Id::new(("heat_window_seen", name));
    let pending = egui::Id::new(("heat_window_unfold", name));
    let now = ctx.cumulative_frame_nr();
    let last: Option<u64> = ctx.data(|d| d.get_temp(seen));
    ctx.data_mut(|d| d.insert_temp(seen, now));
    if last.is_none_or(|l| now.saturating_sub(l) > 3) {
        ctx.data_mut(|d| d.insert_temp(pending, true));
    }
    if ctx.data(|d| d.get_temp::<bool>(pending)).unwrap_or(false)
        && super::panel_dock::slot_of(ctx, name).is_some()
    {
        ctx.data_mut(|d| d.remove::<bool>(pending));
        super::panel_dock::open_exclusive(ctx, name);
    }
}

/// Scrolls a button a lesson points at into view, once, so the ring and the
/// replayed click do not land on a control the panel's scroll area clips.
fn reveal_when_pointed(
    state: &mut HeatState,
    ui: &egui::Ui,
    id: &'static str,
    response: &egui::Response,
) {
    if state.reveal != Some(id) {
        return;
    }
    // The panel's layout keeps changing for a while (a result lands, sections
    // fold and animate), so one scroll lands a row off. Keep bringing the
    // button into view until it has stayed fully visible for a while, and give
    // up after a few hundred frames so it never fights the person's scrolling.
    let ctx = &response.ctx;
    let key = egui::Id::new(("heat_reveal", id));
    let (stable, tries): (u32, u32) = ctx.data(|d| d.get_temp(key)).unwrap_or((0, 0));
    let visible = ui.clip_rect().contains_rect(response.rect);
    let stable = if visible { stable + 1 } else { 0 };
    if stable >= 30 || tries >= 600 {
        state.reveal = None;
        ctx.data_mut(|d| d.remove::<(u32, u32)>(key));
        return;
    }
    ctx.data_mut(|d| d.insert_temp(key, (stable, tries + 1)));
    if !visible {
        response.scroll_to_me(Some(egui::Align::Center));
    }
    ctx.request_repaint();
}

fn controls_part(ui: &mut egui::Ui, state: &mut HeatState, chip: bool, part: Part) {
    let bar = part != Part::Extras;
    let extras = part != Part::Bar;
    if state.time.running() {
        if !bar {
            return;
        }
        if ui
            .button("Cancel")
            .on_hover_text("Stop the heat-up and keep the frames so far")
            .clicked()
        {
            state.cancel();
        }
        ui.add(
            egui::ProgressBar::new(state.time.progress())
                .desired_width(150.0)
                .text(
                    egui::RichText::new(format!(
                        "Heat-up · {} frames · {:.0} s",
                        state.time.frames.len(),
                        state.time.elapsed_s()
                    ))
                    .small(),
                ),
        );
    } else if state.running() {
        if !bar {
            return;
        }
        let stopping = state.stopping();
        if ui
            .add_enabled(
                state.can_cancel(),
                egui::Button::new(if stopping { "Stopping…" } else { "Cancel" }),
            )
            .on_hover_text("Stop the simulation and keep the latest result")
            .clicked()
        {
            state.cancel_by_user();
        }
        let secs = state.run.as_ref().map_or(0.0, Runner::elapsed_s);
        let levels = state
            .run
            .as_ref()
            .map(|r| r.levels.as_slice())
            .unwrap_or(&[]);
        match &state.progress {
            Some(p) => {
                let frac = crate::app::heat::progress::fraction(levels, p);
                // The level, iteration and time sit beside the bar: inside it
                // they were cut off at the bar's end.
                // A residual that has not started to fall reads 0 %; the bar
                // moves instead of claiming nothing has happened.
                // No text in the animated bar: the spinner dot sat on its first letter.
                let bar = egui::ProgressBar::new(frac).desired_width(80.0);
                ui.add(if frac < 0.01 {
                    bar.animate(true)
                } else {
                    bar.show_percentage()
                });
                // The panel's status line above already says level, iteration and seconds.
                if chip {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(crate::app::heat::progress::label(p, secs)).small(),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    )
                    .on_hover_text("Level, iteration (it) and seconds since the run started");
                }
                crate::app::heat::progress::sparkline(ui, &state.history);
            }
            None => {
                // Meshing and building the flow model take a while before the
                // first iteration reports: say so, and keep the bar moving.
                ui.add(
                    egui::ProgressBar::new(0.0)
                        .desired_width(80.0)
                        .animate(true),
                );
                ui.label(
                    egui::RichText::new(state.waiting_label(secs))
                        .small()
                        .color(crate::theme::ui_palette().text_secondary),
                );
            }
        }
    } else {
        if bar {
            let simulate = ui
                .button("Simulate")
                .on_hover_text("Simulate the heat and airflow of this cabinet");
            super::cabinet::bar::note_ctx(ui.ctx(), "heat.simulate", "Simulate heat", &simulate);
            reveal_when_pointed(state, ui, "heat.simulate", &simulate);
            if simulate.clicked() {
                state.request_run();
            }
        }
        if extras {
            let advice = ui
            .add_enabled(!state.advice.running(), egui::Button::new("Cooling advice"))
            .on_hover_text(
                "Try where a pair of vents or fans goes and how big, and show the best few with before and after temperatures",
            );
            super::cabinet::bar::note_ctx(
                ui.ctx(),
                "heat.cooling_advice",
                "Cooling advice button",
                &advice,
            );
            reveal_when_pointed(state, ui, "heat.cooling_advice", &advice);
            if advice.clicked() {
                state.advice.request();
            }
            let cooler = ui
            .add_enabled(!state.layout.running(), egui::Button::new("Cooler layout"))
            .on_hover_text(
                "Try moving the hottest devices, and the ones that suffer, to other places on their rails",
            );
            super::cabinet::bar::note_ctx(
                ui.ctx(),
                "heat.cooler_layout",
                "Suggest a cooler layout",
                &cooler,
            );
            reveal_when_pointed(state, ui, "heat.cooler_layout", &cooler);
            if cooler.clicked() {
                state.layout.request();
            }
            let whatif = ui
            .add_enabled(!state.whatif.running(), egui::Button::new("Cooling what-if"))
            .on_hover_text(
                "Name the hottest day and the duty, and see the fixes ranked: moving devices, vents, fans, a bigger enclosure, with a before and after table and a 3D preview",
            );
            super::cabinet::bar::note_ctx(
                ui.ctx(),
                "heat.cooling_whatif",
                "Cooling what-if button",
                &whatif,
            );
            reveal_when_pointed(state, ui, "heat.cooling_whatif", &whatif);
            if whatif.clicked() {
                state.ran.push("heat.cooling_whatif");
                state.advice.close();
                state.whatif.request();
            }
            // Three groups, each on its own rows: cooling, heat-up, then keeping and
            // exporting the result. The minutes field is a compound widget and does not wrap,
            // so beside the cooling buttons it ran off the right edge of a docked pane.
            group_gap(ui);
            heat_up_controls(ui, state);
            group_gap(ui);
            compare_controls(ui, state);
            if state.solution.is_some() {
                let export = ui.button("ParaView").on_hover_text(
                "Save this result as a ParaView file (.vtr, or .pvd for a heat-up) and open it in ParaView if it is installed. A model result: the file says so",
            );
                if export.clicked() {
                    state.app_commands.push("heat.open_paraview");
                }
            }
            if let Some(sol) = &state.solution {
                let p = &sol.snapshot.progress;
                let validated = sol.snapshot.accuracy.validated;
                // Own row: wrapped beside the buttons it split in the middle.
                ui.end_row();
                ui.label(
                    egui::RichText::new(status_label(p, validated))
                        .small()
                        .color(crate::theme::ui_palette().text_secondary),
                );
            }
        }
    }
    if !bar {
        return;
    }
    if state.running() && !chip {
        // The bar and its history line fill this row; Auto starts the next one.
        ui.end_row();
    }
    crate::app::heat::live::controls(ui, state, chip);
    if let Some(n) = &state.notice {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(n)
                    .small()
                    .color(crate::theme::ui_palette().warning),
            );
            if n.starts_with("Cannot simulate: a side is over") {
                super::window_help::mark(
                    ui,
                    "Change the enclosure size in Cabinet > Size enclosure.",
                );
            }
        });
    }
}

/// Ends the row of result buttons and leaves a little room before the next group.
fn group_gap(ui: &mut egui::Ui) {
    ui.end_row();
    ui.set_row_height(4.0);
    ui.allocate_space(egui::vec2(1.0, 4.0));
    ui.end_row();
}

/// Heat-up: start a run over time, and the time slider after one.
fn heat_up_controls(ui: &mut egui::Ui, state: &mut HeatState) {
    let b = ui.button("Heat-up").on_hover_text(format!(
        "Simulate how the cabinet heats up from cold over the chosen time. {}",
        crate::app::heat::time::ESTIMATE_LABEL
    ));
    if b.clicked() {
        state.request_transient();
    }
    let mut minutes = f64::from(state.time.minutes);
    if ui
        .add(
            novo_theme::kit::NumberField::new(&mut minutes)
                .range(1.0..=1440.0)
                .step(1.0)
                .unit("min"),
        )
        .on_hover_text("How long the heat-up lasts")
        .changed()
    {
        state.time.minutes = minutes as f32;
    }
    crate::app::heat::time::strip(ui, &mut state.time);
}

/// The devices of a layout as the Heat view reads them (shared by the
/// Cabinet and the 3D view, so a result is judged stale by one key).
pub(super) fn items_of(
    project: &novo_core::Project,
    layout: &novo_layout::state::CabinetLayout,
    tag_of: &dyn Fn(u64) -> String,
) -> Vec<Item> {
    use novo_core::{Device, DeviceId};
    layout
        .placements
        .iter()
        .map(|p| {
            let f = p.footprint();
            let loss = project
                .get::<Device>(DeviceId::from(p.id))
                .map_or(0.0, |d| {
                    let s = novo_layout::sizing_model::sizing_device(project, d);
                    s.power_loss * s.load_factor
                });
            Item {
                id: p.id,
                tag: tag_of(p.id),
                x: f.x,
                y: f.y,
                w: f.w,
                h: f.h,
                loss_w: loss,
                loss_known: project
                    .get::<Device>(DeviceId::from(p.id))
                    .is_some_and(|d| novo_thermal::bridge::device_loss_w(project, d).is_some()),
                loss_estimated: project
                    .get::<Device>(DeviceId::from(p.id))
                    .is_some_and(|d| novo_thermal::bridge::device_loss_estimated(project, d)),
                loss_unconfirmed: project
                    .get::<Device>(DeviceId::from(p.id))
                    .is_some_and(|d| novo_parts::loss_unconfirmed(project, d)),
            }
        })
        .collect()
}

/// The longest enclosure side the heat run takes, mm: the engine's own
/// limit, checked here because the 3D solver path does not call it.
const MAX_SIDE_MM: f64 = 20_000.0;

pub(super) fn too_big(e: &novo_thermal::Enclosure) -> bool {
    [e.width_mm, e.height_mm, e.depth_mm]
        .iter()
        .any(|v| !(v.is_finite() && *v <= MAX_SIDE_MM))
}

/// Builds the scenario of the enclosure from the project and starts a run.
/// Says plainly when it cannot.
pub(super) fn start_run(
    state: &mut HeatState,
    project: &novo_core::Project,
    enclosure: novo_core::StructureId,
    input: &Input,
) {
    let wires = crate::app::heat::wires::wire_heat(project, enclosure);
    let options = novo_thermal::bridge::BridgeOptions {
        ambient_c: input.ambient,
        duct_loss_w: wires.by_duct.clone(),
        ..Default::default()
    };
    match novo_thermal::bridge::scenario_from_project(project, enclosure, &options) {
        Ok(bridge) if too_big(&bridge.scenario.enclosure) => {
            state.fail(format!(
                "Cannot simulate: a side is over {} m",
                MAX_SIDE_MM / 1000.0
            ));
        }
        Ok(mut bridge) => {
            state.settings.apply(&mut bridge.scenario);
            let plate = bridge.scenario.enclosure.plate;
            let meta = Meta {
                scenario_key: crate::app::heat::live::scenario_key(&bridge.scenario),
                layout_key: layout_key(input),
                ambient: input.ambient,
                plate: [plate.x, plate.y, plate.w, plate.h],
                messages: state
                    .settings
                    .misfits(&bridge.scenario.enclosure)
                    .into_iter()
                    .chain(bridge.report.messages_with_enclosure())
                    .collect(),
                enclosure: Some(bridge.scenario.enclosure.clone()),
                duct_loss_w: crate::app::heat::cooling::duct_loss_w(&bridge.scenario),
                wire_notes: wires.notes.clone(),
            };
            state.start(bridge.scenario, meta);
        }
        Err(e) => {
            let hint = if e.to_string().contains("is not set") {
                ". Set it in the Cabinet: Size enclosure or Plate setup"
            } else {
                ""
            };
            state.fail(format!("Cannot simulate: {e}{hint}"));
        }
    }
}

fn screen_fn<'a>(rect: Rect, viewport: &'a Viewport) -> impl Fn(f64, f64) -> Pos2 + 'a {
    move |x, y| {
        let s = viewport.world_to_screen(novo_canvas::Vec2::new(x as f32, y as f32));
        rect.min + Vec2::new(s.x, s.y)
    }
}

/// Under the canvas, before it is shown: a backdrop in the canvas colour and
/// the temperature map, so devices, wires and marks draw over the map.
pub(super) fn paint_under(
    ui: &egui::Ui,
    rect: Rect,
    viewport: &Viewport,
    state: &mut HeatState,
    input: &Input,
    dragging: bool,
    backdrop: Color32,
) {
    if !state.under_canvas() || input.plate.0 <= 0.0 || input.plate.1 <= 0.0 {
        return;
    }
    if !state.refresh(input, dragging) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, backdrop);
    if let Some(cache) = state.cache.as_ref().filter(|c| !state.no_data(c, input)) {
        let to_screen = screen_fn(rect, viewport);
        let delta = state.delta_diff(cache);
        paint_map(&painter, cache, &to_screen, delta, state.flow.mode);
        if let Some(d) = state.side_diff(cache) {
            let off = cache.size.0 + SIDE_GAP_MM;
            let shifted = |x: f64, y: f64| to_screen(x + off, y);
            painter.add(plate_mesh(&d.a_plate, cache.size, &shifted, &|v| {
                rgb(heat::ramp(cache.range.t(v)), MAP_ALPHA)
            }));
        }
        if let Some(d) = state.wipe_diff(cache) {
            // A on the left of the split, drawn on the same ramp as B.
            let x = to_screen(f64::from(state.split) * cache.size.0, 0.0).x;
            let clip = painter.clip_rect();
            let left = Rect::from_min_max(
                clip.min,
                Pos2::new(x.clamp(clip.min.x, clip.max.x), clip.max.y),
            );
            let a = painter.with_clip_rect(left);
            a.add(plate_mesh(&d.a_plate, cache.size, &to_screen, &|v| {
                rgb(heat::ramp(cache.range.t(v)), MAP_ALPHA)
            }));
        }
    }
}

/// Over the canvas: contours, airflow, device rims, badges, hot spots and
/// the legend.
pub(super) fn paint_over(
    ui: &egui::Ui,
    rect: Rect,
    viewport: &Viewport,
    state: &mut HeatState,
    input: &Input,
    dragging: bool,
) {
    if !state.on || input.plate.0 <= 0.0 || input.plate.1 <= 0.0 || !state.refresh(input, dragging)
    {
        return;
    }
    let Some(cache) = state.cache.as_ref() else {
        return;
    };
    let painter = ui.painter_at(rect);
    let to_screen = screen_fn(rect, viewport);
    let delta = state.delta_diff(cache);
    let empty = state.no_data(cache, input);
    if !empty {
        match state.flow.mode {
            FlowMode::Streamlines => {
                paint_airflow(&painter, cache, &state.flow, &to_screen);
            }
            FlowMode::Arrows => paint_arrows(&painter, cache, input, &state.flow, &to_screen),
            FlowMode::SpeedMap | FlowMode::Off => {}
        }
        if state.flow.mode != FlowMode::Off {
            let title = if state.flow.mode == FlowMode::SpeedMap {
                "Map: air speed along the plate"
            } else {
                "Air speed along the plate"
            };
            crate::app::heat::flow::paint_key(&painter, cache.speed_top, title);
        }
    }
    // Degrees are painted only for a solver result. The preview before a run can
    // be far too hot on a full plate (a drive read 226 °C where the 3D run said
    // 106 °C), so it shows colours and names the likely hottest device only.
    // Nor is anything painted on an empty plate or beside "Cannot simulate".
    let pictured = !input.items.is_empty() && !state.preview_cannot_simulate(cache) && !empty;
    let numbers = pictured && matches!(cache.source, Source::Solved(_));
    if state.contours && delta.is_none() && numbers {
        paint_contours(&painter, cache, &to_screen);
    }
    paint_rims(&painter, cache, input, &to_screen);
    // The badge pills, which the hot-spot cards keep clear of.
    let mut badges: Vec<Rect> = Vec::new();
    if state.badges && numbers {
        badges = paint_badges(&painter, cache, input, &to_screen, viewport.zoom);
    }
    if delta.is_none() && numbers {
        paint_peaks(&painter, cache, input, &to_screen, &badges);
    } else if delta.is_none()
        && pictured
        && matches!(cache.source, Source::Synthetic)
        // Saved temperatures are on screen: no guess that asks to simulate.
        && state.saved.is_none()
    {
        paint_likely_hottest(&painter, cache, input, &to_screen);
    }
    // Over the hot-spot cards, so a card never hides the ring and the jet arrow.
    if let Source::Solved(sol) = &cache.source {
        let ink = crate::theme::ui_palette().text_strong;
        crate::app::heat::inside_fans::paint(
            &painter,
            &state.settings.inside,
            sol.plate,
            ink,
            &to_screen,
        );
    }
    let stale = matches!(&cache.source, Source::Solved(sol) if state.live.out_of_date(sol, layout_key(input)));
    if let Some(d) = delta {
        let tag = |id: u64| {
            input
                .items
                .iter()
                .find(|i| i.id == id)
                .map_or_else(|| format!("#{id}"), |i| i.tag.clone())
        };
        crate::app::heat::compare::legend(ui.ctx(), rect, d, &tag);
    } else {
        legend(ui.ctx(), rect, cache, input, stale);
    }
    if let Some(d) = state.side_diff(cache) {
        paint_side_a(&painter, cache, d, input, &to_screen);
    }
    if state.wipe_diff(cache).is_some() {
        let width = cache.size.0;
        let split = wipe_handle(ui, rect, &to_screen, viewport.zoom, width, state.split);
        state.split = split;
    }
}

/// The copy of the plate that shows A in the side by side compare: the
/// plate frame, the device rims in A's colours and the captions A and B.
fn paint_side_a(
    painter: &egui::Painter,
    cache: &Cache,
    d: &Diff,
    input: &Input,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
) {
    let (w, h) = cache.size;
    let off = w + SIDE_GAP_MM;
    let a = to_screen(off, 0.0);
    let b = to_screen(off + w, h);
    painter.rect_stroke(
        Rect::from_two_pos(a, b),
        0.0,
        Stroke::new(1.0, crate::theme::ui_palette().border_strong),
        egui::StrokeKind::Inside,
    );
    for i in &input.items {
        let p0 = to_screen(i.x + off, i.y);
        let p1 = to_screen(i.x + i.w + off, i.y + i.h);
        let r = Rect::from_two_pos(p0, p1);
        let colour = match d.a_surface.iter().find(|(id, _)| *id == i.id) {
            Some((_, temp)) => rgb(heat::ramp(cache.range.t(*temp)), 1.0),
            None => crate::theme::ui_palette().text_secondary,
        };
        painter.rect_stroke(r, 2.0, Stroke::new(2.0, colour), egui::StrokeKind::Inside);
    }
    let font = FontId::proportional(t::FONT_SMALL);
    painter.text(
        a + Vec2::new(0.0, -6.0),
        Align2::LEFT_BOTTOM,
        "A (kept)",
        font.clone(),
        crate::theme::ui_palette().text_primary,
    );
    painter.text(
        to_screen(0.0, 0.0) + Vec2::new(0.0, -6.0),
        Align2::LEFT_BOTTOM,
        "B (new)",
        font,
        crate::theme::ui_palette().text_primary,
    );
}

/// The draggable split of the wipe: a line with the A and B labels. Returns
/// the new split, 0 to 1 of the plate width.
fn wipe_handle(
    ui: &egui::Ui,
    rect: Rect,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
    zoom: f32,
    plate_w: f64,
    split: f32,
) -> f32 {
    let x = to_screen(f64::from(split) * plate_w, 0.0).x;
    let grab = Rect::from_min_max(
        Pos2::new(x - 6.0, rect.min.y),
        Pos2::new(x + 6.0, rect.max.y),
    );
    let response = ui
        .interact(grab, egui::Id::new("heat_wipe"), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let mut split = split;
    if response.dragged() && plate_w > 0.0 && zoom > 0.0 {
        split = (split + response.drag_delta().x / (zoom * plate_w as f32)).clamp(0.0, 1.0);
    }
    let x = to_screen(f64::from(split) * plate_w, 0.0).x;
    let painter = ui.painter_at(rect);
    painter.line_segment(
        [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
        Stroke::new(2.0, crate::theme::ui_palette().text_primary),
    );
    let font = FontId::proportional(t::FONT_SMALL);
    painter.text(
        Pos2::new(x - 8.0, rect.min.y + 12.0),
        Align2::RIGHT_CENTER,
        "A",
        font.clone(),
        crate::theme::ui_palette().text_primary,
    );
    painter.text(
        Pos2::new(x + 8.0, rect.min.y + 12.0),
        Align2::LEFT_CENTER,
        "B",
        font,
        crate::theme::ui_palette().text_primary,
    );
    split
}

fn paint_map(
    painter: &egui::Painter,
    cache: &Cache,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
    delta: Option<&Diff>,
    mode: FlowMode,
) {
    let field = delta.map_or(&cache.smooth, |d| &d.field);
    let shape = match delta {
        Some(d) => plate_mesh(field, cache.size, to_screen, &|v| {
            rgb(
                crate::app::heat::compare::colour(v as f32, d.extent),
                MAP_ALPHA,
            )
        }),
        // Air speed instead of temperature, on the scale of the key.
        None if mode == FlowMode::SpeedMap => {
            plate_mesh(&cache.speed, cache.size, to_screen, &|v| {
                rgb(
                    crate::app::heat::flow::colour(v as f32, cache.speed_top),
                    MAP_ALPHA,
                )
            })
        }
        None => plate_mesh(field, cache.size, to_screen, &|v| {
            rgb(heat::ramp(cache.range.t(v)), MAP_ALPHA)
        }),
    };
    painter.add(shape);
}

/// A mesh with a colour per vertex over the plate: the GPU blends between
/// them, so the field reads smooth whatever the cell size.
fn plate_mesh(
    field: &Scalar,
    size: (f64, f64),
    to_screen: &dyn Fn(f64, f64) -> Pos2,
    colour: &dyn Fn(f64) -> Color32,
) -> Shape {
    let (w, h) = size;
    let (cols, rows) = (
        ((w / 5.0) as usize).clamp(2, 160),
        ((h / 5.0) as usize).clamp(2, 160),
    );
    let grid = field.resampled(cols, rows);
    let mut mesh = egui::Mesh::default();
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = grid.grid.centre(c, r);
            let color = colour(f64::from(grid.at(c, r)));
            // Cell centres stretched to the plate edge so the map fills it.
            let (px, py) = (
                if c == 0 {
                    0.0
                } else if c == cols - 1 {
                    w
                } else {
                    x
                },
                if r == 0 {
                    0.0
                } else if r == rows - 1 {
                    h
                } else {
                    y
                },
            );
            mesh.colored_vertex(to_screen(px, py), color);
        }
    }
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            let i = (r * cols + c) as u32;
            let n = cols as u32;
            mesh.add_triangle(i, i + 1, i + n);
            mesh.add_triangle(i + 1, i + n + 1, i + n);
        }
    }
    Shape::mesh(mesh)
}

fn paint_contours(painter: &egui::Painter, cache: &Cache, to_screen: &dyn Fn(f64, f64) -> Pos2) {
    for (c, labelled) in &cache.contours {
        let pts: Vec<Pos2> = c.points.iter().map(|p| to_screen(p.0, p.1)).collect();
        let alpha = if *labelled { 0.65 } else { 0.32 };
        painter.add(Shape::line(
            pts,
            Stroke::new(
                if *labelled { 1.2 } else { 0.8 },
                rgb([0x0E, 0x0E, 0x10], alpha),
            ),
        ));
        if *labelled && let Some((at, _)) = c.label_spot(20.0) {
            let pos = to_screen(at.0, at.1);
            let text = format!("{:.0}", c.level);
            let font = FontId::monospace(t::FONT_SMALL);
            for d in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                painter.text(
                    pos + Vec2::new(d.0, d.1),
                    Align2::CENTER_CENTER,
                    &text,
                    font.clone(),
                    crate::theme::ui_palette().sunken,
                );
            }
            painter.text(
                pos,
                Align2::CENTER_CENTER,
                text,
                font,
                crate::theme::ui_palette().text_primary,
            );
        }
    }
}

fn paint_airflow(
    painter: &egui::Painter,
    cache: &Cache,
    flow: &crate::app::heat::flow::FlowView,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
) {
    // The same scale as the 3D view: colour and width are the speed in m/s,
    // not a share of the fastest line, so a lot of air looks like a lot.
    let scale_top = cache.speed_top;
    let mut shown: Vec<(&Streamline, f32)> = cache
        .streams
        .iter()
        .map(|s| {
            (
                s,
                s.speeds.iter().sum::<f32>() / s.speeds.len().max(1) as f32,
            )
        })
        .filter(|(_, mean)| *mean >= crate::app::heat::flow::QUIET_SHARE * scale_top)
        .collect();
    // The strongest streams first; strength says how many.
    shown.sort_by(|a, b| b.1.total_cmp(&a.1));
    shown.truncate(crate::app::heat::flow::kept_count(
        shown.len(),
        flow.strength,
    ));
    for (s, mean) in shown {
        let pts: Vec<Pos2> = s.points.iter().map(|p| to_screen(p.0, p.1)).collect();
        let share = (mean / scale_top).clamp(0.0, 1.0);
        let width = 1.6 + 2.8 * share;
        let [r, g, b] = crate::app::heat::flow::colour(mean, scale_top);
        // ui-lint: allow colour-literal (a colour computed from the heat ramp or a result value)
        let line = Color32::from_rgb(r, g, b);
        painter.add(Shape::line(
            pts.clone(),
            // The halo is the surface colour, so the line keeps its edge on
            // the dark and on the light theme.
            Stroke::new(
                width + 1.6,
                with_alpha(crate::theme::ui_palette().sunken, 0.5),
            ),
        ));
        painter.add(Shape::line(pts.clone(), Stroke::new(width, line)));
        // An arrowhead about every 110 points of screen length.
        let mut run = 0.0;
        for w in pts.windows(2) {
            run += (w[1] - w[0]).length();
            if run >= 110.0 {
                run = 0.0;
                let d = (w[1] - w[0]).normalized();
                let n = Vec2::new(-d.y, d.x);
                painter.add(Shape::line(
                    vec![w[1] - d * 7.0 + n * 4.0, w[1], w[1] - d * 7.0 - n * 4.0],
                    Stroke::new(width, line),
                ));
            }
        }
    }
}

/// Arrows on a coarse grid over the plate: length, width and colour are the
/// air speed on the key's scale, none over a device body or in nearly still air.
fn paint_arrows(
    painter: &egui::Painter,
    cache: &Cache,
    input: &Input,
    flow: &crate::app::heat::flow::FlowView,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
) {
    let (w, h) = cache.size;
    let across = 7.0 + 13.0 * f64::from(flow.strength.clamp(0.0, 1.0));
    let step = (w.max(h) / across).max(10.0);
    let (nu, nv) = ((w / step).floor() as usize, (h / step).floor() as usize);
    let top = cache.speed_top;
    for r in 0..nv {
        for c in 0..nu {
            let (x, y) = ((c as f64 + 0.5) * step, (r as f64 + 0.5) * step);
            if input
                .items
                .iter()
                .any(|i| x >= i.x && x <= i.x + i.w && y >= i.y && y <= i.y + i.h)
            {
                continue;
            }
            let (vx, vy) = cache.velocity.sample(x, y);
            let speed = vx.hypot(vy);
            if speed < crate::app::heat::flow::QUIET_SHARE * top {
                continue;
            }
            let share = (speed / top).clamp(0.0, 1.0);
            let len = step * (0.3 + 0.6 * f64::from(share));
            let d = (vx / speed, vy / speed);
            let tail = to_screen(
                x - 0.5 * len * f64::from(d.0),
                y - 0.5 * len * f64::from(d.1),
            );
            let tip = to_screen(
                x + 0.5 * len * f64::from(d.0),
                y + 0.5 * len * f64::from(d.1),
            );
            let [cr, cg, cb] = crate::app::heat::flow::colour(speed, top);
            // ui-lint: allow colour-literal (a colour computed from the heat ramp or a result value)
            let colour = Color32::from_rgb(cr, cg, cb);
            let width = 1.6 + 2.0 * share;
            let dir = (tip - tail).normalized();
            let n = Vec2::new(-dir.y, dir.x);
            let head = ((tip - tail).length() * 0.3).clamp(4.0, 10.0);
            painter.line_segment(
                [tail, tip],
                Stroke::new(
                    width + 1.6,
                    with_alpha(crate::theme::ui_palette().sunken, 0.5),
                ),
            );
            painter.line_segment([tail, tip], Stroke::new(width, colour));
            painter.add(Shape::line(
                vec![
                    tip - dir * head + n * head * 0.55,
                    tip,
                    tip - dir * head - n * head * 0.55,
                ],
                Stroke::new(width, colour),
            ));
        }
    }
}

fn paint_rims(
    painter: &egui::Painter,
    cache: &Cache,
    input: &Input,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
) {
    for i in &input.items {
        let a = to_screen(i.x, i.y);
        let b = to_screen(i.x + i.w, i.y + i.h);
        if !i.loss_known {
            let r = Rect::from_two_pos(a, b);
            let corners = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            painter.extend(Shape::dashed_line(
                &corners,
                Stroke::new(1.5, crate::theme::ui_palette().text_secondary),
                6.0,
                4.0,
            ));
            continue;
        }
        let temp = device_temp(cache, i);
        let color = rgb(heat::ramp(cache.range.t(temp)), 1.0);
        painter.rect_stroke(
            Rect::from_two_pos(a, b),
            2.0,
            Stroke::new(2.0, color),
            egui::StrokeKind::Inside,
        );
    }
}

/// The badge temperature of every device of `input` in the picture the view
/// draws, in item order. For the scene dump of the visual test user and the
/// tests, which check the preview against the physics and against the 2D
/// solver without a window.
pub(super) fn drawn_temps(input: &Input) -> Vec<f64> {
    let cache = build(input);
    input.items.iter().map(|i| device_temp(&cache, i)).collect()
}

/// The tags the hot-spot cards name, hottest first.
pub(super) fn drawn_peak_tags(input: &Input) -> Vec<String> {
    build(input).peaks.into_iter().map(|(_, tag)| tag).collect()
}

/// What a badge says about one device.
struct Reading {
    temp: f64,
    verdict: Verdict,
    /// Kelvin left to the tightest limit; negative = over.
    margin_k: Option<f64>,
}

/// The solver's reading of a device when there is one.
fn solved(cache: &Cache, id: u64) -> Option<&novo_thermal::DeviceResult> {
    match &cache.source {
        Source::Solved(sol) => sol.snapshot.devices.iter().find(|d| d.id == id),
        Source::Synthetic => None,
    }
}

/// The preview's estimate for the device, degrees C; a solver result gives
/// the housing surface temperature instead.
fn device_temp(cache: &Cache, i: &Item) -> f64 {
    if let Some(d) = solved(cache, i.id) {
        return d.surface_c;
    }
    if let Some(&t) = cache.preview.get(&i.id) {
        return t;
    }
    let g = cache.smooth.grid;
    let (c0, r0) = g.cell_at(i.x - CELL_MM, i.y - CELL_MM);
    let (c1, r1) = g.cell_at(i.x + i.w + CELL_MM, i.y + i.h + CELL_MM);
    let mut best = f32::MIN;
    for r in r0..=r1 {
        for c in c0..=c1 {
            best = best.max(cache.smooth.at(c, r));
        }
    }
    f64::from(best)
}

fn reading(cache: &Cache, i: &Item) -> Reading {
    let temp = device_temp(cache, i);
    match solved(cache, i.id) {
        Some(d) => Reading {
            temp,
            margin_k: d.margin_k,
            verdict: match d.status {
                Status::NoLimit => Verdict::Unknown,
                Status::Ok => Verdict::Ok,
                Status::Marginal => Verdict::Near,
                Status::Over => Verdict::Over,
            },
        },
        None => Reading {
            temp,
            margin_k: None,
            verdict: heat::verdict(cache.ambient, temp, None),
        },
    }
}

fn paint_badges(
    painter: &egui::Painter,
    cache: &Cache,
    input: &Input,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
    zoom: f32,
) -> Vec<Rect> {
    let font = FontId::monospace(t::FONT_SMALL);
    let plate_left = to_screen(0.0, 0.0).x;
    let mut placed: Vec<Rect> = Vec::new();
    for i in input
        .items
        .iter()
        .filter(|i| i.loss_w > 0.0 || !i.loss_known)
    {
        if !i.loss_known {
            placed.extend(paint_no_data(painter, i, to_screen, zoom, &font));
            continue;
        }
        let Reading {
            temp,
            verdict,
            margin_k,
        } = reading(cache, i);
        // The badge names its device ("F1  46 °C") whenever the device is
        // wide enough; a badge without a name only where it is not.
        let reading_text = match margin_k {
            Some(m) => format!("{temp:.0} °C · {m:+.0} K"),
            None => format!("{temp:.0} °C"),
        };
        let measure = |text: &str| {
            painter
                .layout_no_wrap(
                    text.to_owned(),
                    font.clone(),
                    crate::theme::ui_palette().text_primary,
                )
                .size()
                .x
                + 30.0
        };
        let named = if i.tag.is_empty() {
            reading_text.clone()
        } else {
            format!("{}  {reading_text}", i.tag)
        };
        // The named badge may reach left over the free plate, but never over
        // another badge or past the plate edge; then it is the temperature
        // alone, and only where that fits inside the device.
        let br = to_screen(i.x + i.w, i.y + i.h);
        let rect_for = |width: f32| {
            Rect::from_min_size(br - Vec2::new(width + 6.0, 26.0), Vec2::new(width, 20.0))
        };
        let named_width = measure(&named);
        let named_rect = rect_for(named_width);
        let (text, width) = if (i.h as f32) * zoom >= 30.0
            && named_rect.left() >= plate_left
            && !placed.iter().any(|q| q.intersects(named_rect.expand(2.0)))
        {
            (named, named_width)
        } else {
            let w = measure(&reading_text);
            if (i.w as f32) * zoom < w + 8.0 || (i.h as f32) * zoom < 30.0 {
                continue;
            }
            (reading_text, w)
        };
        placed.push(rect_for(width));
        let dot = crate::theme::ui_palette().text_secondary;
        let dot = match verdict {
            Verdict::Ok => crate::theme::ui_palette().success,
            Verdict::Near => crate::theme::ui_palette().warning,
            Verdict::Over => crate::theme::ui_palette().error,
            Verdict::Unknown => dot,
        };
        let pill = rect_for(width);
        painter.rect(
            pill,
            10.0,
            crate::theme::ui_palette().raised,
            Stroke::new(1.0, crate::theme::ui_palette().border_strong),
            egui::StrokeKind::Inside,
        );
        painter.circle_filled(pill.left_center() + Vec2::new(11.0, 0.0), 4.0, dot);
        painter.text(
            pill.left_center() + Vec2::new(20.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            font.clone(),
            crate::theme::ui_palette().text_primary,
        );
    }
    placed
}

/// A device without loss data says so instead of showing a made-up temperature.
fn paint_no_data(
    painter: &egui::Painter,
    i: &Item,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
    zoom: f32,
    font: &FontId,
) -> Option<Rect> {
    if (i.w as f32) * zoom < 76.0 || (i.h as f32) * zoom < 30.0 {
        return None;
    }
    let br = to_screen(i.x + i.w, i.y + i.h);
    let pill = Rect::from_min_size(br - Vec2::new(70.0, 26.0), Vec2::new(64.0, 20.0));
    painter.rect(
        pill,
        10.0,
        crate::theme::ui_palette().raised,
        Stroke::new(1.0, crate::theme::ui_palette().border_strong),
        egui::StrokeKind::Inside,
    );
    painter.text(
        pill.center(),
        Align2::CENTER_CENTER,
        "no data",
        font.clone(),
        crate::theme::ui_palette().text_secondary,
    );
    Some(pill)
}

/// The two lines of a hot-spot card: where, and how the field's temperature
/// there relates to the plate mean and to the device whose badge shows its
/// own, usually higher, surface temperature.
fn peak_text(tag: &str, value: f64, mean: f64, device: Option<f64>) -> (String, String) {
    let head = if tag.is_empty() {
        format!("{value:.0} °C")
    } else {
        format!("Plate by {tag}  {value:.0} °C")
    };
    let detail = match device {
        Some(d) if (d - value).abs() >= 1.0 => {
            format!(
                "{:+.0} K on the plate mean · device {d:.0} °C",
                value - mean
            )
        }
        _ => format!("{:+.0} K on the plate mean", value - mean),
    };
    (head, detail)
}

/// Where a hot-spot card goes: beside its peak on the side that hides the
/// least of the devices, never over another card, always inside the canvas.
/// The first candidate wins a tie, so a free canvas keeps the usual right-above.
fn place_card(at: Pos2, size: Vec2, canvas: Rect, devices: &[Rect], placed: &[Rect]) -> Rect {
    let (gap, rise, step) = (14.0, 30.0, size.y + 4.0);
    let mut candidates = Vec::new();
    for k in 0..6 {
        let down = k as f32 * step;
        for left in [false, true] {
            let x = if left { -size.x - gap } else { gap };
            candidates.push(Rect::from_min_size(at + Vec2::new(x, -rise + down), size));
            if k > 0 {
                candidates.push(Rect::from_min_size(at + Vec2::new(x, -rise - down), size));
            }
        }
    }
    let covered = |card: Rect| -> f32 {
        devices
            .iter()
            .map(|d| {
                let i = d.intersect(card);
                i.width().max(0.0) * i.height().max(0.0)
            })
            .sum()
    };
    let free = |card: &Rect| {
        canvas.contains_rect(*card) && !placed.iter().any(|q| q.intersects(card.expand(2.0)))
    };
    let best = candidates
        .iter()
        .filter(|c| free(c))
        .min_by(|a, b| covered(**a).total_cmp(&covered(**b)));
    let card = best.copied().unwrap_or(candidates[0]);
    // A peak at the canvas edge still gets a card that is fully visible.
    let dx = (canvas.left() - card.left()).max(0.0) - (card.right() - canvas.right()).max(0.0);
    let dy = (canvas.top() - card.top()).max(0.0) - (card.bottom() - canvas.bottom()).max(0.0);
    card.translate(Vec2::new(dx, dy))
}

fn paint_peaks(
    painter: &egui::Painter,
    cache: &Cache,
    input: &Input,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
    badges: &[Rect],
) {
    let pal = crate::theme::ui_palette();
    let title = FontId::proportional(t::FONT_SMALL);
    let canvas = painter.clip_rect();
    let devices: Vec<Rect> = input
        .items
        .iter()
        .map(|i| Rect::from_two_pos(to_screen(i.x, i.y), to_screen(i.x + i.w, i.y + i.h)))
        .collect();
    // A card never covers a badge, as well as never another card.
    let mut placed: Vec<Rect> = badges.to_vec();
    for (p, tag) in &cache.peaks {
        let at = to_screen(p.x, p.y);
        painter.circle_stroke(
            at,
            4.0,
            Stroke::new(1.5, crate::theme::ui_palette().text_primary),
        );
        // The peak is the field's temperature at that point; the device badge
        // is the device's own surface. Say which is which, and give both when
        // they differ, so a tag never carries two different numbers unexplained.
        let device = input
            .items
            .iter()
            .find(|i| !tag.is_empty() && i.tag == *tag && i.loss_known)
            .map(|i| device_temp(cache, i));
        let card = place_card(at, Vec2::new(210.0, 34.0), canvas, &devices, &placed);
        // A later card also keeps clear of this leader line.
        let leader = [at, nearest_edge_point(card, at)];
        placed.push(card);
        placed.push(Rect::from_two_pos(leader[0], leader[1]).expand(1.0));
        painter.line_segment(leader, Stroke::new(1.0, pal.text_primary));
        painter.rect(
            card,
            6.0,
            pal.raised,
            Stroke::new(1.0, pal.border_strong),
            egui::StrokeKind::Inside,
        );
        let (head, detail) = peak_text(tag, f64::from(p.value), f64::from(cache.mean), device);
        painter.text(
            card.min + Vec2::new(8.0, 5.0),
            Align2::LEFT_TOP,
            head,
            title.clone(),
            pal.text_primary,
        );
        painter.text(
            card.min + Vec2::new(8.0, 19.0),
            Align2::LEFT_TOP,
            detail,
            title.clone(),
            pal.text_secondary,
        );
    }
}

/// The preview's one card: which device will likely run hottest, without a
/// temperature.
fn paint_likely_hottest(
    painter: &egui::Painter,
    cache: &Cache,
    input: &Input,
    to_screen: &dyn Fn(f64, f64) -> Pos2,
) {
    let Some((p, tag)) = cache.peaks.iter().find(|(_, tag)| !tag.is_empty()) else {
        return;
    };
    let pal = crate::theme::ui_palette();
    let font = FontId::proportional(t::FONT_SMALL);
    let (head, detail) = likely_hottest_text(tag);
    let devices: Vec<Rect> = input
        .items
        .iter()
        .map(|i| Rect::from_two_pos(to_screen(i.x, i.y), to_screen(i.x + i.w, i.y + i.h)))
        .collect();
    let at = to_screen(p.x, p.y);
    painter.circle_stroke(at, 4.0, Stroke::new(1.5, pal.text_primary));
    let card = place_card(
        at,
        Vec2::new(210.0, 34.0),
        painter.clip_rect(),
        &devices,
        &[],
    );
    painter.line_segment(
        [at, nearest_edge_point(card, at)],
        Stroke::new(1.0, pal.text_primary),
    );
    painter.rect(
        card,
        6.0,
        pal.raised,
        Stroke::new(1.0, pal.border_strong),
        egui::StrokeKind::Inside,
    );
    painter.text(
        card.min + Vec2::new(8.0, 5.0),
        Align2::LEFT_TOP,
        head,
        font.clone(),
        pal.text_primary,
    );
    painter.text(
        card.min + Vec2::new(8.0, 19.0),
        Align2::LEFT_TOP,
        detail,
        font,
        pal.text_secondary,
    );
}

fn likely_hottest_text(tag: &str) -> (String, &'static str) {
    (
        format!("Likely hottest: {tag}"),
        "Simulate to get temperatures",
    )
}

/// The point of the card's border closest to `p`, where the leader line ends.
fn nearest_edge_point(card: Rect, p: Pos2) -> Pos2 {
    Pos2::new(
        p.x.clamp(card.left(), card.right()),
        p.y.clamp(card.top(), card.bottom()),
    )
}

/// Two tick labels need this much bar between them to stay readable: a line
/// of text high on an upright bar, a number wide on a flat one.
const TICK_GAP: f32 = 14.0;
const TICK_GAP_FLAT: f32 = 24.0;

/// Every `n`th tick (the lowest kept) so that neighbours are at least `gap`
/// apart on a bar `height` long: a short bar shows 40 and 60 rather than
/// five numbers printed over each other.
fn thin_ticks(ticks: Vec<f64>, range: range::Range, height: f32, gap: f32) -> Vec<f64> {
    let apart = |step: usize| {
        ticks
            .windows(step + 1)
            .all(|w| (range.t(w[step]) - range.t(w[0])) * height >= gap)
    };
    let step = (1..=ticks.len().max(1)).find(|&n| apart(n)).unwrap_or(1);
    ticks.into_iter().step_by(step).collect()
}

/// The one line the legend starts with while the map is a preview.
/// Short tag that stays on screen while a result rests on an estimate; the
/// sentences behind it sit under the panel's "?".
pub(super) const ESTIMATE_TAG: &str = "(estimate)";

const PREVIEW_NOTE: &str = "Preview, not a solver result";

/// The one warning the legend shows: the lowest priority number wins, and the
/// hover names the others, so the card never stacks several warning lines.
fn one_warning(warns: &[(u8, String, String)]) -> Option<(String, String)> {
    let first = warns.iter().map(|w| w.0).min()?;
    let (_, text, hover) = warns.iter().find(|w| w.0 == first)?;
    let others: Vec<&str> = warns
        .iter()
        .filter(|w| &w.1 != text)
        .map(|w| w.1.as_str())
        .collect();
    let mut tip = hover.clone();
    if !others.is_empty() {
        if !tip.is_empty() {
            tip.push_str("\n\n");
        }
        tip.push_str("Also: ");
        tip.push_str(&others.join(" · "));
    }
    Some((text.clone(), tip))
}

fn legend(ctx: &egui::Context, rect: Rect, cache: &Cache, input: &Input, stale: bool) {
    // The Heat pane above it needs the height of the stack (Display and the
    // Result buttons were below the fold at 1366x768): the card starts folded
    // to its title bar, once. Opening it is the person's choice and is kept.
    let seen = egui::Id::new("heat_legend_start_fold_done");
    if ctx.data_mut(|d| d.get_persisted::<bool>(seen)).is_none() {
        super::panel_dock::set_folded(ctx, "heat_legend", true);
        ctx.data_mut(|d| d.insert_persisted(seen, true));
    }
    let shown = super::panel::Panel::new(
        "heat_legend",
        "Temperature",
        rect,
        super::panel::Side::Right,
        204.0,
    )
    .top(12.0)
    .above_card()
    .fixed_open()
    .fit()
    .dockable()
    // The notes can outgrow the room above a lesson card: the panel scrolls
    // them (its own bar always shows) instead of cutting them off.
    .scrolls()
    .scroll_bar_always()
    .show(ctx, |ui| {
        ui.set_width(180.0);
        if no_loss_data(cache, input) {
            // No scale: there is no field to read it against.
            let n = input.items.len();
            let text = if n == 0 {
                "No devices on the plate yet.".to_owned()
            } else {
                format!(
                    "None of the {n} devices has loss data, so there is nothing to colour. \
                     Assign parts or type a power loss; the devices are drawn dashed until then."
                )
            };
            ui.label(
                egui::RichText::new("No heat picture yet")
                    .small()
                    .color(crate::theme::ui_palette().text_primary),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .small()
                        .color(crate::theme::ui_palette().warning),
                )
                .wrap(),
            );
            return;
        }
        // The preview's scale has no degrees: its colours only rank the devices.
        let preview = matches!(cache.source, Source::Synthetic);
        let ticks = if preview {
            Vec::new()
        } else {
            range::ticks(cache.range)
        };
        // A short canvas gets a shorter colour bar, so the notes below stay in view.
        // With a lesson card in the corner the legend has only the room above it.
        let room = rect.height() - super::panel::reserved_bottom_right(ui.ctx());
        let full: f32 = if rect.height() < 620.0 { 110.0 } else { 180.0 };
        // An upright bar shorter than this leaves no room to label: with a lesson
        // card parked below, the scale lies flat to save height.
        let flat = room - 250.0 < 90.0;
        let height = full.min((room - 250.0).max(90.0));
        // Room for the top tick label, which hangs above an upright bar.
        if !flat {
            ui.add_space(6.0);
        }
        if flat {
            let (bar, _) =
                ui.allocate_exact_size(Vec2::new(168.0, 10.0 + 16.0), egui::Sense::hover());
            let (len, top) = (160.0, bar.top());
            let mut mesh = egui::Mesh::default();
            let steps = 24;
            for s in 0..=steps {
                let f = s as f32 / steps as f32;
                let x = bar.left() + 4.0 + f * len;
                let c = rgb(heat::ramp(f), 1.0);
                mesh.colored_vertex(Pos2::new(x, top), c);
                mesh.colored_vertex(Pos2::new(x, top + 10.0), c);
            }
            for s in 0..steps as u32 {
                let i = s * 2;
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 3, i + 2);
            }
            let p = ui.painter();
            p.add(Shape::mesh(mesh));
            for tick in thin_ticks(ticks.clone(), cache.range, len, TICK_GAP_FLAT) {
                let x = bar.left() + 4.0 + cache.range.t(tick) * len;
                p.line_segment(
                    [Pos2::new(x, top + 10.0), Pos2::new(x, top + 13.0)],
                    Stroke::new(1.0, crate::theme::ui_palette().text_secondary),
                );
                p.text(
                    Pos2::new(x, top + 14.0),
                    Align2::CENTER_TOP,
                    format!("{tick:.0}"),
                    FontId::monospace(t::FONT_SMALL),
                    crate::theme::ui_palette().text_secondary,
                );
            }
        } else {
            let (bar, _) = ui.allocate_exact_size(Vec2::new(14.0, height), egui::Sense::hover());
            let mut mesh = egui::Mesh::default();
            let steps = 24;
            for s in 0..=steps {
                let f = s as f32 / steps as f32;
                let y = bar.bottom() - f * height;
                let c = rgb(heat::ramp(f), 1.0);
                mesh.colored_vertex(Pos2::new(bar.left(), y), c);
                mesh.colored_vertex(Pos2::new(bar.right(), y), c);
            }
            for s in 0..steps as u32 {
                let i = s * 2;
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 3, i + 2);
            }
            let p = ui.painter();
            p.add(Shape::mesh(mesh));
            for tick in thin_ticks(ticks.clone(), cache.range, height, TICK_GAP) {
                let y = bar.bottom() - cache.range.t(tick) * height;
                p.line_segment(
                    [Pos2::new(bar.right(), y), Pos2::new(bar.right() + 5.0, y)],
                    Stroke::new(1.0, crate::theme::ui_palette().text_secondary),
                );
                p.text(
                    Pos2::new(bar.right() + 9.0, y),
                    Align2::LEFT_CENTER,
                    format!("{tick:.0}"),
                    FontId::monospace(t::FONT_SMALL),
                    crate::theme::ui_palette().text_secondary,
                );
            }
        }
        let scale = if preview {
            "Cooler to hotter".to_owned()
        } else {
            format!("°C · ambient {:.0}", cache.ambient)
        };
        ui.label(
            egui::RichText::new(scale)
                .small()
                .color(crate::theme::ui_palette().text_secondary),
        );
        if !flat {
            ui.add_space(4.0);
        }
        let small = |text: &str, color| egui::RichText::new(text).small().color(color);
        // First under the scale, so a scrolled legend never hides that the
        // colours are not a solver result.
        if matches!(cache.source, Source::Synthetic) {
            ui.label(small(
                PREVIEW_NOTE,
                crate::theme::ui_palette().text_secondary,
            ))
            .on_hover_text(
                "Colours worked out from the part losses and sizes alone, to show which devices \
             will likely run warmer than others. No temperatures: a preview like this can be \
             far too hot on a full plate. The airflow lines only show where warm air rises. \
             Simulate runs the solver.",
            );
        }
        // One warning line at a time: the most important one shows, the others are
        // named on its hover. (priority, text, hover)
        let mut warns: Vec<(u8, String, String)> = Vec::new();
        let (total_w, with_data, unknown) = totals(input);
        if with_data > 0 {
            ui.label(small(
                &format!("Total loss {total_w:.0} W (devices)"),
                crate::theme::ui_palette().text_primary,
            ));
        }
        // Sentences that explain a caveat sit behind the panel's "?"; a short
        // visible tag stays next to the results while any number rests on an
        // estimate (planning loss figures or catalogue enclosure numbers).
        let note = estimate_note(input);
        let enclosure_estimate = matches!(&cache.source, Source::Solved(sol)
            if sol.messages.iter().any(|m| m == novo_layout::spec::ESTIMATE_NOTICE));
        if note.is_some() || enclosure_estimate {
            ui.label(small(ESTIMATE_TAG, crate::theme::ui_palette().warning));
        }
        if let Some(note) = note {
            super::window_help::add(ctx, note);
        }
        if unknown > 0 {
            let (noun, verb) = if unknown == 1 {
                ("device", "has")
            } else {
                ("devices", "have")
            };
            warns.push((
                2,
                format!("{unknown} {noun} {verb} no loss data (shown dashed)"),
                String::new(),
            ));
            super::window_help::add(
                ctx,
                "Type a power loss per device: Cabinet, select the device, Power loss; or Cabinet, Size the enclosure, Power loss missing.",
            );
        }
        match &cache.source {
            Source::Synthetic => {}
            Source::Solved(sol) => {
                let p = &sol.snapshot.progress;
                let conv = novo_cfd::large::convergence(&sol.snapshot);
                // The status line and the balance are the Heat panel's: not repeated here.
                // A large cabinet runs as a reduced model: a fold-away line
                // next to the level keeps the legend short.
                if let Some(r) = novo_cfd::large::reduced_summary(&sol.snapshot) {
                    egui::CollapsingHeader::new(small(
                        "Reduced model",
                        crate::theme::ui_palette().text_secondary,
                    ))
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.label(small(r, crate::theme::ui_palette().text_secondary));
                        super::window_help::add(
                            ctx,
                            "Cold devices are lumped into row blocks and thin ducts and \
                             rails are widened to porous strips so a big cabinet fits \
                             the cell budget. More under Notes on this run.",
                        );
                    });
                }
                if stale {
                    warns.push((
                        0,
                        "Out of date: the layout changed since this run.".to_owned(),
                        String::new(),
                    ));
                }
                // Not converged, or "steady" with a poor heat balance or
                // drifting temperatures: one line here, the numbers on hover.
                if nothing_to_heat(&sol.snapshot) {
                    ui.label(small(
                        NOTHING_TO_HEAT,
                        crate::theme::ui_palette().text_secondary,
                    ));
                } else if conv.verdict != novo_cfd::large::Verdict::Converged
                    || conv.lines.len() > 1
                {
                    warns.push((1, conv.headline.clone(), conv.lines.join("\n")));
                }
                let a = &sol.snapshot.accuracy;
                // The status line above already names the level.
                let headline = without_level_name(&a.headline, p.fidelity.label());
                if !headline.is_empty() {
                    super::window_help::add(ctx, headline);
                }
                // Warnings stay in view; the run's detailed notes fold away
                // so a short window is not cut off mid-sentence.
                for m in &sol.messages {
                    if is_enclosure_line(m) {
                        super::window_help::add(ctx, m.clone());
                    } else if m.starts_with(settings::MISFIT) {
                        warns.push((0, m.clone(), String::new()));
                    } else {
                        warns.push((3, m.clone(), String::new()));
                    }
                }
                // The headline fits the narrow panel; what it rests on is
                // on hover here and in full in the 3D Heat panel.
                if let Some((head, basis)) = sol.wire_notes.split_first() {
                    ui.label(small(head, crate::theme::ui_palette().text_secondary))
                        .on_hover_text(basis.join("\n\n"));
                }
                if !sol.snapshot.notes.is_empty() {
                    let pal = crate::theme::ui_palette();
                    let shown = sol.snapshot.notes.iter().take(4);
                    egui::CollapsingHeader::new(small(
                        &format!("Notes on this run ({})", shown.len()),
                        pal.text_secondary,
                    ))
                    .default_open(false)
                    .show(ui, |ui| {
                        for n in shown {
                            ui.label(small(n, pal.text_secondary));
                        }
                    });
                }
            }
        }
        if let Some((text, tip)) = one_warning(&warns) {
            let label = ui.label(small(&text, crate::theme::ui_palette().warning));
            if !tip.is_empty() {
                label.on_hover_text(tip);
            }
        }
    });
    // The whole panel, title bar and frame, is what the tour points at.
    if let Some(shown) = shown {
        super::cabinet::bar::note_rect(
            ctx,
            "heat.legend",
            "Heat legend",
            shown.response.rect,
            false,
        );
    }
}

#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod duct_slice_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod modes_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod progress_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod tests_enclosure_lines;
#[cfg(test)]
pub(in crate::app) mod three_d_tests;
#[cfg(test)]
mod time_tests;
#[cfg(test)]
mod whatif_tests;
#[cfg(test)]
mod wires_tests;

/// Width of the label column of the Setup rows in the Heat panel, so the fields of Door seal,
/// Fans inside and Shell start at the same x.
pub(in crate::app) const SETUP_LABEL_W: f32 = 96.0;

/// A label that takes the Setup label column, so the control after it lines up with the rows
/// above and below.
pub(in crate::app) fn setup_label(ui: &mut egui::Ui, text: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(SETUP_LABEL_W, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            // Claim the whole column: otherwise it shrinks to the text and the fields drift.
            ui.set_min_width(SETUP_LABEL_W);
            ui.label(text);
        },
    );
}

/// The heading of a group inside Setup (Vents and fans, Door seal, Fans inside, Shell): one
/// look and one gap above, with an optional muted note.
pub(in crate::app) fn setup_group(
    ui: &mut egui::Ui,
    title: &str,
    note: Option<&str>,
    extra: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    ui.add_space(8.0);
    let row = ui.horizontal_wrapped(|ui| {
        // The name takes the label column, so the button after it starts where the fields do.
        ui.allocate_ui_with_layout(
            egui::vec2(SETUP_LABEL_W, ui.spacing().interact_size.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(SETUP_LABEL_W);
                ui.label(egui::RichText::new(title).strong());
            },
        );
        extra(ui);
    });
    // The note has its own line: beside the button it broke in the middle.
    if let Some(note) = note {
        ui.label(
            egui::RichText::new(note)
                .small()
                .color(crate::theme::ui_palette().text_secondary),
        );
    }
    row.response
}

#[cfg(test)]
mod tests {
    use super::too_big;
    use super::*;

    #[test]
    fn the_preview_names_the_hottest_device_without_a_temperature() {
        let (head, detail) = likely_hottest_text("-U16");
        assert_eq!(head, "Likely hottest: -U16");
        assert!(!head.contains('°') && !detail.contains('°'));
    }

    #[test]
    fn the_legend_shows_one_warning_and_names_the_others_on_hover() {
        assert_eq!(one_warning(&[]), None);
        let warns = vec![
            (2, "2 devices have no loss data".to_owned(), String::new()),
            (0, "Out of date".to_owned(), String::new()),
            (1, "Not converged".to_owned(), "details".to_owned()),
        ];
        let (text, tip) = one_warning(&warns).unwrap();
        assert_eq!(text, "Out of date");
        assert!(tip.contains("Not converged") && tip.contains("no loss data"));
        let (text, tip) = one_warning(&warns[..1]).unwrap();
        assert_eq!(text, "2 devices have no loss data");
        assert_eq!(tip, "");
    }

    #[test]
    fn a_short_bar_drops_ticks_until_the_labels_are_apart() {
        let r = novo_heatview::range::Range { lo: 35.0, hi: 60.0 };
        let all = range::ticks(r);
        assert!(all.len() >= 5);
        let kept = thin_ticks(all.clone(), r, 30.0, TICK_GAP);
        assert!(kept.len() < all.len() && !kept.is_empty());
        let gap = |a: f64, b: f64| (r.t(b) - r.t(a)) * 30.0;
        assert!(kept.windows(2).all(|w| gap(w[0], w[1]) >= TICK_GAP));
        // A tall bar keeps every tick.
        assert_eq!(thin_ticks(all.clone(), r, 180.0, TICK_GAP), all);
    }

    fn solution_with_id(id: u64) -> Arc<Solution> {
        Arc::new(Solution {
            snapshot: Arc::new(crate::app::heat::three_d_tests::snapshot()),
            id,
            scenario_key: 0,
            layout_key: 0,
            ambient: 35.0,
            plate: [0.0, 0.0, 600.0, 800.0],
            messages: Vec::new(),
            enclosure: None,
            duct_loss_w: 0.0,
            wire_notes: Vec::new(),
            heat_up_frame: false,
        })
    }

    #[test]
    fn each_snapshot_of_a_run_has_its_own_id_so_the_picture_refreshes() {
        // Coarse, then Medium, then Fine publish one snapshot each with the next id;
        // the drawn picture is cached by that id, so a new level is never drawn from
        // the cache of the one before it.
        let mut input = input();
        input.solution = Some(solution_with_id(1));
        let coarse = key(&input);
        assert_eq!(key(&input), coarse, "the same snapshot keeps its cache");
        input.solution = Some(solution_with_id(2));
        let medium = key(&input);
        assert_ne!(coarse, medium);
        input.solution = Some(solution_with_id(3));
        assert_ne!(medium, key(&input));
        // The kept result A is part of the key too.
        input.kept = Some(solution_with_id(1));
        let with_a = key(&input);
        input.kept = Some(solution_with_id(4));
        assert_ne!(with_a, key(&input));
    }

    #[test]
    fn a_converged_result_shows_its_heat_balance_and_others_do_not() {
        let mut snap = crate::app::heat::three_d_tests::snapshot();
        snap.progress.converged = true;
        snap.progress.energy_balance_rel = -0.0123;
        assert_eq!(
            balance_line(&snap).as_deref(),
            Some("Heat balance 1.2 % off")
        );
        snap.progress.converged = false;
        assert_eq!(balance_line(&snap), None);
        snap.progress.converged = true;
        snap.progress.energy_balance_rel = f64::NAN;
        assert_eq!(balance_line(&snap), None);
    }

    fn input() -> Input {
        Input {
            plate: (600.0, 800.0),
            ambient: 35.0,
            items: vec![
                Item {
                    id: 1,
                    tag: "-U1".into(),
                    x: 100.0,
                    y: 100.0,
                    w: 150.0,
                    h: 200.0,
                    loss_w: 80.0,
                    loss_known: true,
                    loss_estimated: false,
                    loss_unconfirmed: false,
                },
                Item {
                    id: 2,
                    tag: "-K1".into(),
                    x: 350.0,
                    y: 100.0,
                    w: 45.0,
                    h: 90.0,
                    loss_w: 2.0,
                    loss_known: true,
                    loss_estimated: false,
                    loss_unconfirmed: false,
                },
            ],
            solution: None,
            kept: None,
            air_rise_k: None,
        }
    }

    #[test]
    fn a_preview_beside_cannot_simulate_shows_no_numbers() {
        let preview = build(&input());
        let mut state = HeatState::new();
        assert!(!state.preview_cannot_simulate(&preview), "no notice yet");
        state.fail("Cannot simulate: the enclosure size is not set".into());
        assert!(state.preview_cannot_simulate(&preview));
        state.fail("The simulation failed: x".into());
        assert!(
            !state.preview_cannot_simulate(&preview),
            "other notices keep the cards"
        );
    }

    #[test]
    fn a_hot_spot_card_keeps_clear_of_a_badge() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0));
        let at = Pos2::new(300.0, 300.0);
        let size = Vec2::new(210.0, 34.0);
        let free = place_card(at, size, canvas, &[], &[]);
        // A badge pill where the card would go.
        let badge = Rect::from_min_size(free.min + Vec2::new(10.0, 6.0), Vec2::new(90.0, 20.0));
        let card = place_card(at, size, canvas, &[], &[badge]);
        assert!(!card.intersects(badge), "{card:?} covers {badge:?}");
        assert!(canvas.contains_rect(card));
    }

    #[test]
    fn a_hot_spot_card_moves_off_the_device_it_would_cover() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let size = Vec2::new(210.0, 34.0);
        let at = Pos2::new(300.0, 300.0);
        // A device sits where the usual right-above card would go.
        let device = Rect::from_min_size(Pos2::new(310.0, 250.0), Vec2::new(220.0, 60.0));
        let card = place_card(at, size, canvas, &[device], &[]);
        assert!(!card.intersects(device), "{card:?} covers {device:?}");
        assert!(canvas.contains_rect(card));
    }

    #[test]
    fn hot_spot_cards_stay_apart_and_inside_the_canvas() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let size = Vec2::new(210.0, 34.0);
        let mut placed = Vec::new();
        // Three peaks in the top-left corner, where cards used to stack on devices.
        for at in [
            Pos2::new(5.0, 4.0),
            Pos2::new(12.0, 10.0),
            Pos2::new(20.0, 6.0),
        ] {
            let card = place_card(at, size, canvas, &[], &placed);
            assert!(canvas.contains_rect(card), "{card:?} leaves the canvas");
            assert!(placed.iter().all(|q: &Rect| !q.intersects(card)));
            placed.push(card);
        }
    }

    #[test]
    fn the_level_is_named_once() {
        assert_eq!(
            without_level_name(
                "Coarse 3D Coarse grid: shows where the heat goes.",
                "Coarse 3D"
            ),
            "Shows where the heat goes."
        );
        assert_eq!(
            without_level_name("Coarse grid: a first look.", "Coarse 3D"),
            "A first look."
        );
        assert_eq!(
            without_level_name("Validated against a plate.", "Fine 3D"),
            "Validated against a plate."
        );
    }

    #[test]
    fn a_card_keeps_clear_of_an_earlier_leader_line() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let size = Vec2::new(210.0, 34.0);
        let first_at = Pos2::new(300.0, 300.0);
        let first = place_card(first_at, size, canvas, &[], &[]);
        let leader = Rect::from_two_pos(first_at, nearest_edge_point(first, first_at)).expand(1.0);
        let placed = [first, leader];
        // A second peak right beside the first one's leader.
        let second = place_card(Pos2::new(310.0, 310.0), size, canvas, &[], &placed);
        assert!(!second.intersects(leader));
        assert!(!second.intersects(first));
    }

    #[test]
    fn on_a_free_canvas_the_card_keeps_its_usual_place() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let at = Pos2::new(300.0, 300.0);
        let card = place_card(at, Vec2::new(210.0, 34.0), canvas, &[], &[]);
        assert_eq!(card.min, at + Vec2::new(14.0, -30.0));
    }

    #[test]
    fn the_view_builds_from_devices() {
        let c = build(&input());
        assert!(c.range.hi > c.range.lo);
        assert!(!c.contours.is_empty());
        assert!(!c.peaks.is_empty());
        assert!(!c.streams.is_empty());
        assert!(c.smooth.extent().is_some());
    }

    #[test]
    fn the_cache_key_follows_the_layout() {
        let a = input();
        let mut b = input();
        assert_eq!(key(&a), key(&b));
        b.items[0].x += 10.0;
        assert_ne!(key(&a), key(&b));
        b.items[0].x -= 10.0;
        b.items[0].loss_w += 1.0;
        assert_ne!(key(&a), key(&b));
    }

    #[test]
    fn ambient_is_part_of_the_key_and_the_scene() {
        let a = input();
        let mut b = input();
        b.ambient = 45.0;
        assert_ne!(key(&a), key(&b));
        assert_eq!(build(&b).ambient, 45.0);
    }

    #[test]
    fn the_field_waits_for_a_drag_to_end() {
        let mut state = HeatState::new();
        let mut i = input();
        assert!(state.refresh(&i, false));
        let first = state.cache.as_ref().unwrap().key;
        i.items[0].x += 20.0;
        state.refresh(&i, true);
        assert_eq!(
            state.cache.as_ref().unwrap().key,
            first,
            "kept while dragging"
        );
        state.refresh(&i, false);
        assert_ne!(
            state.cache.as_ref().unwrap().key,
            first,
            "rebuilt on release"
        );
    }

    #[test]
    fn layer_commands_switch_the_view_on() {
        let mut s = HeatState::new();
        s.command("heat.toggle");
        assert!(s.on);
        s.command("heat.toggle");
        assert!(!s.on);
        s.command("heat.airflow");
        assert!(s.on && s.airflow);
        s.command("heat.airflow");
        assert!(!s.airflow);
        s.on = false;
        s.command("heat.contours");
        assert!(s.on && s.contours);
    }

    #[test]
    fn peaks_are_named_after_the_nearest_device() {
        let c = build(&input());
        assert_eq!(c.peaks[0].1, "-U1");
    }

    #[test]
    fn the_drive_runs_hotter_than_the_relay() {
        let i = input();
        let c = build(&i);
        assert!(device_temp(&c, &i.items[0]) > device_temp(&c, &i.items[1]));
    }

    #[test]
    fn estimated_losses_get_a_note_and_maker_losses_do_not() {
        let mut i = input();
        assert_eq!(estimate_note(&i), None);
        i.items[0].loss_estimated = true;
        assert_eq!(
            estimate_note(&i).as_deref(),
            Some("1 of 2 loss figures are planning estimates; check them against maker data.")
        );
        // A device without a loss figure is not counted either way.
        i.items[0].loss_known = false;
        assert_eq!(estimate_note(&i), None);
    }

    /// A scenario matching `input()`: a 700 x 900 x 300 mm interior, the
    /// plate 600 x 800 at (50, 50).
    fn scenario() -> novo_thermal::Scenario {
        use novo_layout::Rect;
        use novo_layout::sizing::{Installation, Material};
        use novo_thermal::{Device as D, Enclosure, Params, Scenario};
        let dev = |id, x, y, w, h, loss_w| D {
            id,
            footprint: Rect { x, y, w, h },
            height_mm: Some(80.0),
            loss_w,
            rated_max_ambient_c: None,
            rated_max_surface_c: Some(70.0),
            heat_capacity_j_per_k: None,
        };
        Scenario {
            enclosure: Enclosure {
                width_mm: 704.0,
                height_mm: 904.0,
                depth_mm: 304.0,
                wall_mm: 2.0,
                material: Material::Steel,
                installation: Installation::Wall,
                plate: Rect {
                    x: 50.0,
                    y: 50.0,
                    w: 600.0,
                    h: 800.0,
                },
            },
            ambient_c: 35.0,
            devices: vec![
                dev(1, 150.0, 150.0, 150.0, 200.0, 80.0),
                dev(2, 400.0, 150.0, 45.0, 90.0, 2.0),
            ],
            obstacles: Vec::new(),
            vents: Vec::new(),
            fans: Vec::new(),
            params: Params::default(),
        }
    }

    fn meta(i: &Input) -> Meta {
        Meta {
            scenario_key: crate::app::heat::live::scenario_key(&scenario()),
            layout_key: layout_key(i),
            ambient: i.ambient,
            plate: [50.0, 50.0, 600.0, 800.0],
            messages: vec!["1 device has no loss data".into()],
            enclosure: None,
            duct_loss_w: 0.0,
            wire_notes: Vec::new(),
        }
    }

    fn run_to_end(state: &mut HeatState) {
        let ctx = egui::Context::default();
        for _ in 0..600 {
            state.poll(&ctx);
            if !state.running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the run did not finish");
    }

    #[test]
    fn a_run_replaces_the_synthetic_field_with_the_result() {
        let mut state = HeatState::new();
        let mut i = input();
        state.start(scenario(), meta(&i));
        assert!(state.running());
        run_to_end(&mut state);
        assert!(state.notice.is_none(), "{:?}", state.notice);
        i.solution = state.solution();
        let sol = i.solution.clone().expect("a result");
        assert!(sol.snapshot.is_consistent());
        let c = build(&i);
        assert!(matches!(c.source, Source::Solved(_)));
        assert!(!c.contours.is_empty());
        assert_eq!(c.size, (600.0, 800.0));
        // The badge reads the solver's surface temperature of the device.
        let want = sol.snapshot.devices.iter().find(|d| d.id == 1).unwrap();
        assert_eq!(device_temp(&c, &i.items[0]), want.surface_c);
        assert!(reading(&c, &i.items[0]).margin_k.is_some());
        // The drive is hotter than the relay in the solved picture too.
        assert!(device_temp(&c, &i.items[0]) > device_temp(&c, &i.items[1]));
    }

    /// A solver that never looks at the cancel flag, as one stuck in a step.
    struct Deaf;

    impl novo_cfd::Solver for Deaf {
        fn solve(
            &self,
            _: &novo_thermal::Scenario,
            _: novo_cfd::Fidelity,
            _: &novo_cfd::Control,
            _: &mut dyn FnMut(&novo_cfd::CfdSnapshot),
        ) -> Result<novo_cfd::CfdSnapshot, novo_cfd::CfdError> {
            std::thread::sleep(std::time::Duration::from_secs(20));
            Err(novo_cfd::CfdError::Cancelled)
        }
    }

    #[test]
    fn cancel_gives_the_controls_back_even_when_the_worker_does_not_stop() {
        let mut state = HeatState::new();
        state.set_solver_for_test(Arc::new(Deaf));
        state.cancel_grace = std::time::Duration::from_millis(100);
        let i = input();
        state.start(scenario(), meta(&i));
        let ctx = egui::Context::default();
        state.poll(&ctx);
        assert!(state.running() && !state.stopping());
        state.cancel();
        assert!(state.stopping(), "Cancel was pressed: it says so at once");
        std::thread::sleep(std::time::Duration::from_millis(150));
        state.poll(&ctx);
        assert!(!state.running(), "the run was let go");
        assert!(!state.stopping());
        assert!(
            state
                .notice
                .as_deref()
                .is_some_and(|n| n == "Stopped: no result yet"),
            "no result exists, so it says so: {:?}",
            state.notice
        );
    }

    #[test]
    fn no_loss_data_means_no_field_and_a_known_loss_brings_it_back() {
        let mut i = input();
        for item in &mut i.items {
            item.loss_known = false;
        }
        let state = HeatState::new();
        let c = build(&i);
        assert!(state.no_data(&c, &i), "nothing known: no picture");
        // The planning figures of unknown devices do not heat the preview.
        let hottest = |c: &Cache| c.smooth.values.iter().cloned().fold(f32::MIN, f32::max);
        let unknown_peak = hottest(&c);
        i.items[0].loss_known = true;
        let c = build(&i);
        assert!(!state.no_data(&c, &i));
        assert!(hottest(&c) > unknown_peak + 1.0);
    }

    #[test]
    fn an_enclosure_over_the_limit_is_too_big_and_a_normal_one_is_not() {
        let mut e = novo_thermal::Enclosure {
            width_mm: 800.0,
            height_mm: 2000.0,
            depth_mm: 400.0,
            wall_mm: 2.0,
            material: novo_layout::sizing::Material::Steel,
            installation: novo_layout::sizing::Installation::Wall,
            plate: novo_layout::Rect {
                x: 0.0,
                y: 0.0,
                w: 700.0,
                h: 1900.0,
            },
        };
        assert!(!too_big(&e));
        e.height_mm = 25_000.0;
        assert!(too_big(&e));
    }

    #[test]
    fn a_cannot_simulate_line_goes_once_the_cabinet_can_be_simulated() {
        let mut state = HeatState::new();
        state.fail(
            "Cannot simulate: the enclosure interior (width, height, depth) is not set".into(),
        );
        state.clear_cannot_simulate();
        assert!(state.notice.is_none());
        // Other lines stay.
        state.fail("The simulation failed: x".into());
        state.clear_cannot_simulate();
        assert!(state.notice.is_some());
    }

    #[test]
    fn a_result_is_out_of_date_when_the_layout_moves() {
        let mut i = input();
        let m = meta(&i);
        i.items[0].x += 20.0;
        assert_ne!(m.layout_key, layout_key(&i));
    }

    #[test]
    fn simulate_command_asks_for_a_run_once() {
        let mut s = HeatState::new();
        s.command("heat.simulate");
        assert!(s.on);
        assert!(s.take_request());
        assert!(!s.take_request());
    }

    #[test]
    fn a_second_start_is_ignored_while_running() {
        let mut state = HeatState::new();
        let i = input();
        state.start(scenario(), meta(&i));
        let runs = state.runs;
        state.start(scenario(), meta(&i));
        assert_eq!(state.runs, runs);
        run_to_end(&mut state);
    }

    #[test]
    fn devices_without_loss_data_are_counted_not_summed() {
        let mut i = input();
        i.items[1].loss_known = false;
        i.items[1].loss_w = 0.0;
        assert_eq!(totals(&i), (80.0, 1, 1));
        assert_eq!(totals(&input()), (82.0, 2, 0));
        // No figure anywhere: a positive zero, never "-0 W".
        for item in &mut i.items {
            item.loss_known = false;
            item.loss_w = 0.0;
        }
        let (total, with_data, _) = totals(&i);
        assert_eq!(with_data, 0);
        assert_eq!(format!("{total:.0}"), "0");
        // Knowing a loss changes the picture's cache key.
        assert_ne!(layout_key(&i), layout_key(&input()));
    }

    #[test]
    fn a_result_nobody_validated_is_never_just_converged() {
        let mut state = HeatState::new();
        let i = input();
        state.start(scenario(), meta(&i));
        run_to_end(&mut state);
        let sol = state.solution().unwrap();
        let p = &sol.snapshot.progress;
        assert!(status_label(p, false).ends_with("not validated"));
        assert!(status_label(p, true).ends_with("converged"));
    }

    #[test]
    fn the_legend_words_the_heat_lesson_quotes_are_the_legends() {
        let lesson = include_str!("../../../../../assets/lessons/heat-and-sizing/lesson.toml");
        // A real run's verdict starts with the word the lesson names for its tone, and the lesson
        // names all three tones.
        let mut state = HeatState::new();
        let i = input();
        state.start(scenario(), meta(&i));
        run_to_end(&mut state);
        let snap = &state.solution().unwrap().snapshot;
        let v = verdict::verdict(snap, &|id| format!("D{id}"))
            .expect("a finished run with devices has a verdict");
        let word = match v.tone {
            verdict::Tone::Fine => "Fine",
            verdict::Tone::Tight => "Tight",
            verdict::Tone::TooHot => "Too hot",
            verdict::Tone::Unknown => panic!("the fixture run has nothing to judge"),
        };
        assert!(v.lead.starts_with(word), "the verdict reads: {}", v.text());
        for said in ["Fine", "Tight", "Too hot"] {
            assert!(
                lesson.contains(&format!("**{said}**")),
                "the lesson does not quote: {said}"
            );
        }
        // The plate card the lesson names for the drive U1.
        let (head, _) = peak_text("U1", 131.0, 100.0, None);
        assert_eq!(head, "Plate by U1  131 °C");
        assert!(lesson.contains("**Plate by U1**"));
        // Words only the panels draw (checked against their source: no function builds them).
        assert!(lesson.contains("**Preliminary**"));
        assert!(include_str!("../view3d/heat_view.rs").contains("\"Preliminary: \""));
        assert!(lesson.contains("**Where each device's heat goes**"));
        assert!(
            include_str!("../view3d/heat_view.rs")
                .contains("CollapsingHeader::new(\"Where each device's heat goes\")")
        );
        assert!(!lesson.contains("Preview model from the part losses"));
    }

    #[test]
    fn a_cooler_second_run_shows_as_a_negative_difference() {
        let mut state = HeatState::new();
        let mut i = input();
        state.start(scenario(), meta(&i));
        run_to_end(&mut state);
        state.keep();
        assert!(state.kept().is_some());
        let mut cooler = scenario();
        cooler.devices[0].loss_w = 10.0;
        state.start(cooler, meta(&i));
        run_to_end(&mut state);
        i.solution = state.solution();
        i.kept = state.kept();
        let c = build(&i);
        let d = c.diff.as_ref().expect("a difference");
        let (lo, hi) = d.field.extent().unwrap();
        assert!(lo < -0.1 && hi < 0.5, "cooler everywhere: {lo} {hi}");
        assert_eq!(d.rows[0].id, 1, "the drive changed most");
        assert!(d.rows[0].delta() < 0.0);
        assert!(d.verdict.contains('→'), "{}", d.verdict);
        // Δ is only drawn when switched on.
        assert!(state.delta_diff(&c).is_none());
        state.delta = true;
        assert!(state.delta_diff(&c).is_some());
    }

    #[test]
    fn comparing_a_result_with_itself_has_no_difference() {
        let mut state = HeatState::new();
        let mut i = input();
        state.start(scenario(), meta(&i));
        run_to_end(&mut state);
        state.keep();
        i.solution = state.solution();
        i.kept = state.kept();
        assert!(build(&i).diff.is_none());
        state.clear_kept();
        assert!(state.kept().is_none() && !state.delta);
    }

    #[test]
    fn difference_colours_run_cool_to_hot() {
        let cold = crate::app::heat::compare::colour(-5.0, 5.0);
        let hot = crate::app::heat::compare::colour(5.0, 5.0);
        assert!(cold[2] > cold[0], "cooler is blue-ish {cold:?}");
        assert!(hot[0] > hot[2], "hotter is red-ish {hot:?}");
        assert_eq!(
            crate::app::heat::compare::colour(f32::NAN, 5.0),
            crate::app::heat::compare::colour(0.0, 5.0)
        );
    }

    #[test]
    fn wipe_and_delta_exclude_each_other() {
        let mut state = HeatState::new();
        let mut i = input();
        state.start(scenario(), meta(&i));
        run_to_end(&mut state);
        state.keep();
        let mut cooler = scenario();
        cooler.devices[0].loss_w = 10.0;
        state.start(cooler, meta(&i));
        run_to_end(&mut state);
        i.solution = state.solution();
        i.kept = state.kept();
        let c = build(&i);
        state.wipe = true;
        assert!(state.wipe_diff(&c).is_some());
        state.delta = true;
        assert!(state.wipe_diff(&c).is_none(), "Δ wins when both are set");
        // A is hotter than B at the drive: the two plates differ.
        let d = c.diff.as_ref().unwrap();
        assert!(d.a_plate.extent().unwrap().1 > c.smooth.extent().unwrap().1);
        state.clear_kept();
        assert!(!state.wipe && !state.delta);
    }

    #[test]
    fn side_excludes_the_other_modes_and_asks_for_a_fit() {
        let mut s = HeatState::new();
        assert!(!s.take_fit());
        s.set_side(true);
        assert!(s.side && s.take_fit() && !s.take_fit());
        assert_eq!(s.extent_mm(600.0), 1280.0);
        s.set_side(true);
        assert!(!s.take_fit(), "no change, no refit");
        s.clear_kept();
        assert!(!s.side && s.take_fit(), "leaving Side refits too");
        assert_eq!(s.extent_mm(600.0), 600.0);
    }

    #[test]
    fn a_hot_spot_card_names_the_plate_and_the_device_when_they_differ() {
        let (head, detail) = peak_text("F1", 47.0, 36.0, Some(55.0));
        assert_eq!(head, "Plate by F1  47 °C");
        assert_eq!(detail, "+11 K on the plate mean · device 55 °C");
        let (_, same) = peak_text("F1", 47.0, 36.0, Some(47.4));
        assert_eq!(same, "+11 K on the plate mean");
        assert_eq!(peak_text("", 47.0, 36.0, None).0, "47 °C");
    }

    #[test]
    fn the_legend_stays_on_a_short_canvas() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0));
        // The canvas under a toolbar, as short as a 768 pixel laptop leaves it.
        let canvas = Rect::from_min_size(Pos2::new(0.0, 160.0), Vec2::new(900.0, 260.0));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut inp = input();
        for item in &mut inp.items {
            item.loss_estimated = true;
        }
        let cache = build(&inp);
        for _ in 0..2 {
            let mut out = ctx.run_ui(raw.clone(), |ui| {
                legend(ui.ctx(), canvas, &cache, &inp, true);
            });
            out.textures_delta.clear();
        }
        let card = ctx
            .memory(|m| m.area_rect(crate::app::panel::id("heat_legend")))
            .expect("legend drawn");
        assert!(
            card.bottom() <= canvas.bottom() && card.top() >= canvas.top(),
            "{card:?} leaves the canvas {canvas:?}"
        );
    }

    #[test]
    fn an_enclosure_over_twenty_metres_is_too_big_to_simulate() {
        let mut e = novo_thermal::Enclosure {
            width_mm: 1000.0,
            height_mm: 2000.0,
            depth_mm: 300.0,
            wall_mm: 2.0,
            material: novo_layout::sizing::Material::Steel,
            installation: novo_layout::sizing::Installation::Wall,
            plate: novo_layout::Rect {
                x: 0.0,
                y: 0.0,
                w: 800.0,
                h: 1800.0,
            },
        };
        assert!(!too_big(&e));
        e.height_mm = 25_000.0;
        assert!(too_big(&e));
        e.height_mm = f64::NAN;
        assert!(too_big(&e));
    }
}
