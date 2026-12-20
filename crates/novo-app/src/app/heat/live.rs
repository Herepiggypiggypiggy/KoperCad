//! The heat result follows the cabinet. Every frame the Cabinet and 3D views
//! hand over the project; when the thermal scenario of the enclosure
//! differs from the one the shown result solved (a device moved, turned,
//! deleted or placed, a rail or duct edited, a loss changed), the result is
//! marked out of date at once. With auto re-solve on, a run for the new
//! scenario starts once the edits have been quiet for a moment; a run still
//! going for the old scenario is cancelled first. The run climbs Coarse,
//! Medium, Fine, so the first picture is a quick preview and the last one
//! the proper result.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use eframe::egui;
use novo_core::{Project, StructureId};
use novo_theme::tokens as t;
use novo_thermal::Scenario;
use novo_thermal::bridge::{BridgeOptions, scenario_from_project};

use crate::app::heat::run::Solution;
use crate::app::heat::{HeatState, Meta};

/// Quiet time after the last edit before an automatic run starts, s.
const DEBOUNCE_S: f64 = 0.4;
/// Cabinets with more devices than this start with auto re-solve off.
const AUTO_DEVICES: usize = 40;

/// Identity of a scenario for "same cabinet": a hash of its exact contents,
/// so floats never need to compare equal to themselves.
pub(in crate::app) fn scenario_key(s: &Scenario) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{s:?}").hash(&mut h);
    h.finish()
}

/// What the project gave at one revision.
struct Current {
    key: (StructureId, u64, u64, u64),
    /// `None` when the bridge cannot build one (no plate).
    scenario: Option<Arc<Scenario>>,
    scenario_key: u64,
    plate: [f64; 4],
    ambient: f64,
    messages: Vec<String>,
    wire_notes: Vec<String>,
}

#[derive(Default)]
pub(in crate::app) struct Live {
    /// The user's choice; `None` follows the cabinet size.
    auto: Option<bool>,
    current: Option<Current>,
    /// Time of the last change of the scenario, egui seconds.
    changed_at: f64,
    stale: bool,
    /// The running run was cancelled because the cabinet changed.
    superseded: bool,
    /// A run was cancelled for the edited cabinet and none has replaced it
    /// yet, even when it left no result behind.
    rerun: bool,
    /// The scenario a run was last started for, by key. An automatic run is
    /// not started again for it, so a failed or stopped run is not retried
    /// every frame.
    started_for: Option<u64>,
    /// The scenario the user pressed Cancel for: no automatic run starts for
    /// it again (a cancel that raced with "the cabinet changed, start anew"
    /// used to be undone by that restart). An edit changes the key and the
    /// automatic runs go on; so does pressing Simulate.
    held_for: Option<u64>,
    devices: usize,
}

impl Live {
    pub(in crate::app) fn auto_on(&self) -> bool {
        self.auto.unwrap_or(self.devices <= AUTO_DEVICES)
    }

    pub(in crate::app) fn set_auto(&mut self, on: bool) {
        self.auto = Some(on);
    }

    /// The scenario the project gives now, when it is the one with this key
    /// (the cabinet shell of a result is read from it).
    pub(in crate::app) fn scenario_for(&self, key: u64) -> Option<Arc<Scenario>> {
        let c = self.current.as_ref()?;
        (c.scenario_key == key)
            .then(|| c.scenario.clone())
            .flatten()
    }

    pub(in crate::app) fn is_stale(&self) -> bool {
        self.stale
    }

    /// Key of the cabinet's thermal scenario at the last frame, if it has one.
    pub(in crate::app) fn current_scenario_key(&self) -> Option<u64> {
        self.current.as_ref().map(|c| c.scenario_key)
    }

    /// The project revision the last Cabinet or 3D frame handed over, if any.
    pub(in crate::app) fn synced_revision(&self) -> Option<u64> {
        self.current.as_ref().map(|c| c.key.1)
    }

    /// True once after a run was cancelled for the edited cabinet.
    pub(in crate::app) fn take_superseded(&mut self) -> bool {
        std::mem::take(&mut self.superseded)
    }

    /// A run starts: nothing superseded or owed any more.
    pub(in crate::app) fn clear_superseded(&mut self) {
        self.superseded = false;
        self.rerun = false;
    }

    /// Whether `sol` no longer matches the cabinet. Without a scenario to
    /// compare (before the first sync) the layout key of the Cabinet view
    /// decides.
    pub(in crate::app) fn out_of_date(&self, sol: &Solution, layout_key: u64) -> bool {
        match self.current.as_ref().filter(|c| c.scenario.is_some()) {
            Some(now) => sol.scenario_key != now.scenario_key,
            None => sol.layout_key != layout_key,
        }
    }
}

impl HeatState {
    /// Mean air rise over ambient of the cabinet as the quick lumped model
    /// gives it, K (an estimate). It scales the preview to the enclosure's
    /// size. Solved on a worker thread; `None` until the first answer.
    pub(in crate::app) fn preview_air_rise(&mut self, ctx: &egui::Context) -> Option<f64> {
        let (scenario, key) = self.current_scenario()?;
        self.preview_air.get(key, &scenario, ctx)
    }

    /// The scenario of the cabinet as the Heat view follows it now, with its
    /// key. `None` when the bridge cannot build one.
    pub(in crate::app) fn current_scenario(&self) -> Option<(Arc<Scenario>, u64)> {
        let c = self.live.current.as_ref()?;
        Some((c.scenario.clone()?, c.scenario_key))
    }

    /// Follows the project: marks the result out of date and, with auto on,
    /// re-solves. Cheap when the project revision did not change. `dragging`
    /// holds the automatic start back while a device is in the pointer's
    /// hand.
    pub(in crate::app) fn sync_live(
        &mut self,
        project: &Project,
        structure: StructureId,
        ambient: f64,
        dragging: bool,
        now: f64,
        ctx: &egui::Context,
    ) {
        // The cooling selection follows the chosen enclosure of this cabinet
        // (the Cabinet and the 3D view both come through here).
        self.set_spec(
            project
                .get::<novo_core::Structure>(structure)
                .map(|st| novo_layout::spec::EnclosureSpec::read(&st.properties)),
        );
        // The vents of the settings are part of the cabinet being solved.
        let vents = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{:?}{:?}", self.settings.vents, self.settings.inside).hash(&mut h);
            h.finish()
        };
        let key = (
            structure,
            project.revision() ^ (self.machine << 40),
            ambient.to_bits(),
            vents,
        );
        if self.live.current.as_ref().map(|c| c.key) != Some(key) {
            let wires = crate::app::heat::wires::wire_heat(project, structure);
            let options = BridgeOptions {
                ambient_c: ambient,
                duct_loss_w: wires.by_duct.clone(),
                ..Default::default()
            };
            let built = scenario_from_project(project, structure, &options)
                .ok()
                .map(|mut b| {
                    self.settings.apply(&mut b.scenario);
                    b
                });
            let (scenario, plate, messages) = match built {
                Some(b) => {
                    let p = b.scenario.enclosure.plate;
                    (
                        Some(Arc::new(b.scenario)),
                        [p.x, p.y, p.w, p.h],
                        b.report.messages_with_enclosure(),
                    )
                }
                None => (None, [0.0; 4], Vec::new()),
            };
            let before = self.live.current.as_ref().and_then(|c| c.scenario.clone());
            if before.as_deref() != scenario.as_deref() {
                self.live.changed_at = now;
            }
            self.live.devices = scenario.as_ref().map_or(0, |s| s.devices.len());
            self.cooling.parts = novo_thermal::cooling::products_from_project(project);
            let scenario_key = scenario.as_deref().map_or(0, scenario_key);
            self.live.current = Some(Current {
                key,
                scenario,
                scenario_key,
                plate,
                ambient,
                messages,
                wire_notes: wires.notes.clone(),
            });
        }
        let Some(cur) = self.live.current.as_ref() else {
            return;
        };
        if cur.scenario.is_none() {
            self.live.stale = false;
            return;
        }
        // The enclosure was sized (or whatever else was missing was given):
        // the "Cannot simulate" line is out of date before Simulate is pressed.
        let now_key = cur.scenario_key;
        // An enclosure over the engine's limit stays refused: its line stays.
        let too_big = cur
            .scenario
            .as_ref()
            .is_some_and(|s| crate::app::heat::too_big(&s.enclosure));
        if !too_big {
            self.clear_cannot_simulate();
        }
        let stale = self.solution().is_some_and(|s| s.scenario_key != now_key);
        let run_old = self
            .pending
            .as_ref()
            .is_some_and(|m| m.scenario_key != now_key);
        self.live.stale = stale;
        // Nothing solved yet and nothing running: with Auto on the first run
        // starts by itself (started_for keeps a failed one from repeating).
        // A saved summary of this very cabinet (a reopened project) stands until
        // Simulate or a change of the cabinet gives a new result.
        let saved_here = self
            .saved
            .as_ref()
            .is_some_and(|s| s.scenario_key == now_key);
        let first = self.solution().is_none()
            && self.pending.is_none()
            && self.run.is_none()
            && !saved_here;
        // An enclosure over the engine's limit is refused by Simulate with its
        // line; the automatic run must not try it either.
        if !self.live.auto_on()
            || too_big
            || !(stale || run_old || self.live.rerun || first)
            || self.live.held_for == Some(now_key)
        {
            return;
        }
        if run_old {
            // Superseded: stop it; the next frames start the new one.
            if !self.live.superseded {
                self.live.superseded = true;
                self.live.rerun = true;
                self.cancel();
            }
            return;
        }
        if self.run.is_some() || dragging || self.live.started_for == Some(now_key) {
            return;
        }
        let wait = DEBOUNCE_S - (now - self.live.changed_at);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        self.start_current();
    }

    /// Cancel pressed by the user: stops the run and keeps the automatic
    /// start from replacing it for this cabinet as it stands.
    pub(in crate::app) fn cancel_by_user(&mut self) {
        self.live.held_for = self.live.current.as_ref().map(|c| c.scenario_key);
        self.live.rerun = false;
        self.cancel();
    }

    /// Starts a run for the cabinet as the last sync saw it (the Simulate
    /// button of the 3D view). Does nothing while one runs.
    pub(in crate::app) fn start_current(&mut self) {
        let Some(cur) = self.live.current.as_ref() else {
            return;
        };
        let Some(scenario) = cur.scenario.clone() else {
            self.fail("Open an enclosure with a mounting plate to simulate".into());
            return;
        };
        self.live.started_for = Some(cur.scenario_key);
        self.live.held_for = None;
        let meta = Meta {
            scenario_key: cur.scenario_key,
            layout_key: 0,
            ambient: cur.ambient,
            plate: cur.plate,
            messages: cur.messages.clone(),
            enclosure: Some(scenario.enclosure.clone()),
            duct_loss_w: crate::app::heat::cooling::duct_loss_w(&scenario),
            wire_notes: cur.wire_notes.clone(),
        };
        let top = self.settings.top;
        self.start_to((*scenario).clone(), meta, top);
    }
}

/// "Out of date" chip and the auto re-solve switch, in the Heat strips of
/// the Cabinet and the 3D view.
pub(in crate::app) fn controls(ui: &mut egui::Ui, state: &mut HeatState, chip: bool) {
    if chip && state.live.is_stale() {
        let text = if state.running() && state.live.auto_on() {
            "Out of date: the cabinet changed, solving again"
        } else if state.live.auto_on() {
            "Out of date: the cabinet changed"
        } else {
            "Out of date: the cabinet changed, press Simulate"
        };
        ui.label(egui::RichText::new(text).small().strong().color(t::WARNING));
    }
    let mut auto = state.live.auto_on();
    if ui
        .checkbox(&mut auto, "Auto")
        .on_hover_text(
            "Solve again by itself when devices, rails or ducts change \
             (coarse preview first, then the full result)",
        )
        .changed()
    {
        state.live.set_auto(auto);
    }
}
