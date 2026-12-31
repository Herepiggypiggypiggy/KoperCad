//! The 3D workspace (docs/design/3d-view.md): the cabinet drawn from the same
//! plate, rails, ducts and placements the Cabinet canvas edits. Read only:
//! the scene is built again from the project whenever it changes.

pub(in crate::app) mod align;
pub(in crate::app) mod build_order;
pub(in crate::app) mod controls;
pub(in crate::app) mod drag_gaps;
pub(in crate::app) mod duct_fill;
pub(in crate::app) mod duplicate;
mod entries;
pub(in crate::app) mod flags;
pub(in crate::app) mod ground;
pub(in crate::app) mod heat_labels;
pub(in crate::app) mod heat_view;
pub(in crate::app) mod hints;
pub(in crate::app) mod measure;
pub(in crate::app) mod models;
pub(in crate::app) mod moves;
pub(in crate::app) mod nudge;
pub(in crate::app) mod options;
pub(in crate::app) mod pins;
pub(in crate::app) mod place;
pub(in crate::app) mod prefs;
pub(in crate::app) mod rail;
pub(in crate::app) mod run_checks;
pub(in crate::app) mod runs;
pub(in crate::app) mod scene_job;
pub(in crate::app) mod stats;
pub(in crate::app) mod surface_devices;
pub(in crate::app) mod surfaces;
pub(in crate::app) mod tip;
pub(in crate::app) mod vents;
pub(in crate::app) mod views;
pub(in crate::app) mod wire_it;
pub(in crate::app) mod wires;

/// The label of the dot that shows while the 3D scene is built on a worker.
pub(in crate::app) const UPDATING_LABEL: &str = "Updating the 3D view";

use std::collections::BTreeSet;
use std::sync::Arc;

use eframe::egui;
use novo_core::{Device, DeviceId, Project, StructureId};
use novo_layout::model::{candidates, load};
use novo_view3d::build::{DOOR_HINGE, WireInput, model};
use novo_view3d::camera::ViewPreset;
use novo_view3d::door::open_angle;
use novo_view3d::palette::View3dTheme;
use novo_view3d::scene::{ItemId, ItemKind};
use novo_view3d::widget::{View3d, ViewOptions};
use novo_view3d::{Layers, Look, MeshLibrary, Scene};

use super::cabinet::inspector as cabinet_inspector;

use super::NovoApp;
use super::heat::{self, HeatState};
use super::heat::{carry as heat_carry, cloud as heat_cloud, modes as heat_modes};
use crate::app::heat::probe::ProbeState;
use crate::app::heat::three_d::{Heat3d, Place};
use controls::Controls;
use hints::Hints;
use measure::Measure;
use moves::MoveState;
use nudge::{Fields, Step};
use place::PlaceList;
use runs::Undrawn;
use stats::{Build, Stats};
use views::ViewsAction;
use wires::WireFacts;

/// The one view of the app.
const VIEW_ID: u64 = 1;

/// The 3D workspace's state: the camera and the scene it shows.
pub(crate) struct View3dMode {
    pub(super) view: View3d,
    /// Dragging, turning and deleting devices, rails and ducts in the view.
    pub(super) mv: MoveState,
    /// The Measure tool and the points it holds.
    pub(super) measure: Measure,
    measure_shown: Vec<[i64; 3]>,
    /// The Position box.
    pub(super) position: Fields,
    /// The list of unplaced devices and the one picked from it.
    pub(super) place: PlaceList,
    /// A gland picked up to be moved to another place on its wall.
    glands: entries::GlandMove,
    /// The landing box drawn last frame, to redraw the overlays when it changes.
    ghost_shown: Vec<([i64; 4], bool)>,
    /// The surface panes drawn, and what they were built for (enclosure,
    /// project revision, picked surface, shown).
    surfaces_shown: Option<(StructureId, u64, Option<String>, bool)>,
    pub(super) surface_panes: Vec<novo_view3d::Overlay>,
    /// The terminal markers drawn, and what they were built for (enclosure,
    /// project revision, pose revision, shown).
    pins_shown: Option<(StructureId, u64, u64, bool)>,
    pin_marks: Vec<novo_view3d::Overlay>,
    /// The ground grid drawn, and what it was built for (enclosure, project
    /// revision, pose revision, shown, dark theme).
    ground_shown: Option<(StructureId, u64, u64, bool, bool)>,
    ground_marks: Vec<novo_view3d::Overlay>,
    /// What the preferences last gave this view (`view3d_prefs`).
    prefs_applied: prefs::Applied,
    /// A device on a wall, roof, floor or extra plate being dragged.
    pub(super) surface_drag: Option<surface_devices::SurfaceDrag>,
    pub(super) library: Arc<MeshLibrary>,
    /// The last picture made for the PDF and what it was made for.
    pub(super) pdf_picture: Option<(String, Vec<novo_pdf::CabinetPicture>)>,
    /// Maker models of the devices, and the arrival count the scene was built with.
    pub(super) models: models::Models,
    built_models: u64,
    /// The scene build running on a worker, when the last one was slow.
    scene_job: Option<scene_job::SceneJob>,
    /// When the last worker build ended.
    scene_job_ended: Option<std::time::Instant>,
    /// Whether the last worker build had shown the dot when it ended.
    scene_job_dotted: bool,
    /// Tests build on the window thread whatever the last build measured: a
    /// slow CI machine would otherwise send a small cabinet to the worker and
    /// the test would read the old scene. The worker tests turn this off.
    #[cfg(test)]
    pub(super) force_sync: bool,
    /// The enclosure and project revision the scene was built for.
    pub(super) built: Option<(StructureId, u64, Arc<Scene>)>,
    /// A standard view or a fit asked for by a command, run on the next frame
    /// (when the scene is at hand).
    pub(super) pending: Option<Pending>,
    /// `view.3d_save_view` asked for: saved after the view has been shown, so
    /// the camera is the fitted one a person saw.
    pub(super) save_view: bool,
    /// A message for the next frame (the save's result).
    pub(super) notice: Option<&'static str>,
    /// A select-by-type asked for before the scene was built, applied right
    /// after it is.
    pub(super) pending_select: Option<ItemKind>,
    /// The Cabinet selection revision and the 3D selection as last synced, to
    /// tell which side changed.
    synced: (u64, BTreeSet<ItemId>),
    /// The right-click menu, while open.
    pub(super) menu: Option<super::cabinet::menu::PlateMenu>,
    /// What of the heat result the view shows, and the result and settings
    /// the overlays were built for.
    pub(super) heat: Heat3d,
    /// In a narrow split pane: the whole Heat strip is opened.
    strip_more: bool,
    /// The probe tool and the point it reads.
    probe: ProbeState,
    heat_shown: Option<(u64, Heat3d)>,
    /// The enclosure the openings sit in, for the project revision it was read
    /// at (the Heat panel's grilles and fans are drawn before any run).
    vent_enclosure: Option<((StructureId, u64), Option<novo_thermal::model::Enclosure>)>,
    /// The openings as drawn, their overlays, and the air measured through
    /// them for a result (the result id and the openings it was read for).
    pub(super) vent_markers: Vec<crate::app::heat::openings::Marker>,
    /// Refusals of this view's edits, drawn as yellow triangles until the next input.
    pub(super) flags: flags::Transients,
    pub(super) vent_marks: Vec<novo_view3d::Overlay>,
    /// Whether `vent_marks` was last drawn with fans turning.
    vent_spun: bool,
    /// New holes on the plate, marked briefly (see `drill_cue`).
    drill: super::drill_cue::DrillCue,
    /// Whether the drill cue was drawn last frame.
    drill_shown: bool,
    vent_flows: Option<(
        u64,
        Vec<crate::app::heat::settings::VentSpec>,
        Vec<Option<f64>>,
    )>,
    /// The Airflow layer was switched on once for a result with openings.
    auto_flow_done: bool,
    /// An opening being slid by its label: which, where the pointer first met
    /// its wall, and how it was then.
    vent_drag: Option<(usize, glam::Vec3, crate::app::heat::settings::VentSpec)>,
    /// Whether the door was open on the last frame: opening it from closed
    /// reframes the cabinet once so the leaf is not cut off.
    door_was_open: bool,
    /// Overlays without the moving tracers, and the lines the tracers follow.
    heat_base: Vec<novo_view3d::Overlay>,
    heat_flow: crate::app::heat::three_d::Flow,
    /// The top of the air speed scale for a result (result id, m/s).
    flow_scale: Option<(u64, f32)>,
    /// The heat-flow layer: lines the heat follows and conduction arrows.
    heat_carry: crate::app::heat::carry::Carry,
    /// The cloud playing with the air flow, for the result it was made for.
    cloud_move: Option<heat_modes::MovingCloud>,
    /// Play, speed, restart and the status line of the moving cloud.
    move_controls: heat_modes::MoveControls,
    /// The cloud mesh last drawn from the moving model, and the cut it had.
    moving_mesh: Option<(heat_cloud::CloudView, novo_view3d::Overlay)>,
    /// Scene with devices coloured by temperature, for the key (scene
    /// revision, result id).
    heat_scene: Option<(HeatSceneKey, Arc<novo_view3d::Scene>)>,
    /// The layers the scene was built with.
    built_layers: Layers,
    /// The build order position the scene was built with, and its steps.
    built_assembly: Option<usize>,
    built_explode: Option<f32>,
    /// The scene put together, kept while the shown one is pulled apart: heat colours and
    /// the PDF pictures are of the cabinet as it is built.
    pub(in crate::app) home: Option<Arc<Scene>>,
    /// The Wire-it position the scene was built with.
    built_wire_it: Option<usize>,
    /// Wire-it: the plan, the ticks waiting to be applied and the lit path.
    pub(super) wire_it: wire_it::State,
    /// The camera was fitted for the Build order strip being on.
    strip_fitted: bool,
    pub(super) assembly_steps: Vec<novo_view3d::assembly::Step>,
    /// The hidden items the scene was built with.
    built_hidden: BTreeSet<ItemId>,
    /// Whether the scene was built with the duct fill tints, and the fill of
    /// each duct at a project revision.
    built_duct_fill: bool,
    /// Whether the scene is the lineup of all sections, and where each section stands.
    built_lineup: bool,
    lineup: Vec<novo_view3d::build::lineup::SectionExtent>,
    /// A section double-clicked in the lineup: the Cabinet opens on it next frame.
    open_section: Option<Arc<str>>,
    duct_fill: Option<(StructureId, u64, Vec<super::cabinet::routes::DuctFill>)>,
    /// The routed wires of an enclosure at a project revision.
    wires: Option<(StructureId, u64, Vec<WireInput>)>,
    /// What each routed wire comes to, for the hover card and the list.
    pub(super) wire_facts: Option<(StructureId, u64, std::collections::BTreeMap<u64, WireFacts>)>,
    /// The wires with no path in the picture, and the revision their length
    /// basis was read at (read when a card or the list needs it).
    pub(super) undrawn: Option<(StructureId, u64, Vec<Undrawn>)>,
    /// The lit path, outlined ducts and entry marker, and what they were
    /// built for (enclosure, project revision, pose revision, selection).
    runs_shown: Option<(StructureId, u64, u64, BTreeSet<ItemId>)>,
    runs_settle: runs::Settle,
    pub(super) run_marks: Vec<novo_view3d::Overlay>,
    /// The Wire runs list is open.
    pub(super) wire_runs: bool,
    /// The EMC view: class colours, keep-clear zones, hot spots.
    pub(super) emc: super::emc::view::EmcState,
    /// The toolbar's layers and door.
    pub(super) controls: Controls,
    /// The legend of mouse and keys.
    pub(super) hints: Hints,
    /// The frame statistics panel and the cost of the last scene rebuild.
    pub(super) stats: Stats,
}

/// What the tinted scene was built for: scene revision, result id and the
/// set temperature scale (as bits).
type HeatSceneKey = (u64, u64, Option<(u64, u64)>);

/// What a `view.*` command asks of the 3D view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum Pending {
    Fit,
    /// The whole cabinet again, selection or not (the view got another size).
    FitScene,
    /// Frame the selection with its surroundings (a part picked elsewhere).
    FlyTo,
    Preset(ViewPreset),
}

/// The top of the air speed scale for a result, worked out once per result
/// and kept in `cache`.
fn flow_scale_cached(cache: &mut Option<(u64, f32)>, sol: &crate::app::heat::run::Solution) -> f32 {
    match *cache {
        Some((id, top)) if id == sol.id => top,
        _ => {
            let top = crate::app::heat::flow::speed_scale(&sol.snapshot);
            *cache = Some((sol.id, top));
            top
        }
    }
}

impl View3dMode {
    /// Sets the selection from outside the view (split view), so the view does
    /// not report it back as a click of its own. `cabinet` is the Cabinet's selection
    /// revision the items already take account of, so the next frame keeps them.
    pub(in crate::app) fn select_without_telling(&mut self, items: BTreeSet<ItemId>, cabinet: u64) {
        self.view.state.selection = items;
        self.synced = (cabinet, self.view.state.selection.clone());
    }

    #[cfg(test)]
    /// Whether a scene build is running on the worker thread.
    pub(in crate::app) fn building_in_background(&self) -> bool {
        self.scene_job.is_some()
    }
}

impl Default for View3dMode {
    fn default() -> Self {
        View3dMode {
            view: View3d::new(VIEW_ID),
            mv: MoveState::default(),
            measure: Measure::default(),
            measure_shown: Vec::new(),
            position: Fields::default(),
            place: PlaceList::default(),
            glands: Default::default(),
            ghost_shown: Vec::new(),
            surfaces_shown: None,
            surface_panes: Vec::new(),
            pins_shown: None,
            pin_marks: Vec::new(),
            ground_shown: None,
            ground_marks: Vec::new(),
            prefs_applied: Default::default(),
            surface_drag: None,
            library: Arc::new(MeshLibrary::new()),
            pdf_picture: None,
            models: Default::default(),
            built_models: 0,
            scene_job: None,
            scene_job_ended: None,
            scene_job_dotted: false,
            #[cfg(test)]
            force_sync: true,
            built: None,
            pending: None,
            save_view: false,
            notice: None,
            pending_select: None,
            synced: (0, BTreeSet::new()),
            menu: None,
            heat: Heat3d::default(),
            probe: ProbeState::default(),
            heat_shown: None,
            strip_more: false,
            vent_enclosure: None,
            vent_markers: Vec::new(),
            flags: flags::Transients::default(),
            vent_marks: Vec::new(),
            vent_spun: false,
            drill: Default::default(),
            drill_shown: false,
            vent_flows: None,
            auto_flow_done: false,
            vent_drag: None,
            door_was_open: false,
            heat_base: Vec::new(),
            heat_flow: crate::app::heat::three_d::Flow::default(),
            flow_scale: None,
            heat_carry: crate::app::heat::carry::Carry::default(),
            cloud_move: None,
            move_controls: heat_modes::MoveControls::default(),
            moving_mesh: None,
            heat_scene: None,
            built_layers: Layers::default(),
            built_assembly: None,
            built_explode: None,
            home: None,
            built_wire_it: None,
            wire_it: Default::default(),
            strip_fitted: false,
            assembly_steps: Vec::new(),
            built_hidden: BTreeSet::new(),
            built_duct_fill: false,
            built_lineup: false,
            lineup: Vec::new(),
            open_section: None,
            duct_fill: None,
            wires: None,
            wire_facts: None,
            undrawn: None,
            runs_shown: None,
            runs_settle: Default::default(),
            run_marks: Vec::new(),
            wire_runs: false,
            emc: Default::default(),
            controls: Controls::default(),
            hints: Hints::default(),
            stats: Stats::default(),
        }
    }
}

/// The enclosure the 3D view shows: the one the Cabinet shows when it has a
/// plate, else the first with a plate.
pub(in crate::app) fn enclosure(
    project: &Project,
    preferred: Option<&novo_core::DeviceTag>,
) -> Option<StructureId> {
    let has_plate = |s: &&novo_core::Structure| s.enclosure && load(project, s.id).is_some();
    project
        .structures()
        .filter(has_plate)
        .find(|s| preferred.is_some_and(|p| s.tag.location == p.location))
        .or_else(|| project.structures().find(has_plate))
        .map(|s| s.id)
}

impl NovoApp {
    /// How far the shown enclosure's door opens, in degrees; `None` without
    /// a door or a cabinet.
    pub(super) fn view3d_door_limit(&self) -> Option<f64> {
        let project = self.backend.document()?.project();
        let id = enclosure(project, self.cabinet.location.as_ref())?;
        model::door_limit_deg(project, id)
    }

    /// `view.3d_select_*`: selects every device, rail or duct in the view.
    pub(super) fn view3d_select_kind(&mut self, kind: ItemKind) {
        let mode = &mut self.view3d;
        let Some((_, _, scene)) = &mode.built else {
            // The scene is built on the next frame; select then.
            mode.pending_select = Some(kind);
            return;
        };
        mode.view.state.selection = novo_view3d::hide::of_kind(scene, kind);
        let n = mode.view.state.selection.len();
        let noun = match kind {
            ItemKind::Device => "device",
            ItemKind::Rail => "rail",
            _ => "duct",
        };
        let text = if n == 0 {
            format!("No {noun}s on the plate")
        } else {
            format!("Selected {n} {noun}{}", if n == 1 { "" } else { "s" })
        };
        self.message(super::Level::Info, text);
    }

    /// `view.3d_hide`, `view.3d_isolate` and `view.3d_show_all`: the
    /// selection goes out of the picture, or alone stays in it, or everything
    /// comes back. The project is untouched.
    pub(super) fn view3d_visibility(&mut self, id: &str) {
        const NOTHING_TO_HIDE: &str = "Select something in the 3D view first";
        let mode = &mut self.view3d;
        match id {
            "view.3d_show_all" => {
                mode.controls.hidden.clear();
                // Replaces a stale "No devices on the plate" left by a select-all.
                self.message(super::Level::Info, "Everything shown".to_owned());
            }
            "view.3d_hide" => {
                let parts: Vec<_> = mode
                    .view
                    .state
                    .selection
                    .iter()
                    .copied()
                    .filter(|i| novo_view3d::hide::is_part(i.kind))
                    .collect();
                if parts.is_empty() {
                    self.message(super::Level::Info, NOTHING_TO_HIDE.to_owned());
                    return;
                }
                mode.controls.hidden.extend(parts);
                mode.view.state.selection.clear();
            }
            _ => {
                // Isolate from what is in the picture now, so a second
                // isolate narrows the first.
                let Some((_, _, scene)) = &mode.built else {
                    return;
                };
                let keep = mode.view.state.selection.clone();
                if keep.iter().any(|i| novo_view3d::hide::is_part(i.kind)) {
                    let out = novo_view3d::hide::all_but(scene, &keep);
                    mode.controls.hidden.extend(out);
                    mode.pending = Some(Pending::Fit);
                } else {
                    self.message(super::Level::Info, NOTHING_TO_HIDE.to_owned());
                }
            }
        }
    }

    /// Whether some enclosure has a plate to draw.
    pub(super) fn view3d_has_cabinet(&self) -> bool {
        self.backend
            .document()
            .is_some_and(|d| enclosure(d.project(), self.cabinet.location.as_ref()).is_some())
    }

    /// The 3D view in the central area.
    pub(super) fn view3d_show(&mut self, ui: &mut egui::Ui) {
        self.sync_openings(ui.ctx());
        self.sync_heat_scale(ui.ctx());
        // The inspector lists the flags of the selected device from the store.
        let _ = self.shown_problems();
        self.sync_flags();
        self.whatif_apply();
        if let Some((structure, moves)) = self.cabinet.heat.layout_apply.take() {
            self.apply_cooler_layout(structure, moves);
        }
        self.sync_flags();
        // Compared once per project revision, and only with the strip showing.
        let build_stale = if self.view3d.controls.assembly.is_some() {
            self.workpack_stale_note()
        } else {
            None
        };
        if let Some(text) = self.view3d.notice.take() {
            self.message(super::Level::Info, text);
        }
        // Wire-it ticks asked last frame: one undo step each, and the plan
        // stays the plan (a tick changes no order).
        for tick in std::mem::take(&mut self.view3d.wire_it.pending) {
            let before = self.backend.document().map(|d| d.project().revision());
            let label = if tick.on { "Wire run" } else { "Wire not run" };
            let step = tick.step;
            let on = tick.on;
            if self.edit_project(label, |tx| novo_reports::wire_it_set_done(tx, &step, on))
                && let Some(before) = before
                && let Some(after) = self.backend.document().map(|d| d.project().revision())
            {
                self.view3d.wire_it.ticked(before, after);
            }
        }
        // A section double-clicked in the lineup opens in the Cabinet.
        if let Some(tag) = self.view3d.open_section.take()
            && let Some(found) = self.backend.document().and_then(|d| {
                d.project()
                    .structures()
                    .find(|s| s.enclosure && *s.tag.to_string() == *tag)
                    .map(|s| novo_layout::model::panel_of(&s.tag))
            })
        {
            self.cabinet.location = Some(found);
            self.cabinet.result = None;
            self.cabinet.preview = None;
            self.cabinet.surface_preview.clear();
            self.cabinet.rails.selected = None;
            self.view3d.controls.lineup = false;
            self.wb.queued.push("view.cabinet");
        }
        // The 3D view shows the machine of the current choice of options;
        // the Cabinet keeps editing the full working project.
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        let any_left_out = !self.machine_inactive().is_empty();
        let Some(document) = self.backend.document() else {
            return;
        };
        let project: &novo_core::Project = match &choice {
            Some(copy) => copy,
            None => document.project(),
        };
        let Some(id) = enclosure(project, self.cabinet.location.as_ref()) else {
            let mut open_cabinet = false;
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.4).max(0.0));
                ui.weak("Set a mounting plate in the Cabinet to see it in 3D");
                ui.add_space(8.0);
                open_cabinet = ui.button("Set up the cabinet").clicked();
            });
            if open_cabinet {
                self.wb.queued.push("view.cabinet");
            }
            return;
        };
        // A copy for a choice has revisions of its own.
        let revision = project.revision() ^ (generation << 40);
        let ambient = self.sizing.request().ambient_max;
        let empty_hint = super::tips::empty_3d_hint(&self.settings, &self.wb.keymap, project, id);
        let mode = &mut self.view3d;
        // Two or more enclosures with a plate: the Lineup switch shows them side by side.
        let want_lineup =
            mode.controls.lineup && novo_view3d::build::model::sections(project).len() >= 2;
        let mut layers = mode.controls.layers;
        // The closing build-order step is the wires: they show there even
        // when the layer is off.
        if let Some(at) = mode.controls.assembly
            && !mode.assembly_steps.is_empty()
            && at >= mode.assembly_steps.len()
        {
            layers.wires = true;
        }
        // Live colours the wires: they show whatever the layer says.
        if self.wb.live.on {
            layers.wires = true;
        }
        // Wire-it draws the wires run so far, whatever the layer says.
        if mode.controls.wire_it.is_some() {
            layers.wires = true;
        }
        // The plan of the wires, and the position resolved ("open at the
        // first wire not run" becomes a number).
        let wire_plan = mode.controls.wire_it.map(|_| mode.wire_it.plan(project));
        if let (Some(plan), Some(at)) = (&wire_plan, mode.controls.wire_it.as_mut()) {
            *at = if *at == wire_it::RESUME {
                wire_it::resume_at(project, plan)
            } else {
                (*at).min(plan.steps.len().saturating_sub(1))
            };
        }
        // Measuring and placing work on the cabinet as built: switching Pulled apart on
        // ends them, and starting one of them puts the cabinet together.
        if mode.controls.explode.is_some() {
            if mode.built_explode.is_none() {
                mode.measure.clear();
                mode.measure.on = false;
                mode.place.armed = None;
            } else if mode.measure.on || mode.place.armed.is_some() {
                mode.controls.explode = None;
            }
        }
        mode.models.collect(&mut mode.library);
        let stale = mode.built_models != mode.models.revision
            || !matches!(&mode.built, Some((s, r, _)) if *s == id && *r == revision)
            || mode.built_layers != layers
            || mode.built_assembly != mode.controls.assembly
            || mode.built_explode != mode.controls.explode
            || mode.built_wire_it != mode.controls.wire_it
            || mode.built_hidden != mode.controls.hidden
            || mode.built_duct_fill != mode.controls.duct_fill
            || mode.built_lineup != want_lineup;
        let key = scene_job::Key {
            id,
            revision,
            layers,
            assembly: mode.controls.assembly,
            explode: mode.controls.explode.is_some(),
            wire_it: mode.controls.wire_it,
            hidden: mode.controls.hidden.clone(),
            duct_fill: mode.controls.duct_fill,
            lineup: want_lineup,
            models: mode.models.revision,
        };
        // A worker's finished bundle is taken only for the key still wanted;
        // an older one is dropped (a newer build is started below).
        let mut bundle = None;
        let mut sync_only = false;
        if let Some(job) = &mode.scene_job {
            match job.poll() {
                scene_job::Polled::Waiting => {}
                scene_job::Polled::Done(b) => {
                    if job.key == key {
                        bundle = Some(*b);
                    }
                    mode.scene_job_dotted = job.shows_dot();
                    mode.scene_job = None;
                    mode.scene_job_ended = Some(std::time::Instant::now());
                }
                scene_job::Polled::Failed => {
                    mode.scene_job = None;
                    mode.scene_job_dotted = false;
                    mode.scene_job_ended = Some(std::time::Instant::now());
                    sync_only = true;
                }
            }
        }
        let stale = stale && bundle.is_none();
        if stale && mode.scene_job.is_none() {
            let cached_wires = mode
                .wires
                .as_ref()
                .filter(|(s, r, _)| *s == id && *r == revision)
                .map(|w| w.2.clone());
            let cached_fills = mode
                .duct_fill
                .as_ref()
                .filter(|(s, r, _)| *s == id && *r == revision)
                .map(|w| w.2.clone());
            let wire_it_wires = match (&wire_plan, mode.controls.wire_it) {
                (Some(plan), Some(at)) => Some(wire_it::inputs(project, plan, id, at)),
                _ => None,
            };
            let request = scene_job::Request {
                project: std::borrow::Cow::Borrowed(project),
                id,
                layers_wires: layers.wires,
                want_fill: mode.controls.duct_fill && !want_lineup,
                lineup: want_lineup,
                // Pulled apart staggers the parts in build order too.
                with_steps: mode.controls.assembly.is_some() || mode.controls.explode.is_some(),
                cached_wires,
                cached_fills,
                wire_it_wires,
            };
            let slow = mode.built.is_some()
                && mode.stats.build.scene_ms + mode.stats.build.routing_ms.unwrap_or(0.0)
                    > scene_job::BACKGROUND_FROM_MS;
            #[cfg(test)]
            let sync_only = sync_only || mode.force_sync;
            if slow && !sync_only {
                let owned = scene_job::Request {
                    project: std::borrow::Cow::Owned(project.clone()),
                    ..request
                };
                mode.scene_job = Some(scene_job::SceneJob::start(
                    key.clone(),
                    owned,
                    ui.ctx().clone(),
                ));
            } else {
                bundle = Some(scene_job::build(&request));
            }
        }
        // The old scene stays on screen. The dot (drawn after a moment) says a new
        // one is coming. Its label is there from the start of the job and for a
        // second after it, for screen readers and the QA widget tree.
        let recently = mode
            .scene_job_ended
            .is_some_and(|t| t.elapsed() < scene_job::LABEL_HOLD);
        if mode.scene_job.is_some() || recently {
            let rect = ui.max_rect();
            let at = rect.right_top() + egui::vec2(-14.0, 14.0);
            let spot = ui.interact(
                egui::Rect::from_center_size(at, egui::vec2(12.0, 12.0)),
                ui.id().with("scene-updating"),
                egui::Sense::hover(),
            );
            spot.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, UPDATING_LABEL)
            });
            // On the foreground layer: the 3D widget is drawn after this and would cover it.
            let dot = egui::Painter::new(
                ui.ctx().clone(),
                egui::LayerId::new(egui::Order::Foreground, ui.id().with("scene-updating-dot")),
                rect,
            );
            let wake = match &mode.scene_job {
                Some(job) if job.shows_dot() => {
                    dot.circle_filled(at, 4.0, ui.visuals().weak_text_color());
                    None
                }
                Some(_) => Some(std::time::Duration::from_millis(
                    scene_job::DOT_AFTER_MS as u64,
                )),
                // A job long enough to have shown the dot leaves it for a second, so a
                // quick finish does not make it flash.
                None => {
                    if mode.scene_job_dotted {
                        dot.circle_filled(at, 4.0, ui.visuals().weak_text_color());
                    }
                    Some(scene_job::LABEL_HOLD)
                }
            };
            if let Some(after) = wake {
                ui.ctx().request_repaint_after(after);
            }
        }
        if let Some(mut bundle) = bundle {
            if let Some((inputs, facts)) = bundle.wires.take() {
                mode.wire_facts = Some((id, revision, facts));
                mode.wires = Some((id, revision, inputs));
            }
            if let Some(fills) = bundle.fills.take() {
                mode.duct_fill = Some((id, revision, fills));
            }
            if let Some(mut built) = bundle.scene.take() {
                mode.models.plan(ui.ctx(), project, id, &built);
                mode.models.apply(&mut built);
                mode.built_models = mode.models.revision;
                // Items deleted from the project are no longer hidden.
                mode.controls.hidden.retain(|i| built.get(*i).is_some());
                // The renderer redraws on a new scene revision only: `refresh`
                // bumps it when the items differ (an edit that changes no
                // selection or camera would otherwise stay unseen).
                let mut shown =
                    novo_view3d::hide::without(layers.apply(built), &mode.controls.hidden);
                // Build order: the cabinet as it stands after the chosen step.
                mode.assembly_steps = bundle.steps;
                if let Some(last) = mode.assembly_steps.last_mut() {
                    last.text = build_order::closing_text(shown.wires.len());
                }
                if let Some(at) = mode.controls.assembly
                    && !mode.assembly_steps.is_empty()
                {
                    let at = at.min(mode.assembly_steps.len());
                    shown = novo_view3d::assembly::at(&mode.assembly_steps, at, shown);
                }
                // Pulled apart: the layers stand out in build order (picture only).
                mode.home = None;
                if let Some(spread) = mode.controls.explode {
                    mode.home = Some(Arc::new(shown.clone()));
                    shown = novo_view3d::explode::exploded(&mode.assembly_steps, shown, spread);
                }
                if let Some((_, _, old)) = &mode.built {
                    let mut current = Scene::clone(old);
                    novo_view3d::build::refresh(&mut current, shown);
                    shown = current;
                }
                novo_view3d::device_shape::ensure(Arc::make_mut(&mut mode.library), &shown);
                mode.models.prune(&mut mode.library, &shown);
                mode.built = Some((id, revision, Arc::new(shown)));
                mode.built_layers = layers;
                mode.built_assembly = mode.controls.assembly;
                // Pulled apart reaches further out than what was framed.
                if mode.built_explode.is_none() && mode.controls.explode.is_some() {
                    mode.pending = Some(Pending::FitScene);
                }
                mode.built_explode = mode.controls.explode;
                mode.built_wire_it = mode.controls.wire_it;
                mode.built_hidden = mode.controls.hidden.clone();
                mode.built_duct_fill = mode.controls.duct_fill;
                // Switching the lineup on or off shows a different extent: frame all of it.
                if mode.built_lineup != want_lineup {
                    mode.pending = Some(Pending::FitScene);
                }
                mode.built_lineup = want_lineup;
                mode.lineup = bundle.sections;
                mode.stats.build = Build {
                    scene_ms: bundle.total_ms - bundle.routing_ms.unwrap_or(0.0),
                    routing_ms: bundle.routing_ms,
                };
            }
        }
        let Some((_, _, scene)) = &mode.built else {
            return;
        };
        // A lineup is for looking: the overlays and panels that belong to the one enclosure
        // (surface panes, connection points, heat, wire runs, dimensions) stay out of it.
        let lineup = mode.built_lineup;
        let theme = if ui.visuals().dark_mode {
            View3dTheme::Dark
        } else {
            View3dTheme::Light
        };
        let options = ViewOptions {
            reduced_motion: self.settings.reduce_motion,
        };
        if let Some(kind) = mode.pending_select.take() {
            mode.view.state.selection = novo_view3d::hide::of_kind(scene, kind);
        }
        // The Cabinet's selection reaches the 3D view when it changed there.
        let cabinet_rev = self.cabinet.view.selection.revision();
        if cabinet_rev != mode.synced.0 {
            // In a split a followed wire stays picked: the Cabinet knows devices only.
            let split = self.split.active();
            let wires: Vec<ItemId> = mode
                .view
                .state
                .selection
                .iter()
                .filter(|i| split && i.kind == ItemKind::Wire)
                .copied()
                .collect();
            mode.view.state.selection = self
                .cabinet
                .view
                .selection
                .ids()
                .iter()
                .filter_map(|i| novo_canvas::cabinet::box_of(*i))
                .map(|d| ItemId::new(ItemKind::Device, d))
                .chain(wires)
                .collect();
            mode.synced = (cabinet_rev, mode.view.state.selection.clone());
            // A selection that came from another workspace is flown to, not
            // jumped to: the camera glides to frame it (a jump with Reduce
            // motion). Nothing else is waiting for the camera.
            if !mode.view.state.selection.is_empty()
                && mode.pending.is_none()
                && !self.split.active()
            {
                mode.pending = Some(Pending::FlyTo);
            }
        }

        let now = ui.input(|i| i.time);
        // Preferences > 3D view: everything at the first frame, only what
        // changed after that. The first view waits behind anything already
        // asked for (a selection flown to).
        if mode.prefs_applied.stale(&self.settings.view3d) {
            let go = mode.prefs_applied.apply(
                &self.settings.view3d,
                &mut mode.controls,
                &mut mode.view.camera,
            );
            if let Some(preset) = go.filter(|_| mode.pending.is_none()) {
                mode.pending = Some(Pending::Preset(preset));
            }
        }
        if let Some(p) = mode.heat.look.take() {
            mode.pending = Some(Pending::Preset(p));
        }
        match mode.pending.take() {
            Some(Pending::Fit) => mode.view.fit(scene, now, options.reduced_motion),
            Some(Pending::FitScene) => mode.view.fit_scene(scene, now, options.reduced_motion),
            Some(Pending::FlyTo) => mode.view.fly_to(scene, now, options.reduced_motion),
            Some(Pending::Preset(p)) => mode.view.go_to(p, scene, now, options.reduced_motion),
            None => {}
        }
        // Wire-it: the camera goes to the wire when the step changes.
        if let Some(b) = mode.wire_it.frame(mode.controls.wire_it, scene) {
            mode.view.frame_bounds(&b, now, options.reduced_motion);
        }

        // A run started here advances here, not only in the Cabinet; the
        // result follows the cabinet (out of date marking, auto re-solve).
        self.cabinet.heat.poll(ui.ctx());
        {
            let heat = &mut self.cabinet.heat;
            if heat.solution().is_some() || heat.running() || heat.on {
                let moving = !mode.mv.landings().is_empty();
                let now = ui.input(|i| i.time);
                heat.machine = generation;
                heat.set_left_out(any_left_out);
                heat.sync_live(project, id, ambient, moving, now, ui.ctx());
            }
        }
        // One switch for the heat view (the Heat option, shared with the
        // Cabinet): off hides the strip, the picture, the labels and the
        // panels, whatever result is held.
        let heat_on = self.cabinet.heat.on;
        let solution = self.cabinet.heat.solution().filter(|_| heat_on && !lineup);
        // Kept where the window has the room for it: the 1280 x 688 window
        // the compact toolbar is made for (see `view3d_controls`) is one of
        // them, so the cabinet is already at its final size before the first
        // result arrives.
        if solution.is_none()
            && heat_on
            && ui.ctx().content_rect().height() >= MIN_STRIP_ROOM_WINDOW
            && !(self.split.active() && small_pane(ui))
        {
            heat_strip_placeholder(ui);
        }
        if let Some(sol) = &solution {
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let scale_top = flow_scale_cached(&mut mode.flow_scale, sol);
            // The openings of the run on screen: the air through each and the
            // verdict, from the flows read for this very result.
            let through = mode
                .vent_flows
                .as_ref()
                .filter(|(id, _, _)| *id == sol.id)
                .and_then(|(_, specs, flows)| {
                    let loss: f64 = sol.snapshot.devices.iter().map(|d| d.loss_w).sum();
                    // The heat the air carries out, from the same openings.
                    let carried = mode
                        .vent_enclosure
                        .as_ref()
                        .and_then(|(_, e)| e.as_ref())
                        .and_then(|e| {
                            specs
                                .iter()
                                .map(|v| {
                                    crate::app::heat::openings::carried_out_w(
                                        &sol.snapshot,
                                        &v.footprint(e),
                                        sol.ambient,
                                    )
                                })
                                .sum::<Option<f64>>()
                        });
                    crate::app::heat::flow::through(specs, flows, loss, carried)
                });
            let section_was = mode.heat.section_on;
            let compact = self.split.active() && small_pane(ui);
            let heat_jump = heat_controls(
                ui,
                &mut mode.heat,
                &mut mode.probe,
                sol,
                (scale_top, mode.heat_carry.top_air),
                through.as_ref(),
                &mut mode.move_controls,
                &tag_of,
                (compact, &mut mode.strip_more),
            );
            if mode.heat.section_on != section_was {
                mode.view.state.section = mode
                    .heat
                    .section_on
                    .then(|| mode.heat.last_section.unwrap_or_default());
            }
            if let Some(raw) = heat_jump {
                // Jump to the device: select it and bring it into view.
                let item = ItemId::new(ItemKind::Device, raw);
                if scene.get(item).is_some() {
                    mode.view.state.selection = BTreeSet::from([item]);
                    mode.view
                        .fit(scene, ui.input(|i| i.time), options.reduced_motion);
                }
            }
        }
        // The cloud is cut across the axis the camera looks along most.
        mode.heat.cloud_view = if mode.heat.cloud {
            heat_cloud::CloudView::from_eye(mode.view.camera.dir(), mode.heat.cloud_view)
        } else {
            heat_cloud::CloudView::default()
        };
        // Peel: the walls the camera stands outside of are left out of the maps.
        mode.heat.peeled = match (&solution, mode.heat.peel) {
            (Some(sol), true) => crate::app::heat::three_d::peeled_faces(
                &sol.snapshot,
                Place {
                    plate_x: sol.plate[0],
                    plate_y: sol.plate[1],
                    frame: scene.frame,
                },
                mode.view.camera.eye(),
            ),
            _ => [false; 6],
        };
        mode.heat.section_on = mode.view.state.section.is_some();
        if mode.view.state.section.is_some() {
            mode.heat.last_section = mode.view.state.section;
        }
        mode.heat.palette = novo_theme::heat::map();
        let wanted = solution.as_ref().map(|s| (s.id, mode.heat));
        // The fix picked in the Cooling what-if, drawn but not stored.
        let (whatif_moves, preview_candidate) = match self.cabinet.heat.whatif.preview() {
            Some(p) => (p.moves, p.candidate.cloned()),
            None => (Vec::new(), None),
        };
        // The landing box of a dragged device, rail or duct.
        let mut landings = mode.mv.landings();
        let stored_layout = load(project, id);
        let cands = candidates(project, id);
        if let Some(lay) = &stored_layout {
            landings.extend(mode.place.landing(lay, &cands));
        }
        let ghost_key: Vec<([i64; 4], bool)> = landings
            .iter()
            .map(|l| {
                let r = l.rect;
                (
                    [r.x, r.y, r.w, r.h].map(|v| (v * 10.0).round() as i64),
                    l.clash,
                )
            })
            .chain(whatif_moves.iter().map(|(_, r)| {
                (
                    [r.x, r.y, r.w, r.h].map(|v| (v * 10.0).round() as i64),
                    false,
                )
            }))
            .chain(mode.surface_drag.iter().map(|d| {
                let r = d.rect;
                (
                    [r.x, r.y, r.w, r.h].map(|v| (v * 10.0).round() as i64),
                    d.clash,
                )
            }))
            .collect();
        let measure_key = mode.measure.key();
        let mut ghost_changed = mode.ghost_shown != ghost_key || mode.measure_shown != measure_key;
        if mode.glands.shown != mode.glands.key() {
            mode.glands.build(scene, project, id);
            ghost_changed = true;
        }
        mode.measure_shown = measure_key;
        mode.ghost_shown = ghost_key;
        // The surfaces as faint panes: rebuilt when the model, the picked
        // surface or the toggle changed.
        let picked = self.cabinet.surface.clone();
        let panes_on = !lineup && surfaces::wanted(mode.controls.surfaces, picked.as_deref());
        let panes_key = (id, revision, picked.clone(), panes_on);
        if mode.surfaces_shown.as_ref() != Some(&panes_key) {
            mode.surface_panes = match super::cabinet::surfaces::summarize(project, id) {
                Some(sum) if panes_on => surfaces::overlays(&sum, picked.as_deref(), scene.frame),
                _ => Vec::new(),
            };
            mode.surfaces_shown = Some(panes_key);
            ghost_changed = true;
        }
        let mut pins_note = false;
        let pins_on = mode.controls.pins && !lineup;
        // Marks built on the scene are built again when its items or its hinges change.
        let drawn = scene.revision << 32 | scene.pose_revision;
        let pins_key = (id, revision, drawn, pins_on);
        if mode.pins_shown != Some(pins_key) {
            mode.pin_marks = if pins_on {
                pins::overlays(project, scene)
            } else {
                Vec::new()
            };
            // The layer is on and nothing shows: say why, once.
            pins_note = pins_on && mode.pin_marks.is_empty();
            mode.pins_shown = Some(pins_key);
            ghost_changed = true;
        }
        // The ground grid: rebuilt when the model moved, the switch flipped or
        // the theme changed.
        let ground_key = (
            id,
            revision,
            scene.pose_revision,
            mode.controls.ground_grid,
            theme == View3dTheme::Dark,
        );
        if mode.ground_shown != Some(ground_key) {
            mode.ground_marks = if mode.controls.ground_grid {
                let [r, g, b, _] = theme.colors().ground_grid;
                ground::overlays(&scene.bounds(), [r, g, b])
            } else {
                Vec::new()
            };
            mode.ground_shown = Some(ground_key);
            ghost_changed = true;
        }
        // The grilles and fans of the Heat panel, drawn on their walls whether
        // or not a run exists; the air through each is read from a result that
        // was made for these very openings.
        if mode.vent_enclosure.as_ref().map(|(k, _)| *k) != Some((id, revision)) {
            let built = novo_thermal::bridge::scenario_from_project(
                project,
                id,
                &novo_thermal::bridge::BridgeOptions::default(),
            )
            .ok()
            .map(|b| b.scenario.enclosure);
            mode.vent_enclosure = Some(((id, revision), built));
        }
        let vent_enclosure = mode.vent_enclosure.as_ref().and_then(|(_, e)| e.clone());
        let mut vent_specs = self.cabinet.heat.settings.vents.clone();
        // The openings of the fix picked in the Cooling what-if are drawn as
        // if they were in the list; nothing is stored.
        let previewing = preview_candidate.is_some();
        if let Some(c) = &preview_candidate {
            vent_specs.extend(crate::app::heat::sweep::specs_of(c));
        }
        let vent_flows: Vec<Option<f64>> = match (&solution, &vent_enclosure) {
            (Some(sol), Some(e))
                if !self.cabinet.heat.live.is_stale() && !vent_specs.is_empty() && !previewing =>
            {
                let up_to_date = mode
                    .vent_flows
                    .as_ref()
                    .is_some_and(|(sid, specs, _)| *sid == sol.id && *specs == vent_specs);
                if !up_to_date {
                    let flows = vent_specs
                        .iter()
                        .map(|v| {
                            crate::app::heat::openings::measured_m3h(&sol.snapshot, &v.footprint(e))
                        })
                        .collect();
                    mode.vent_flows = Some((sol.id, vent_specs.clone(), flows));
                }
                mode.vent_flows
                    .as_ref()
                    .map(|(_, _, f)| f.clone())
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let show_openings = !lineup && !vent_specs.is_empty() && (heat_on || previewing);
        let markers = match (&vent_enclosure, show_openings) {
            (Some(e), true) => crate::app::heat::openings::markers(
                &vent_specs,
                e,
                Place {
                    plate_x: e.plate.x,
                    plate_y: e.plate.y,
                    frame: scene.frame,
                },
                &vent_flows,
                self.cabinet
                    .heat
                    .settings
                    .hovered
                    .or(self.cabinet.heat.settings.selected),
            ),
            _ => Vec::new(),
        };
        if markers != mode.vent_markers {
            mode.vent_marks = crate::app::heat::openings::overlays(&markers);
            mode.vent_markers = markers;
            ghost_changed = true;
        }
        // With openings in the cabinet the airflow is what the person came to
        // see: switch it on once for the first result, then leave it theirs.
        if !mode.auto_flow_done && solution.is_some() && !vent_specs.is_empty() {
            mode.auto_flow_done = true;
            mode.heat
                .set_flow(crate::app::heat::flow::FlowMode::Streamlines);
            ui.ctx().request_repaint();
        }
        // Runs: read how the picked wires were measured, then light their
        // path and outline their ducts.
        let want_runs = mode.controls.layers.wires && !lineup;
        if want_runs
            && (mode.wire_runs
                || mode
                    .view
                    .state
                    .selection
                    .iter()
                    .any(|i| matches!(i.kind, ItemKind::Wire | ItemKind::Duct)))
        {
            runs::ensure(
                ui.ctx(),
                ui.input(|i| i.time),
                &mut mode.runs_settle,
                &mut mode.wire_facts,
                &mut mode.undrawn,
                project,
                id,
                revision,
            );
        }
        let runs_key = (
            id,
            revision,
            drawn,
            if want_runs {
                mode.view.state.selection.clone()
            } else {
                BTreeSet::new()
            },
        );
        if mode.runs_shown.as_ref() != Some(&runs_key) {
            mode.run_marks = match &mode.wire_facts {
                // A run is drawn where the wire is built, so not on a pulled-apart one.
                Some((s, r, facts))
                    if want_runs
                        && mode.controls.explode.is_none()
                        && *s == id
                        && *r == revision =>
                {
                    runs::overlays(
                        scene,
                        facts,
                        &mode.view.state.selection,
                        runs::entry_draw(project, id),
                    )
                }
                _ => Vec::new(),
            };
            // The glands stay drawn whatever the layers show: they are part of the cabinet.
            mode.run_marks.extend(entries::overlays(scene, project, id));
            mode.runs_shown = Some(runs_key);
            ghost_changed = true;
        }
        // Wire-it: the path, both ends and the ducts of the wire to run.
        let lit = mode
            .controls
            .wire_it
            .zip(wire_plan.as_deref())
            .and_then(|(at, plan)| plan.steps.get(at).map(|s| (at, s)));
        let lit = lit.filter(|_| mode.controls.explode.is_none());
        let lit_key = (id, revision, drawn, lit.map(|(at, _)| at));
        if mode.wire_it.shown() != Some(&lit_key) {
            mode.wire_it.marks = match (lit, wire_plan.as_deref()) {
                (Some((at, step)), Some(plan)) => {
                    let run: Vec<_> = plan
                        .steps
                        .iter()
                        .enumerate()
                        .filter(|(i, s)| *i != at && novo_reports::wire_it_done(project, s))
                        .map(|(_, s)| s)
                        .collect();
                    let mut marks: Vec<_> = wire_it::run_overlay(scene, &run).into_iter().collect();
                    marks.extend(wire_it::overlays(scene, step));
                    marks
                }
                _ => Vec::new(),
            };
            mode.wire_it.set_shown(lit_key);
            ghost_changed = true;
        }
        let stored = load(project, id);
        if let Some(lay) = &stored {
            let tag_of = |d: u64| {
                project
                    .get::<Device>(DeviceId::from(d))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_default()
            };
            if let Some(text) = moves::warning(lay, &landings, &tag_of) {
                moves::show_warning(ui.ctx(), &text);
            } else if let [one] = landings.as_slice() {
                // One device in the hand: its distances to the neighbours.
                let gaps = drag_gaps::gaps(lay, one);
                drag_gaps::show(ui.ctx(), one, &gaps, prefs::unit_of(&self.settings.view3d));
            }
        }
        let mut ghost: Vec<_> = landings
            .iter()
            .flat_map(|l| {
                let top = stored
                    .as_ref()
                    .filter(|_| l.item.kind == ItemKind::Device)
                    .and_then(|lay| lay.depths.get(&l.item.raw).copied())
                    .unwrap_or(10.0);
                moves::ghost(l, &scene.frame, top)
            })
            .chain(mode.surface_drag.iter().flat_map(|d| {
                // Only while a surface device is dragged.
                super::cabinet::surfaces::summarize(project, id)
                    .map(|sum| surface_devices::ghost(&sum, d, scene.frame))
                    .unwrap_or_default()
            }))
            .collect();
        ghost.extend(mode.measure.overlays());
        if let Some(lay) = &stored {
            for (id, rect) in &whatif_moves {
                let top = lay.depths.get(id).copied().unwrap_or(10.0);
                ghost.extend(crate::app::heat::whatif::move_overlays(
                    *id,
                    *rect,
                    lay.placements.iter().find(|p| p.id == *id),
                    &scene.frame,
                    top,
                ));
            }
        }
        let dark = ui.visuals().dark_mode;
        ghost_changed |= mode.emc.sync(project, id, revision, scene, dark);
        let mut heat_changed = false;
        if !mode.probe.on {
            mode.probe.at = None;
            mode.probe.line_on = false;
        }
        let probe_key = solution.as_ref().map(|s| (s.id, mode.probe.at));
        let probe_changed = probe_key != mode.probe.shown || mode.probe.rev != mode.probe.shown_rev;
        mode.probe.shown = probe_key;
        mode.probe.shown_rev = mode.probe.rev;
        let probe_marks = |sol: &crate::app::heat::run::Solution, probe: &ProbeState| {
            let place = Place {
                plate_x: sol.plate[0],
                plate_y: sol.plate[1],
                frame: scene.frame,
            };
            let mut all = Vec::new();
            if let Some(at) = probe.at {
                all.push(crate::app::heat::probe::marker(place, at));
            }
            all.extend(crate::app::heat::probe::pin_overlays(place, probe));
            all
        };
        let tracing = solution.is_some()
            && (mode.heat.lines || mode.heat.heat_flow.draws_air())
            && !self.settings.reduce_motion;
        // The cloud plays with the solved air flow (not with reduced motion).
        let moving_on = solution.is_some()
            && mode.heat.cloud
            && mode.heat.cloud_moves
            && !self.settings.reduce_motion;
        match (&solution, moving_on) {
            (Some(sol), true) => {
                if mode.cloud_move.as_ref().is_none_or(|m| m.result != sol.id) {
                    mode.cloud_move =
                        heat_modes::MovingCloud::new(sol.id, &sol.snapshot, sol.ambient);
                    mode.moving_mesh = None;
                }
            }
            _ => {
                mode.cloud_move = None;
                mode.moving_mesh = None;
            }
        }
        // Fans turn and air crosses the openings while the view is open.
        let spin_time = if crate::app::heat::openings::moves(&mode.vent_markers) {
            super::motion::clock(ui.ctx(), self.settings.reduce_motion)
        } else {
            None
        };
        // New screw holes are marked on the plate for a moment.
        if mode.drill.stale(id.raw(), revision) {
            let holes = super::drill_cue::plate_holes(project, id);
            mode.drill
                .observe(id.raw(), revision, &holes, ui.input(|i| i.time));
        }
        let cue_time = super::motion::clock(ui.ctx(), self.settings.reduce_motion);
        let cue_running = cue_time.is_some_and(|t| mode.drill.running(t));
        if cue_time.is_none() {
            mode.drill.cues.clear();
        }
        if cue_running != mode.drill_shown {
            mode.drill_shown = cue_running;
            ghost_changed = true;
        }
        let animating = tracing || spin_time.is_some() || cue_running || moving_on;
        if spin_time.is_some() {
            mode.vent_marks =
                crate::app::heat::openings::overlays_at(&mode.vent_markers, spin_time);
        } else if mode.vent_spun {
            // Back to the still picture when motion stops.
            mode.vent_marks = crate::app::heat::openings::overlays(&mode.vent_markers);
            ghost_changed = true;
        }
        mode.vent_spun = spin_time.is_some();
        if wanted != mode.heat_shown {
            let place = |sol: &crate::app::heat::run::Solution| Place {
                plate_x: sol.plate[0],
                plate_y: sol.plate[1],
                frame: scene.frame,
            };
            mode.heat_flow = match &solution {
                Some(sol) if mode.heat.lines => {
                    let seeds = vent_enclosure
                        .as_ref()
                        .map(|e| {
                            crate::app::heat::openings::inlet_seeds(
                                &mode.vent_markers,
                                &vent_specs,
                                e,
                            )
                        })
                        .unwrap_or_default();
                    crate::app::heat::three_d::flow_from(&sol.snapshot, place(sol), &seeds)
                }
                _ => crate::app::heat::three_d::Flow::default(),
            };
            mode.heat_carry = match &solution {
                Some(sol) if mode.heat.carry => {
                    heat_carry::carry(&sol.snapshot, sol.ambient, place(sol))
                }
                _ => heat_carry::Carry::default(),
            };
            let flow_top = solution
                .as_ref()
                .map_or(0.1, |sol| flow_scale_cached(&mut mode.flow_scale, sol));
            // A moving cloud is drawn every frame from its model, not here.
            let mut shown = mode.heat;
            shown.cloud = shown.cloud && !moving_on;
            mode.heat_base = solution.as_ref().map_or_else(Vec::new, |sol| {
                crate::app::heat::three_d::overlays(
                    &sol.snapshot,
                    sol.ambient,
                    place(sol),
                    &shown,
                    &mode.heat_flow,
                    flow_top,
                )
            });
            if let Some(sol) = &solution
                && mode.heat.heat_flow.draws_map()
                && let Some(m) = heat_modes::flux_map(
                    &sol.snapshot,
                    &mode.heat_carry.field,
                    place(sol),
                    mode.heat.axis,
                    mode.heat.slice_at,
                    mode.heat_carry.top_air,
                    190,
                )
            {
                mode.heat_base.push(novo_view3d::Overlay::Mesh(m));
            }
            if mode.heat.heat_flow.draws_air() {
                let view = mode.heat.carry_lines;
                let carried = view.thin(&mode.heat_carry.flow);
                let lines = crate::app::heat::three_d::stream_lines_styled(
                    &carried,
                    heat_carry::RGB,
                    5,
                    view.width_px(),
                    view.floor(),
                );
                if !lines.positions.is_empty() {
                    mode.heat_base.push(novo_view3d::Overlay::Lines(lines));
                }
            }
            if mode.heat.heat_flow.draws_solids()
                && !mode.heat_carry.conduction.positions.is_empty()
            {
                mode.heat_base.push(novo_view3d::Overlay::Lines(
                    mode.heat_carry.conduction.clone(),
                ));
            }
            mode.heat_shown = wanted;
            heat_changed = true;
        }
        let marker = solution
            .as_ref()
            .map(|sol| probe_marks(sol, &mode.probe))
            .unwrap_or_default();
        // The EMC marks stand at the built places, so they are away while pulled apart.
        let apart = mode.controls.explode.is_some();
        let was_apart = egui::Id::new("view3d_emc_apart");
        let apart_changed = ui.data(|d| d.get_temp::<bool>(was_apart)) != Some(apart);
        ui.data_mut(|d| d.insert_temp(was_apart, apart));
        let emc_marks: &[novo_view3d::Overlay] = if apart { &[] } else { mode.emc.overlays() };
        if !animating && (heat_changed || ghost_changed || probe_changed || apart_changed) {
            let mut all = mode.heat_base.clone();
            all.extend(mode.ground_marks.iter().cloned());
            all.extend(mode.surface_panes.iter().cloned());
            all.extend(mode.pin_marks.iter().cloned());
            all.extend(mode.vent_marks.iter().cloned());
            all.extend(mode.run_marks.iter().cloned());
            all.extend(mode.glands.marks.iter().cloned());
            all.extend(mode.wire_it.marks.iter().cloned());
            all.extend(emc_marks.iter().cloned());
            all.extend(ghost.iter().cloned());
            all.extend(marker.clone());
            mode.view.set_overlays(all);
        }
        if animating {
            let mut all = mode.heat_base.clone();
            all.extend(mode.ground_marks.iter().cloned());
            all.extend(mode.surface_panes.iter().cloned());
            all.extend(mode.pin_marks.iter().cloned());
            all.extend(mode.vent_marks.iter().cloned());
            all.extend(mode.run_marks.iter().cloned());
            all.extend(mode.glands.marks.iter().cloned());
            all.extend(mode.wire_it.marks.iter().cloned());
            all.extend(emc_marks.iter().cloned());
            all.extend(ghost.iter().cloned());
            all.extend(marker);
            let [r, g, b, _] = crate::theme::ui_palette().info.to_srgba_unmultiplied();
            let cue_rgb = [r, g, b];
            if let Some(t) = cue_time.filter(|_| cue_running)
                && let Some(l) = mode.drill.lines(&scene.frame, t, cue_rgb)
            {
                all.push(novo_view3d::Overlay::Lines(l));
            }
            if tracing {
                let time = ui.input(|i| i.time);
                let scale = mode.flow_scale.map_or(0.1, |(_, top)| top);
                let strength = mode.heat.flow.strength;
                let t = crate::app::heat::three_d::tracers(
                    &crate::app::heat::flow::thinned(&mode.heat_flow, strength, scale),
                    time,
                );
                if !t.positions.is_empty() {
                    all.push(novo_view3d::Overlay::Lines(t));
                }
                if mode.heat.heat_flow.draws_air() {
                    let view = mode.heat.carry_lines;
                    let carried = view.thin(&mode.heat_carry.flow);
                    let t = crate::app::heat::three_d::tracers_styled(
                        &carried,
                        time,
                        heat_carry::TRACER_RGB,
                        6,
                        view.dash_px(),
                    );
                    if !t.positions.is_empty() {
                        all.push(novo_view3d::Overlay::Lines(t));
                    }
                }
            }
            if let (Some(mc), Some(sol)) = (mode.cloud_move.as_mut(), &solution) {
                let now = ui.input(|i| i.time);
                let changed = mc.tick(now, &mut mode.move_controls);
                let cut = mode.heat.cloud_view;
                if changed || mode.moving_mesh.as_ref().is_none_or(|(c, _)| *c != cut) {
                    let range = crate::app::heat::three_d::range_for(
                        &sol.snapshot,
                        sol.ambient,
                        mode.heat.scale,
                    );
                    let hot_end = heat_cloud::air_hot_end(&sol.snapshot, range.lo);
                    let peak = heat_cloud::air_peak(&sol.snapshot, hot_end);
                    let at = Place {
                        plate_x: sol.plate[0],
                        plate_y: sol.plate[1],
                        frame: scene.frame,
                    };
                    mode.moving_mesh = heat_cloud::mesh_scaled(
                        mc.snapshot(),
                        at,
                        range,
                        cut,
                        mode.heat.cloud_opacity,
                        usize::from(mode.heat.cloud_layers),
                        mode.heat.cloud_contrast,
                        Some((hot_end, peak)),
                    )
                    .map(|m| (cut, novo_view3d::Overlay::Mesh(m)));
                }
                if let Some((_, o)) = &mode.moving_mesh {
                    all.push(o.clone());
                }
            }
            mode.view.set_overlays(all);
            if tracing || (moving_on && mode.move_controls.playing) {
                ui.ctx().request_repaint();
            } else {
                ui.ctx()
                    .request_repaint_after(super::motion::frame_spacing(ui.ctx()));
            }
        }
        // A dragged part would land beside the rail it is drawn in front of.
        mode.view.drag_items = mode.controls.move_items
            && mode.controls.explode.is_none()
            && !lineup
            && !mode.measure.on
            && mode.place.armed.is_none();
        mode.view.state.display.shadows = mode.controls.shadows;
        // What the build order step adds is drawn in the soft "related" blue.
        mode.view.state.related = match (mode.controls.assembly, &mode.built) {
            (Some(at), Some((_, _, scene))) => {
                novo_view3d::assembly::added(&mode.assembly_steps, at, scene)
            }
            _ => BTreeSet::new(),
        };
        mode.view.state.display.finish = mode.controls.finish;
        // Switching occlusion off and on asks for full quality back, the same
        // as "Restore quality" (one governor, one restore path).
        if mode.controls.ssao && !mode.view.state.display.ssao {
            mode.view.reset_quality();
        }
        mode.view.state.display.ssao = mode.controls.ssao;
        mode.view.state.display.dimensions = mode.controls.dimensions && !lineup;
        mode.view.state.display.edges = !self.settings.view3d.hide_edges;
        mode.view.state.display.labels = !self.settings.view3d.hide_labels;
        mode.view.state.display.unit = prefs::unit_of(&self.settings.view3d);
        // The choice lives in the settings, so it survives a restart.
        mode.view.state.display.trackpad_pans = self.settings.trackpad_pans;
        mode.view.state.display.missing_marks = mode.controls.missing_data;
        // The toolbar sits in the view's corner; the door goes where it says.
        let limit = model::door_limit_deg(project, id);
        let view_rect = ui.available_rect_before_wrap();
        mode.controls.ssao_available = mode.view.occlusion_available();
        mode.controls.models_text = mode.models.counts().text();
        mode.controls.reduced = mode.view.stepped_down().is_some() || mode.view.occlusion_paused();
        let was_measuring = mode.measure.on;
        // Every switch of the toolbar edits a snapshot of the registry; what
        // changed is written to the option's owner after it is drawn.
        let before = options::snapshot(mode, &self.cabinet.heat, self.settings.trackpad_pans);
        let mut values = before.clone();
        let changed = controls::toolbar(
            ui.ctx(),
            view_rect,
            &mut mode.controls,
            &mut values,
            limit,
            &self.settings.camera_views,
            &mut mode.view.state.section,
            &|| mode.built.as_ref().map(|(_, _, scene)| scene.bounds()),
        );
        let mut owners = options::Owners {
            controls: &mut mode.controls,
            emc: &mut mode.emc,
            wire_runs: &mut mode.wire_runs,
            measure: &mut mode.measure,
            section: &mut mode.view.state.section,
            heat: &mut self.cabinet.heat,
            trackpad_pans: &mut self.settings.trackpad_pans,
        };
        for (option, on) in before.changes(&values) {
            owners.write(option, on);
        }
        // The fit frames the cabinet above the strip; turning Build order on
        // or off refits once so the plate is not under it.
        let stripped = mode.controls.assembly.is_some() || mode.controls.wire_it.is_some();
        mode.view.bottom_inset =
            build_order::inset(ui.ctx(), view_rect, mode.controls.assembly.is_some()).max(
                wire_it::inset(ui.ctx(), view_rect, mode.controls.wire_it.is_some()),
            );
        if stripped != mode.strip_fitted {
            mode.strip_fitted = stripped;
            mode.pending = Some(Pending::Fit);
        }
        if let (Some(plan), Some(at)) = (&wire_plan, mode.controls.wire_it.as_mut()) {
            let drawn_here = plan
                .steps
                .get(*at)
                .is_some_and(|s| s.path.as_ref().is_some_and(|p| p.plate == id));
            let print_flag = self
                .wb
                .flags
                .store
                .at(
                    &novo_flags::Anchor::Job(super::flags::wiring::job::WIRE_IT.into()),
                    false,
                )
                .first()
                .map(|f| (*f).clone());
            let asked = wire_it::strip(
                ui.ctx(),
                view_rect,
                at,
                project,
                plan,
                drawn_here,
                print_flag.as_ref(),
            );
            if asked.flag.is_some() {
                self.wb.flags.open = asked.flag;
            }
            mode.wire_it.pending.extend(asked.ticks);
            if asked.print {
                self.wb.queued.push("export.wireit");
            }
            if asked.leave {
                mode.controls.wire_it = None;
            }
        }
        // The steps come with the scene: while a worker is still building it
        // there are none yet, and the strip would claim the cabinet has no
        // layout. It appears with the first steps.
        let steps_pending = mode.assembly_steps.is_empty() && mode.scene_job.is_some();
        let strip = if steps_pending {
            None
        } else {
            build_order::strip(
                ui.ctx(),
                view_rect,
                &mut mode.controls.assembly,
                &mode.assembly_steps,
                build_stale.as_deref(),
            )
        };
        match strip {
            Some(build_order::Print::All) => {
                self.wb.queued.push("export.workpack");
            }
            Some(build_order::Print::Step(mark)) => {
                if let Some((id, _, _)) = &mode.built {
                    self.wb.workpack_step = Some((*id, mark));
                    self.wb.queued.push("export.workpack_step");
                }
            }
            None => {}
        }
        mode.view.top_inset = controls::toolbar_inset(ui.ctx(), view_rect);
        match changed.views {
            Some(ViewsAction::Save) => {
                // The menu disables Save when it is full.
                views::save(&mut self.settings.camera_views, &mode.view.camera);
            }
            Some(ViewsAction::Go(i)) => {
                if let Some(b) = self.settings.camera_views.get(i) {
                    mode.view
                        .go_to_camera(views::camera_of(b), now, self.settings.reduce_motion);
                }
            }
            Some(ViewsAction::Delete(i)) if i < self.settings.camera_views.len() => {
                self.settings.camera_views.remove(i);
            }
            _ => {}
        }
        if was_measuring && !mode.measure.on {
            mode.measure.clear();
        }
        if std::mem::take(&mut mode.controls.restore) {
            mode.view.reset_quality();
        }
        let stale = run_heat(
            &mut self.cabinet.heat,
            project,
            id,
            stored.as_ref(),
            ambient,
        );
        {
            // The cooling advice window follows the Heat strip's button and
            // the command, whether or not the Heat panel is open.
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let heat = &mut self.cabinet.heat;
            heat.advice.poll(ui.ctx());
            if heat.advice.take_request() {
                let fans = crate::app::heat::sweep::fans_of(&mut heat.cooling, project);
                heat.advice
                    .start(project, id, ambient, &heat.settings, fans, &tag_of);
            }
            if heat.advice.is_open() {
                let fans = crate::app::heat::sweep::fans_of(&mut heat.cooling, project);
                let rows = crate::app::heat::sweep::three_d_rows(heat);
                heat.advice
                    .observe(rows, &heat.settings.vents, project.revision());
                let now_key =
                    crate::app::heat::sweep::key_of(project, id, ambient, &heat.settings, &fans);
                // At the right edge: the cabinet in the middle stays visible,
                // so a fan that was just added can be seen without closing it.
                let at = heat_view::advice_pos(view_rect);
                match heat.advice.show(ui.ctx(), 2, now_key, at) {
                    Some(crate::app::heat::sweep::Ask::Again) => heat.advice.request(),
                    Some(crate::app::heat::sweep::Ask::Add(c)) => {
                        crate::app::heat::sweep::add_pair(&mut heat.settings, &c);
                        heat.advice
                            .set_added(crate::app::heat::sweep::added_text(&c));
                        heat.advice.record_added(&c, &heat.settings.vents);
                        heat.on = true;
                    }
                    None => {}
                }
            }
        }
        {
            // The Cooling what-if follows its Heat strip button and the
            // command; it lives here because the preview is drawn here.
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let heat = &mut self.cabinet.heat;
            heat.whatif.poll(ui.ctx());
            heat.whatif.take_request();
            if heat.whatif.take_go() {
                let fans = crate::app::heat::sweep::fans_of(&mut heat.cooling, project);
                heat.whatif
                    .start(project, id, ambient, &heat.settings, fans, &tag_of);
            }
            if heat.whatif.is_open() {
                let fans = crate::app::heat::sweep::fans_of(&mut heat.cooling, project);
                let now_key = heat.whatif.ambient_used().map(|a| {
                    crate::app::heat::sweep::key_of(project, id, a, &heat.settings, &fans)
                });
                let at = heat_view::whatif_pos(view_rect);
                let room = heat_view::whatif_room(view_rect);
                heat.whatif.left_out = any_left_out;
                // Not while a run is going on or its result is out of date: the
                // same guard as the cooling advice comparison.
                let current = crate::app::heat::sweep::three_d_rows(heat).is_some();
                let stopped = heat
                    .notice
                    .as_deref()
                    .is_some_and(|n| n.starts_with("Stopped"));
                heat.whatif.run_over = heat.solution().filter(|_| current).map(|sol| {
                    let devices = sol.snapshot.devices.iter();
                    // By the margin, as the labels word it: an unfinished run
                    // marks a device over its limit as only marginal.
                    let over = devices
                        .filter(|d| d.loss_w > 0.0 && d.margin_k.is_some_and(|m| m < 0.0))
                        .count();
                    crate::app::heat::whatif::ThreeD {
                        over,
                        ambient_c: ambient,
                        finished: sol.snapshot.progress.converged,
                        stopped,
                    }
                });
                heat.whatif.show(ui.ctx(), 2, now_key, ambient, at, room);
            }
        }
        {
            // The Cooler layout window and its search live here too; the
            // suggestions on the plate are drawn in the Cabinet view.
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let heat = &mut self.cabinet.heat;
            heat.layout.poll(ui.ctx());
            if heat.layout.take_request() {
                let scenario = heat.current_scenario();
                heat.layout.start(project, id, scenario, &tag_of);
            }
            let now_key = heat.current_scenario().map(|(_, k)| k);
            let at = heat_view::whatif_pos(view_rect);
            if let Some(crate::app::heat::layout::Ask::Apply(s, moves)) =
                heat.layout.show(ui.ctx(), now_key, at)
            {
                heat.layout_apply = Some((s, moves));
            }
        }
        if heat_on {
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let heat_running = self.cabinet.heat.running();
            let has_result = self.cabinet.heat.solution().is_some();
            let suggestion = self
                .cabinet
                .heat
                .solution()
                .and_then(|sol| vents::suggestion(&sol, &mut self.cabinet.heat.cooling));
            let shown = vents::Shown {
                flows: &vent_flows,
                running: heat_running,
                stale: stale && has_result,
                suggestion: suggestion.as_ref(),
            };
            if let Some(raw) = heat_view::show(
                ui.ctx(),
                view_rect,
                &mut self.cabinet.heat,
                stale,
                &tag_of,
                vent_enclosure.as_ref(),
                &shown,
                false,
            ) {
                let item = ItemId::new(ItemKind::Device, raw);
                if scene.get(item).is_some() {
                    mode.view.state.selection = BTreeSet::from([item]);
                    mode.view
                        .fit(scene, ui.input(|i| i.time), options.reduced_motion);
                }
            }
        } else {
            // A closed panel marks nothing in the cabinet.
            self.cabinet.heat.settings.hovered = None;
        }
        if let Some(text) = empty_hint {
            ui.painter().text(
                view_rect.center_bottom() - egui::vec2(0.0, 40.0),
                egui::Align2::CENTER_BOTTOM,
                text,
                egui::FontId::proportional(14.0),
                ui.visuals().weak_text_color(),
            );
        }
        mode.stats.frame(ui.ctx(), view_rect, &mut mode.view);
        mode.hints.show(ui.ctx(), view_rect);
        mode.controls.clamp_door(limit);
        let target = mode.controls.door_target(limit);
        if lineup {
            // Each section has its own door. The slider opens the doors of the sections that
            // hold the selection, all of them while nothing is selected.
            let picked: Vec<f32> = mode
                .view
                .state
                .selection
                .iter()
                .filter_map(|i| scene.get(*i))
                .map(|i| scene.world_bounds(i).center().x)
                .collect();
            for s in &mode.lineup {
                let group = novo_view3d::build::lineup::door_group(s.index);
                let mine = picked.is_empty() || picked.iter().any(|x| *x >= s.x0 && *x <= s.x1);
                // Each door stops at its own limit.
                let deg = match (mine, s.door_max_deg) {
                    (true, Some(max)) => target.min(max as f32),
                    (true, None) => 0.0,
                    _ => 0.0,
                };
                if let Some(angle) = open_angle(scene, group, deg) {
                    mode.view
                        .set_door(group, angle, now, options.reduced_motion);
                }
            }
        } else if let Some(angle) = open_angle(scene, DOOR_HINGE, target) {
            mode.view
                .set_door(DOOR_HINGE, angle, now, options.reduced_motion);
        }
        // Opening the door from closed frames the cabinet with the door as far
        // open as it goes, once; the slider after that moves nothing else.
        let door_open = target > 0.0;
        if door_open
            && !mode.door_was_open
            && !lineup
            && let Some(max) = limit.and_then(|l| open_angle(scene, DOOR_HINGE, l as f32))
        {
            mode.view
                .fit_with_door(scene, DOOR_HINGE, max, now, options.reduced_motion);
        }
        mode.door_was_open = door_open;
        let shown = match &solution {
            Some(sol) if mode.heat.devices => {
                let key = (
                    scene.revision,
                    sol.id,
                    mode.heat.scale.map(|(a, b)| (a.to_bits(), b.to_bits())),
                );
                if !matches!(&mode.heat_scene, Some((k, _)) if *k == key) {
                    let place = Place {
                        plate_x: sol.plate[0],
                        plate_y: sol.plate[1],
                        frame: scene.frame,
                    };
                    let tinted = crate::app::heat::three_d::tint_shown(
                        mode.home.as_deref(),
                        scene,
                        &sol.snapshot,
                        sol.ambient,
                        place,
                        mode.heat.scale,
                        sol.id,
                    );
                    mode.heat_scene = Some((key, Arc::new(tinted)));
                }
                mode.heat_scene.as_ref().map(|(_, s)| s)
            }
            _ => None,
        };
        let emc_scene = match shown {
            None => mode.emc.tinted(scene, dark),
            Some(_) => None,
        };
        // Live colours go on top. Heat keeps its own colours on the devices.
        let drawn = emc_scene.as_ref().unwrap_or(shown.unwrap_or(scene));
        let live_scene = self
            .wb
            .live
            .on
            .then(|| self.wb.live.cabinet.tinted(drawn, shown.is_none()));
        let out = mode.view.show(
            ui,
            live_scene.as_ref().unwrap_or(drawn),
            &mode.library,
            &Look::for_theme(theme),
            options,
        );
        super::cabinet::bar::note_rect_in(ui, "workspace.view3d", "3D canvas", out.rect, false);
        // For the QA harness only (`click_device3d`, `drag_device3d`): where each device is
        // drawn now, as window points, so a lesson walk can press on a part in the 3D view.
        if std::env::var_os("KOPERCAD_CONTROL_SHOTS").is_some() {
            let at: Vec<(u64, [f32; 2])> = scene
                .items
                .iter()
                .filter(|i| i.id.kind == ItemKind::Device)
                .filter_map(|i| {
                    let c = scene.world_bounds(i).center();
                    let p = mode.view.project(out.rect, scene, c)?;
                    Some((i.id.raw, [p.x, p.y]))
                })
                .collect();
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("qa_view3d_devices"), at));
        }
        // A save asked for from another workspace waits for the first shown
        // (and fitted) camera.
        if mode.save_view && mode.view.is_fitted() {
            mode.save_view = false;
            mode.notice = Some(
                if views::save(&mut self.settings.camera_views, &mode.view.camera) {
                    "View saved: Views menu in the 3D view pane"
                } else {
                    "The Views menu holds twelve views: forget one first"
                },
            );
        }
        mode.view.state.hover = out.hover;
        if lineup
            && let Some(item) = out.double_clicked
            && let Some(it) = scene.get(item)
        {
            let x = scene.world_bounds(it).center().x;
            mode.open_section = mode
                .lineup
                .iter()
                .find(|s| x >= s.x0 && x <= s.x1)
                .map(|s| s.tag.clone());
        }
        // Measure: a click picks a point; selection stays as it is.
        if mode.measure.on {
            if let Some(click) = &out.clicked {
                let point = click
                    .point
                    .or_else(|| out.plate_point.map(|(x, y)| scene.frame.world(x, y, 0.0)));
                if let Some(point) = point {
                    mode.measure.click(point, click.id);
                }
            }
            let reading = mode
                .measure
                .reading(&scene.frame, load(project, id).as_ref());
            if let (Some(r), Some(mid)) = (reading, mode.measure.midpoint())
                && let Some(at) = mode.view.project(out.rect, scene, mid)
            {
                let pal = crate::theme::ui_palette();
                let font = egui::FontId::proportional(13.0);
                let text = measure::length(r.distance, prefs::unit_of(&self.settings.view3d));
                let galley = ui.painter().layout_no_wrap(text, font, pal.sunken);
                let chip = egui::Rect::from_center_size(at, galley.size() + egui::vec2(12.0, 6.0));
                ui.painter().rect_filled(chip, 4.0, pal.warning);
                ui.painter()
                    .galley(chip.min + egui::vec2(6.0, 3.0), galley, pal.sunken);
            }
            if measure::readout(
                ui.ctx(),
                out.rect,
                &mode.measure,
                reading,
                prefs::unit_of(&self.settings.view3d),
            ) {
                mode.measure.clear();
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if mode.measure.has_pins() {
                    mode.measure.clear();
                } else {
                    mode.measure.on = false;
                }
            }
        }
        if let Some(line) = model::shell_problem(project, id) {
            // A chosen enclosure lacks a number: no guessed body is drawn.
            let pal = crate::theme::ui_palette();
            ui.painter().text(
                out.rect.left_bottom() + egui::vec2(12.0, -12.0),
                egui::Align2::LEFT_BOTTOM,
                line,
                egui::FontId::proportional(13.0),
                pal.warning,
            );
        }
        if mode.emc.on
            && let Some(pic) = mode.emc.picture().cloned()
        {
            if mode.emc.layers.spots
                && mode.controls.explode.is_none()
                && let Some(h) = super::emc::view::paint_badges(
                    ui,
                    &mode.view,
                    out.rect,
                    scene,
                    &pic,
                    mode.emc.selected,
                    dark,
                )
            {
                mode.emc.selected = (mode.emc.selected != Some(h)).then_some(h);
            }
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(|c| format!("-{c}")))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            super::emc::view::panel(
                ui.ctx(),
                view_rect,
                heat_view::CUBE_SIZE + 20.0,
                &mut mode.emc,
                &tag_of,
            );
            // The lesson anchors are the plate's; the 3D panel has none.
            mode.emc.marks.clear();
            super::emc::view::legend(ui.ctx(), view_rect, &mode.emc, dark);
        }
        if mode.heat.labels
            && let Some(sol) = &solution
        {
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let labels = heat_labels::labels(&sol.snapshot, &tag_of);
            heat_labels::paint(
                ui,
                &mode.view,
                out.rect,
                scene,
                &labels,
                stale || self.cabinet.heat.running(),
            );
        }
        if mode.heat.paths
            && let Some(sol) = &solution
        {
            let tag_of = |raw: u64| {
                project
                    .get::<Device>(DeviceId::from(raw))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| format!("device {raw}"))
            };
            let rows = heat_modes::path_rows(&sol.snapshot);
            heat_modes::paint_paths(
                ui,
                &mode.view,
                out.rect,
                scene,
                &rows,
                &tag_of,
                stale || self.cabinet.heat.running(),
            );
        }
        // The openings of the Heat panel, labelled where they are: a click on a
        // label opens that opening in the Vents and fans panel.
        if !mode.vent_markers.is_empty() {
            let action = crate::app::heat::openings::paint_labels(
                ui,
                &mode.view,
                out.rect,
                scene,
                &mode.vent_markers,
            );
            if let Some(i) = action.clicked {
                self.cabinet.heat.settings.selected = Some(i);
            }
            let settings = &mut self.cabinet.heat.settings;
            // The view's own pointer ray is only set while it is hovered, which it is
            // not while a label is being dragged: build it from the pointer.
            let pointer_ray = ui.input(|i| i.pointer.latest_pos()).map(|p| {
                let r = out.rect;
                let ndc = glam::Vec2::new(
                    (p.x - r.min.x) / r.width().max(1.0) * 2.0 - 1.0,
                    1.0 - (p.y - r.min.y) / r.height().max(1.0) * 2.0,
                );
                mode.view.camera.ray(ndc, r.width() / r.height().max(1.0))
            });
            match (action.drag, pointer_ray, &vent_enclosure) {
                (Some(d), Some(ray), Some(e)) => {
                    let marker = mode.vent_markers.iter().find(|m| m.index == d.index);
                    let hit =
                        marker.and_then(|m| ray.plane_hit(m.centre, m.outward).map(|t| ray.at(t)));
                    if d.started {
                        settings.selected = Some(d.index);
                        mode.vent_drag = hit
                            .zip(settings.vents.get(d.index).copied())
                            .map(|(h, spec)| (d.index, h, spec));
                    }
                    if let (Some((i, start, from)), Some(now)) = (mode.vent_drag, hit)
                        && i == d.index
                        && i < settings.vents.len()
                    {
                        let to = crate::app::heat::openings::dragged_to(&from, start, now, e);
                        if to != settings.vents[i] {
                            settings.begin_edit();
                            settings.vents[i] = to;
                        }
                    }
                    if d.stopped {
                        mode.vent_drag = None;
                    }
                }
                (None, ..) => mode.vent_drag = None,
                _ => {}
            }
        }
        // Problem triangles on the parts they concern (lane T3): the flags of
        // the store, then the refusals of this view's edits.
        let flag_hit = {
            let extra: Vec<(novo_flags::Anchor, glam::Vec3)> = mode
                .vent_markers
                .iter()
                .map(|m| (novo_flags::Anchor::Opening(m.index.to_string()), m.centre))
                .collect();
            let layer = flags::Layer {
                view: &mode.view,
                rect: out.rect,
                scene,
                extra: &extra,
            };
            if mode.controls.duct_fill
                && let Some((_, _, fills)) = &mode.duct_fill
            {
                duct_fill::paint(ui, &layer, &duct_fill::cues(fills));
            }
            let mut shown = if mode.controls.flag_markers {
                self.wb.flags.store.list(false)
            } else {
                Vec::new()
            };
            if mode.controls.flag_markers {
                shown.extend(mode.flags.live(ui.ctx()));
            }
            flags::paint(ui, &layer, &shown)
        };
        if let Some(hit) = flag_hit.filter(|h| !h.transient) {
            self.wb.flags.open = Some((hit.flag, hit.at));
        }
        // The device tip would cover an open flag popover.
        if let Some(hover) = out.hover.filter(|h| h.kind == ItemKind::Device)
            && !mode.mv.dragging()
            && self.wb.flags.open.is_none()
        {
            let solution = self.cabinet.heat.solution();
            let row = solution.as_ref().and_then(|sol| {
                let row = sol.snapshot.devices.iter().find(|d| d.id == hover.raw)?;
                Some((row, sol.ambient))
            });
            if let Some(tip) = tip::tip(
                project,
                DeviceId::from(hover.raw),
                row,
                self.cabinet.heat.live.is_stale(),
            ) {
                tip::show(ui.ctx(), &tip);
            }
        }
        // Wire runs: a card for the wire under the pointer, the Run card for
        // the picked wires, and the list.
        if mode.controls.layers.wires && out.hover.is_some_and(|h| h.kind == ItemKind::Wire) {
            runs::ensure(
                ui.ctx(),
                ui.input(|i| i.time),
                &mut mode.runs_settle,
                &mut mode.wire_facts,
                &mut mode.undrawn,
                project,
                id,
                revision,
            );
        }
        let wire_facts = mode
            .wire_facts
            .as_ref()
            .filter(|(s, r, _)| *s == id && *r == revision)
            .map(|(_, _, f)| f);
        if let (Some(facts), Some(h), Some(at)) = (
            wire_facts,
            out.hover.filter(|h| h.kind == ItemKind::Wire),
            ui.input(|i| i.pointer.hover_pos()),
        ) && let Some(f) = facts.get(&h.raw)
            && !mode.mv.dragging()
        {
            let live = self
                .wb
                .live
                .on
                .then(|| self.wb.live.cabinet.parts.wire_words(h.raw));
            wires::hover_card(ui.ctx(), at, f, live.as_deref());
        }
        if let Some(facts) = wire_facts {
            let chosen = runs::picked(facts, &mode.view.state.selection);
            let in_ducts = runs::duct_runs(facts, &mode.view.state.selection);
            let undrawn = mode
                .undrawn
                .as_ref()
                .filter(|(s, r, _)| *s == id && *r == revision)
                .map_or(&[][..], |(_, _, u)| u.as_slice());
            let list = mode.wire_runs.then_some(runs::ListInput {
                all: facts,
                undrawn,
            });
            let asked = runs::panel(
                ui.ctx(),
                out.rect,
                heat_on,
                list,
                &chosen,
                &in_ducts,
                &mode.view.state.selection,
            );
            if let Some(asked) = asked {
                if let Some(w) = asked.list.select {
                    mode.view.state.selection = BTreeSet::from([ItemId::new(ItemKind::Wire, w)]);
                }
                if asked.list.close {
                    mode.wire_runs = false;
                }
                if asked.list.cut_list {
                    self.wb.queued.push("report.cutlist");
                }
                if let Some(cores) = asked.card.select_cores {
                    let cores: BTreeSet<ItemId> = cores
                        .into_iter()
                        .filter(|w| facts.contains_key(w))
                        .map(|w| ItemId::new(ItemKind::Wire, w))
                        .collect();
                    if !cores.is_empty() {
                        mode.view.state.selection = cores;
                    }
                } else if asked.card.clear {
                    mode.view.state.selection.clear();
                }
            }
        }
        // Placing: the pointer moves the landing box, a click drops the
        // device, Escape lets go of it.
        let placing = mode.place.armed.is_some();
        let mut place_drop = None;
        if mode.place.open {
            let tag_of = |d: u64| {
                project
                    .get::<Device>(DeviceId::from(d))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_default()
            };
            let items: Vec<(u64, String, String)> = stored_layout
                .as_ref()
                .map(|l| {
                    l.unplaced(&cands)
                        .into_iter()
                        .map(|c| {
                            let size = format!("{} x {} mm", c.size.width, c.size.height);
                            (c.id, tag_of(c.id), size)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if place::panel(ui.ctx(), out.rect, &mut mode.place, &items).close {
                mode.place.toggle();
            }
        }
        if mode.place.armed.is_some() {
            mode.place.pointer = out.plate_point;
            ui.ctx().request_repaint();
            if out.clicked.is_some()
                && let Some(l) = stored_layout
                    .as_ref()
                    .and_then(|lay| mode.place.landing(lay, &cands))
            {
                let plate = stored_layout
                    .as_ref()
                    .map(|lay| (lay.plate.width, lay.plate.height));
                if plate.is_some_and(|(w, h)| place::off_plate(&l, w, h)) {
                    // Outside the plate: nothing is dropped, the device stays armed.
                    mode.notice = Some("Off the plate: pick a spot on the plate");
                } else {
                    place_drop = Some((l.item.raw, l.at.0, l.at.1));
                    mode.place.armed = None;
                }
            } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                mode.place.armed = None;
            }
        } else if mode.place.open
            && !ui.ctx().text_edit_focused()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            // Nothing armed: a second Esc closes the list and Select is back.
            mode.place.open = false;
        }
        let state = &mut mode.view.state;
        if mode.probe.on
            && let Some(sol) = &solution
        {
            let place = Place {
                plate_x: sol.plate[0],
                plate_y: sol.plate[1],
                frame: scene.frame,
            };
            let plane = mode.heat.slice.then(|| {
                let a = mode.heat.axis;
                (
                    a,
                    crate::app::heat::three_d::slice_offset(&sol.snapshot, a, mode.heat.slice_at),
                )
            });
            // A point belongs to the result it was read from.
            mode.probe.bind(sol.id);
            if let Some(click) = &out.clicked {
                let hit = crate::app::heat::probe::locate(&sol.snapshot, place, &click.ray, plane);
                if mode.probe.line_on {
                    if let Some(p) = hit {
                        mode.probe.line_click(p);
                    }
                } else {
                    mode.probe.at = hit;
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                mode.probe.at = None;
                mode.probe.clear_line();
            }
            // Without a clicked point the strip shows what is under the pointer.
            let (at, pointed) = match mode.probe.at {
                Some(at) => (Some(at), false),
                None => (
                    out.hover_ray.and_then(|r| {
                        crate::app::heat::probe::locate(&sol.snapshot, place, &r, plane)
                    }),
                    true,
                ),
            };
            let text = crate::app::heat::probe::strip_text(
                at.map(|at| crate::app::heat::probe::read(&sol.snapshot, sol.ambient, at)),
                pointed,
            );
            if mode.probe.set_text(text) {
                ui.ctx().request_repaint();
            }
            if out.hover_ray.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        } else if !mode.probe.text.is_empty() {
            mode.probe.text.clear();
        }
        // The surface under the pointer, while the probe does not read the air.
        let surface_text = match (&solution, out.hover_ray) {
            (Some(sol), Some(ray)) if !mode.probe.on => {
                let place = Place {
                    plate_x: sol.plate[0],
                    plate_y: sol.plate[1],
                    frame: scene.frame,
                };
                crate::app::heat::surfaces::hit(&sol.snapshot, place, &ray, &mode.heat)
                    .map(|h| h.text())
                    .unwrap_or_default()
            }
            _ => String::new(),
        };
        if surface_text != mode.probe.surface_text {
            mode.probe.surface_text = surface_text;
            ui.ctx().request_repaint();
        }
        let probing = mode.probe.on && solution.is_some();
        if let Some(click) = out
            .clicked
            .as_ref()
            .filter(|_| !placing && !probing && !mode.measure.on)
        {
            let extend = click.modifiers.shift || click.modifiers.command;
            match click.id {
                Some(id) if extend => {
                    if !state.selection.remove(&id) {
                        state.selection.insert(id);
                    }
                }
                Some(id) => state.selection = BTreeSet::from([id]),
                None if !extend => state.selection.clear(),
                None => {}
            }
        }
        // Right-click: select what is under the pointer and offer the same
        // actions as the Cabinet's plate menu, plus the view's own.
        if let Some((pos, item)) = out.context {
            use super::cabinet::menu::{Face, PlateMenu, Target};
            let target = match item {
                Some(i) if i.kind == ItemKind::Device => {
                    state.selection = BTreeSet::from([i]);
                    Target::Device(i.raw)
                }
                Some(i) if matches!(i.kind, ItemKind::Rail | ItemKind::Duct) => {
                    state.selection = BTreeSet::from([i]);
                    self.cabinet.rails.selected = Some(i.raw);
                    Target::Rail(i.raw)
                }
                _ => Target::Plate,
            };
            mode.menu = Some(PlateMenu::new(Face::View3d, target, pos));
        }
        if let Some(command) = super::cabinet::menu::show(ui.ctx(), &mut mode.menu, &self.wb.keymap)
        {
            self.wb.queued.push(command);
        }
        if let Some(items) = &out.marquee {
            if !ui.input(|i| i.modifiers.shift || i.modifiers.command) {
                state.selection.clear();
            }
            state.selection.extend(items.iter().copied());
        }

        // A gland: click it to pick it up, click the plate edge to put it down.
        let gland_ask = mode.glands.step(
            project,
            id,
            out.plate_point,
            out.clicked.is_some() && !mode.measure.on && mode.place.armed.is_none(),
            ui.input(|i| i.key_pressed(egui::Key::Escape)),
        );
        if mode.glands.armed.is_some() || mode.glands.shown != mode.glands.key() {
            ui.ctx().request_repaint();
        }
        // Dragging a device, rail or duct moves it by the Cabinet's rules.
        let mut edits = Vec::new();
        edits.extend(
            place_drop.map(|(d, x, y)| moves::Edit::Device(moves::DeviceEdit::Drop(d, x, y))),
        );
        if let Some(stored) = load(project, id) {
            if let Some(d) = &out.item_drag
                && !mode.mv.dragging()
            {
                let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                if !state.selection.contains(&d.id) && !extend {
                    state.selection = BTreeSet::from([d.id]);
                } else if !state.selection.contains(&d.id) {
                    state.selection.insert(d.id);
                }
            }
            // A device on a wall, roof, floor or extra plate moves on its own
            // surface; the plate's rules do not apply to it.
            let surface_drag = out.item_drag.as_ref().and_then(|d| {
                let sum = super::cabinet::surfaces::summarize(project, id)?;
                surface_devices::landing(&sum, &stored, &model::inputs(project, id), d)
            });
            match &surface_drag {
                Some(land) if land.done => edits.push(moves::Edit::Device(
                    moves::DeviceEdit::Drop(land.device, land.at.0, land.at.1),
                )),
                Some(_) => ui.ctx().request_repaint(),
                None => {}
            }
            let plate_drag = out.item_drag.filter(|_| surface_drag.is_none());
            mode.surface_drag = surface_drag.filter(|l| !l.done);
            let (_, edit) = mode.mv.step(&stored, &state.selection, plate_drag);
            edits.extend(edit);
            if mode.mv.dragging() {
                ui.ctx().request_repaint();
            }
            let keys = std::mem::take(&mut self.cabinet.keys);
            // Arrow keys nudge the selection while the pointer is over the
            // view and no text field has the keys. Plain Up and Down reach
            // the app as the schematic's strip commands, so those count too.
            if !ui.ctx().egui_wants_keyboard_input()
                && ui
                    .input(|i| i.pointer.hover_pos())
                    .is_some_and(|p| out.rect.contains(p))
            {
                let strip = |name: &str| keys.iter().filter(|k| *k == name).count() as i32;
                let (dir, step) = ui.input(|i| {
                    let k = |key| i32::from(i.key_pressed(key));
                    let dx = k(egui::Key::ArrowRight) - k(egui::Key::ArrowLeft);
                    let raw = k(egui::Key::ArrowDown) - k(egui::Key::ArrowUp);
                    let cmd = strip("terminal.strip_down") - strip("terminal.strip_up");
                    let dy = if cmd != 0 { cmd } else { raw };
                    (
                        (dx.signum(), dy.signum()),
                        Step::from_modifiers(i.modifiers),
                    )
                });
                let plate = nudge::nudge(&stored, &state.selection, dir, step);
                let surfaces = super::cabinet::surfaces::summarize(project, id).and_then(|sum| {
                    surface_devices::nudge(&sum, &stored, &state.selection, dir, step)
                });
                edits.extend(surface_devices::merge(plate, surfaces));
            }
            edits.extend(moves::key_edits(&keys, &state.selection, &stored));
        } else {
            self.cabinet.keys.clear();
        }

        // The devices selected in 3D reach the Cabinet, and show their data.
        let devices: Vec<u64> = state
            .selection
            .iter()
            .filter(|i| i.kind == ItemKind::Device)
            .map(|i| i.raw)
            .collect();
        let selected_rails: Vec<u64> = state
            .selection
            .iter()
            .filter(|i| matches!(i.kind, ItemKind::Rail | ItemKind::Duct))
            .map(|i| i.raw)
            .collect();
        let mut ask = None;
        let mut model_message = None;
        if devices.len() >= 2
            && let Some(op) = align::strip(ui.ctx(), out.rect, devices.len())
        {
            self.wb.queued.push(
                align::OPS
                    .iter()
                    .find(|o| o.3 == op)
                    .map_or("view.3d_align_left", |o| o.0),
            );
        }
        if let Some(stored) = load(project, id) {
            if let [one] = devices.as_slice()
                && !mode.position.hidden
            {
                mode.position.model = mode.models.row(*one);
                // A device on the door or another surface reads and types its
                // place on that surface, not on the plate.
                let on_surface = stored.off_plate.get(one).and_then(|name| {
                    super::cabinet::surfaces::summarize(project, id).and_then(|sum| {
                        super::cabinet::surfaces::surface_layout(&stored, &sum, name)
                    })
                });
                edits.extend(mode.position.show(
                    ui.ctx(),
                    out.rect,
                    on_surface.as_ref().unwrap_or(&stored),
                    *one,
                ));
                if let Some(turn) = mode.position.turned.take() {
                    let depth = self.backend.document().map_or(0, |d| d.undo_depth());
                    model_message = mode.models.turn(*one, turn, depth);
                }
            }
            if state.selection != mode.synced.1 {
                self.cabinet.view.selection.apply(
                    devices.iter().map(|d| novo_canvas::cabinet::box_item(*d)),
                    novo_canvas::selection::SelectOp::Replace,
                );
                mode.synced = (
                    self.cabinet.view.selection.revision(),
                    state.selection.clone(),
                );
            }
            if !devices.is_empty() {
                let tag_of = |d: u64| {
                    project
                        .get::<Device>(DeviceId::from(d))
                        .and_then(|d| d.tag.device_code().map(str::to_owned))
                        .unwrap_or_default()
                };
                let store = &self.wb.flags.store;
                let flags_of = |d: u64| super::cabinet::flags::device_flags(store, &stored, id, d);
                let facts =
                    cabinet_inspector::gather(project, id, &stored, &stored, &devices, &flags_of);
                ask = cabinet_inspector::overlay(
                    ui.ctx(),
                    view_rect,
                    // Left, under the toolbar: the right edge is the view cube
                    // and the Heat panel, the bottom left the statistics.
                    cabinet_inspector::Room {
                        left: true,
                        top: Some(controls::below(ui.ctx())),
                        bottom: if self.view3d.stats.shown {
                            stats::ROOM
                        } else {
                            0.0
                        },
                    },
                    &facts,
                    project,
                    &mut self.cabinet.panel_fields,
                    cabinet_inspector::DoorView {
                        state: &mut self.cabinet.door,
                        layout: &stored,
                        tag_of: &tag_of,
                        plates: &mut self.cabinet.maker_plates,
                    },
                );
            }
        }
        // One rail or duct selected: its values to type, in millimetres.
        let mut rail_ask = None;
        if devices.is_empty()
            && let [rail] = selected_rails.as_slice()
            && let Some(stored) = load(project, id)
        {
            let tag_of = |d: u64| {
                project
                    .get::<Device>(DeviceId::from(d))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_default()
            };
            rail_ask = rail::card(
                ui.ctx(),
                (
                    view_rect,
                    if self.view3d.stats.shown {
                        stats::ROOM
                    } else {
                        0.0
                    },
                ),
                &mut self.cabinet.rails,
                project,
                &stored,
                *rail,
                &tag_of,
            );
            let typed_problems = std::mem::take(&mut self.cabinet.rails.typed_problems);
            if !typed_problems.is_empty() {
                let title = if stored.ducts.iter().any(|d| d.id == *rail) {
                    "Duct values clash"
                } else {
                    "Rail values clash"
                };
                let anchor = if title.starts_with("Duct") {
                    novo_flags::Anchor::Duct(rail.to_string())
                } else {
                    novo_flags::Anchor::Rail(rail.to_string())
                };
                self.view3d
                    .flags
                    .typing(title, &typed_problems, vec![anchor]);
            }
        } else {
            // The card is closed: a refusal shown on it goes with it.
            rail::forget_other_refusal(&mut self.cabinet.rails, None);
        }
        if let Some(ask) = ask {
            let layout = load(project, id);
            let cands = candidates(project, id);
            self.cabinet_ask(ask, Some(id), layout, &cands);
        }

        if let Some(ask) = gland_ask {
            self.cabinet_ask(ask, Some(id), None, &[]);
        }
        if let Some(rail_ask) = rail_ask {
            self.cabinet_rail_ask(Some(id), rail_ask);
            // The scene is rebuilt on the next frame; nothing else asks for it.
            ui.ctx().request_repaint();
        }
        if let Some(message) = model_message {
            self.message(super::Level::Warning, message);
        }
        if pins_note {
            self.message(
                super::Level::Info,
                "No connection points yet: the parts here have none (Parts window > Connection points)",
            );
        }
        for edit in edits {
            if let moves::Edit::Group { devices, rails } = edit {
                self.view3d_move_group(id, devices, rails);
                continue;
            }
            let (device, rail) = edit.ask();
            if let Some(device) = device {
                let doc = self.backend.document().map(|d| d.project());
                let layout = doc.and_then(|p| load(p, id));
                let cands = doc.map_or_else(Vec::new, |p| candidates(p, id));
                self.cabinet_ask(device, Some(id), layout, &cands);
            }
            if let Some(rail) = rail {
                self.cabinet_rail_ask(Some(id), rail);
            }
        }
    }
}

/// The devices on the plate with the power loss the Heat view uses, for the
/// heat-neighbour check on the Run card.
#[cfg(test)]
pub(in crate::app) fn hot_devices_for_tests(
    project: &Project,
    id: StructureId,
) -> Vec<run_checks::HotDevice> {
    hot_devices(project, id)
}

fn hot_devices(project: &Project, id: StructureId) -> Vec<run_checks::HotDevice> {
    let Some(layout) = load(project, id) else {
        return Vec::new();
    };
    let tag_of = |id: u64| {
        project
            .get::<Device>(DeviceId::from(id))
            .and_then(|d| d.tag.device_code().map(str::to_owned))
            .unwrap_or_default()
    };
    heat::items_of(project, &layout, &tag_of)
        .into_iter()
        .map(|i| run_checks::HotDevice {
            hot: novo_routing::checks::Hot {
                id: i.id,
                x: i.x,
                y: i.y,
                w: i.w,
                h: i.h,
                loss_w: i.loss_w,
            },
            tag: i.tag,
            known: i.loss_known,
            estimated: i.loss_estimated,
        })
        .collect()
}

/// Starts the run Simulate asked for (here or by command) and says whether
/// the shown result belongs to another layout than the plate now has.
fn run_heat(
    heat: &mut HeatState,
    project: &Project,
    id: StructureId,
    layout: Option<&novo_layout::state::CabinetLayout>,
    ambient: f64,
) -> bool {
    let wants_run = heat.take_request();
    if !wants_run && heat.solution().is_none() {
        return false;
    }
    let Some(layout) = layout else {
        if wants_run {
            heat.fail("Open an enclosure with a mounting plate to simulate".into());
        }
        return false;
    };
    let tag_of = |id: u64| {
        project
            .get::<Device>(DeviceId::from(id))
            .and_then(|d| d.tag.device_code().map(str::to_owned))
            .unwrap_or_default()
    };
    let input = heat::Input {
        plate: (layout.plate.width, layout.plate.height),
        ambient,
        items: heat::items_of(project, layout, &tag_of),
        solution: None,
        kept: None,
        air_rise_k: None,
    };
    if wants_run {
        heat::start_run(heat, project, id, &input);
    }
    // The scenario decides, so a vent added in the settings counts too.
    heat.live.is_stale()
}

/// Height the Heat strip keeps from the moment the Heat panel opens, points:
/// the controls, the colour bars and a row for the notes of the layers that
/// are on. The strip first appears with the first result, and turning on
/// Airflow, Shell, Heat flow and Devices adds the notes row (and wraps the
/// controls once at 1280 px); without the room kept, the panels and the
/// cabinet jumped down by this much under the person's pointer. Assumes the
/// two colour bars fit one row; a window too narrow for that wraps them back
/// to two rows and the strip grows past this room.
const STRIP_HEIGHT: f32 = 110.0;
/// Opens and closes the rest of the Heat strip in a small split pane.
fn more_toggle(ui: &mut egui::Ui, more: &mut bool) {
    let label = if *more { "Less" } else { "More" };
    if ui
        .selectable_label(*more, label)
        .on_hover_text("All heat layers and tools")
        .clicked()
    {
        *more = !*more;
    }
}

/// Whether the room left for a 3D view is that of a small split pane, where the
/// Heat strip folds to one row.
fn small_pane(ui: &egui::Ui) -> bool {
    ui.available_width() < 900.0 || ui.available_height() < 450.0
}

/// The shortest window that keeps the strip's room before the first result:
/// below it the panels beside the view would not all fit.
const MIN_STRIP_ROOM_WINDOW: f32 = 660.0;

/// The strip's place before there is a result: the same rows, empty, so the
/// room kept reads as the strip waiting for its first run and not as a gap.
fn heat_strip_placeholder(ui: &mut egui::Ui) {
    let pal = crate::theme::ui_palette();
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), STRIP_HEIGHT));
            ui.horizontal(|ui| {
                ui.label("Heat");
                super::window_help::mark(
                    ui,
                    "Simulate (Heat panel, right) fills this strip: the temperature and air speed scales and the layers you switch on.",
                );
            });
            ui.horizontal(|ui| {
                for (unit, name) in [("°C", "Temperature"), ("m/s", "Air speed")] {
                    let (bar, _) =
                        ui.allocate_exact_size(egui::vec2(160.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_stroke(
                        bar,
                        2.0,
                        egui::Stroke::new(1.0, pal.text_secondary.gamma_multiply(0.5)),
                        egui::StrokeKind::Inside,
                    );
                    ui.label(
                        egui::RichText::new(format!("{unit}  {name}"))
                            .small()
                            .color(pal.text_secondary),
                    );
                    ui.add_space(14.0);
                }
                // Empty bars alone read as a broken legend (PW-C-085).
                ui.label(
                    egui::RichText::new("The scales fill when a run finishes")
                        .small()
                        .color(pal.text_secondary),
                );
            });
        });
}

/// The Heat strip above the 3D view: slice, shell and airflow of the last
/// simulation result (Cabinet > Heat > Simulate makes one).
#[allow(clippy::too_many_arguments)]
fn heat_controls(
    ui: &mut egui::Ui,
    h: &mut Heat3d,
    probe: &mut ProbeState,
    sol: &crate::app::heat::run::Solution,
    (top_speed, top_flux): (f32, f32),
    through: Option<&crate::app::heat::flow::Through>,
    moving: &mut heat_modes::MoveControls,
    tag_of: &dyn Fn(u64) -> String,
    // A narrow pane of a split view: one row, and whether "More" has opened the rest.
    (compact, more): (bool, &mut bool),
) -> Option<u64> {
    use novo_heatview::cfd::Axis;
    let full = !compact || *more;
    let range = crate::app::heat::three_d::range_for(&sol.snapshot, sol.ambient, h.scale);
    let mut jump = None;
    // Its own fill: the 3D canvas behind it is cleared black, which hid the
    // strip's text and the keys in the light look.
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            let height = if full { STRIP_HEIGHT } else { 0.0 };
            ui.set_min_size(egui::vec2(ui.available_width(), height));
            ui.vertical(|ui| {
        let estimate = sol
            .messages
            .iter()
            .any(|m| m == novo_layout::spec::ESTIMATE_NOTICE);
        let mut extra = vec![crate::app::heat::numbers::NUMBERS_HELP];
        if probe.line_on {
            extra.push(crate::app::heat::numbers::LINE_HELP);
        }
        if estimate {
            extra.push(novo_layout::spec::ESTIMATE_NOTICE);
        }
        // The key text of the layers that are on, behind the "?" beside the Heat title.
        let mut key = crate::app::heat::legend::notes(h, range, top_speed, top_flux);
        key.extend(extra.iter().map(|e| (*e).to_owned()));
        if full {
        heat_group(ui, "Heat", &key.join("\n\n"), |ui| {
        if estimate {
            ui.label(
                egui::RichText::new(super::heat::ESTIMATE_TAG)
                    .small()
                    .color(crate::theme::ui_palette().info),
            );
        }
        if compact {
            more_toggle(ui, more);
        }
        ui.checkbox(&mut h.plate, "Plate").on_hover_text(
            "Mounting plate sheet temperature from the solver, shown on both faces of the plate (estimate)",
        );
        ui.checkbox(&mut h.walls, "Walls").on_hover_text(
            "Inner surface of the side, top, bottom and rear walls: the solver's air next to each wall through the wall's shell stack (estimate, the walls are not solved as solids)",
        );
        ui.checkbox(&mut h.door, "Door").on_hover_text(
            "Inner surface of the door, same method as the walls (estimate). It covers the view into the cabinet from the front, so lower its opacity or turn it off to look inside",
        );
        crate::app::heat::surfaces::menu(ui, h);
        if !probe.surface_text.is_empty() {
            ui.label(egui::RichText::new(probe.surface_text.as_str()).small());
        }
        if h.plate || h.walls || h.door {
            keep_together(ui, 180.0);
            ui.label("Opacity");
            ui.add(
                // ui-lint: allow raw-slider (display level)
                egui::Slider::new(&mut h.surface_opacity, crate::app::heat::three_d::SURFACE_OPACITY_RANGE)
                    .show_value(false)
                    ,
            )
            .on_hover_text("Opacity of the plate, wall and door maps; the cloud is drawn over them");
        }
        ui.checkbox(&mut h.devices, "Devices").on_hover_text(
            "Colour each device by the air temperature in front of it, on the same scale as the slice",
        );
        ui.checkbox(&mut h.labels, "Labels").on_hover_text(
            "Pin the tag, surface temperature and margin to the limit on the six devices closest to theirs (model values from the solver, not measurements)",
        );
        ui.checkbox(&mut h.paths, "Paths").on_hover_text(
            "Pin each hot device's split of its heat into air, mounting plate and radiation (the whole list is in the Heat panel). The solver's own split; a model, not a measurement",
        );
        });
        heat_group(ui, "Section", "", |ui| {
        ui.checkbox(&mut h.slice, "Slice").on_hover_text(
            "A plane through the cabinet coloured by temperature (X across, Y up, Z out of the plate)",
        );
        if h.slice {
            for (axis, name) in [(Axis::X, "X"), (Axis::Y, "Y"), (Axis::Z, "Z")] {
                ui.selectable_value(&mut h.axis, axis, name);
            }
            ui.label("Position");
            // ui-lint: allow raw-slider (display level)
            ui.add(egui::Slider::new(&mut h.slice_at, 0.0..=1.0).show_value(false));
            keep_together(ui, 150.0);
            slice_position(ui, h, &sol.snapshot);
        }
        ui.checkbox(&mut h.iso, "Shell")
            .on_hover_text("The surface where the air reaches one temperature");
        if h.iso {
            ui.label("Level");
            // ui-lint: allow raw-slider (display level)
            ui.add(egui::Slider::new(&mut h.iso_at, 0.05..=0.95).show_value(false));
            let level = range.lo + f64::from(h.iso_at) * (range.hi - range.lo);
            ui.label(egui::RichText::new(format!("{level:.0} °C")).small());
        }
        });
        heat_group(ui, "Overlays", "", |ui| {
        let mut flow_mode = h.flow;
        // The menu is one compound widget a wrapping row does not break
        // inside: without room it starts a new row (else it hung under the
        // docked pane, out of reach of a click).
        keep_together(ui, 170.0);
        if crate::app::heat::flow::control(ui, "Air flow", &mut flow_mode, true) {
            h.flow.strength = flow_mode.strength;
            h.set_flow(flow_mode.mode);
        }
        ui.checkbox(&mut h.cloud, "Cloud").on_hover_text(
            "The whole cabinet volume as see-through layers coloured by air temperature; air at ambient is invisible, and opacity rises from ambient to the hot end of the air (not the devices), so a few kelvin of difference show. Strength and Contrast are the two sliders. Layers are cut across the direction you look along, so turning the view across the cabinet re-cuts them",
        );
        if h.cloud {
            ui.label("Strength");
            // ui-lint: allow raw-slider (display level)
            ui.add(egui::Slider::new(&mut h.cloud_opacity, 0.1..=1.0).show_value(false))
                .on_hover_text("Strength: how solid the cloud looks. The right end is the strongest it gets");
            ui.label("Contrast");
            // ui-lint: allow raw-slider (display level)
            ui.add(egui::Slider::new(&mut h.cloud_contrast, 0.0..=1.0).show_value(false))
                .on_hover_text(
                    "Contrast: higher lifts slightly warm air so small differences show; lower keeps only the hottest air visible. Colours still follow the scale",
                );
            let mut layers = f64::from(h.cloud_layers);
            let layers_field = ui.add(
                novo_theme::kit::NumberField::new(&mut layers)
                    .range(f64::from(*heat_cloud::LAYERS_RANGE.start())..=f64::from(*heat_cloud::LAYERS_RANGE.end()))
                    .step(1.0)
                    .decimals(0)
                    .width(64.0)
                    .unit("layers"),
            );
            if layers_field.changed() {
                h.cloud_layers = layers.round() as u8;
            }
            layers_field.on_hover_text(
                "Slices through the cabinet: fewer is lighter on a slow graphics card, more is smoother",
            );
            ui.checkbox(&mut h.cloud_moves, "Moves").on_hover_text(
                "Play the cloud with the solved air flow: from cold air the heat is carried off the hot parts and drifts with the air. A transport model on the solved flow, not a second solve and not a measurement; the flow does not react to the warming",
            );
            if h.cloud_moves {
                let label = if moving.playing { "Pause" } else { "Play" };
                if ui.small_button(label).clicked() {
                    moving.playing = !moving.playing;
                }
                if ui
                    .small_button("Restart")
                    .on_hover_text("Back to cold air")
                    .clicked()
                {
                    moving.restart = true;
                    moving.playing = true;
                }
                let mut speed = f64::from(moving.speed);
                let speed_field = ui.add(
                    novo_theme::kit::NumberField::new(&mut speed)
                        .range(f64::from(*heat_modes::SPEED_RANGE.start())..=f64::from(*heat_modes::SPEED_RANGE.end()))
                        .step(1.0)
                        .decimals(0)
                        .width(64.0)
                        .unit("× speed"),
                );
                if speed_field.changed() {
                    moving.speed = speed as f32;
                }
                speed_field.on_hover_text("Model seconds per second you watch");
            }
        }
        ui.separator();
        keep_together(ui, 190.0);
        ui.label("Heat flow");
        let mut hf = h.heat_flow;
        let flow_labels: Vec<&str> = heat_modes::HeatFlowMode::ALL.iter().map(|m| m.label()).collect();
        let mut flow_index = heat_modes::HeatFlowMode::ALL.iter().position(|m| *m == hf).unwrap_or(0);
        let (flow_response, flow_changed) = novo_theme::kit::dropdown_sized(ui, "heat_flow_modes", &mut flow_index, &flow_labels, 110.0);
        let mut flow_tip = String::from(
                "Where the heat goes. Carried by air: lines and dashes follow the heat the air takes away. Through solids: arrows inside plate, rails and devices. Flux map: the slice coloured by heat carried. Derived from the solved temperature and air speed; surface radiation is not included. A model, not a measurement. Air colder than ambient takes heat in, so its lines point against the air",
            );
        for m in heat_modes::HeatFlowMode::ALL {
            flow_tip.push_str(&format!("\n{}: {}", m.label(), m.hint()));
        }
        flow_response.on_hover_text(flow_tip);
        if flow_changed {
            hf = heat_modes::HeatFlowMode::ALL[flow_index];
        }
        if hf != h.heat_flow {
            h.set_heat_flow(hf);
        }
        if h.heat_flow.draws_air() {
            ui.label("Lines");
            ui.add(
                // ui-lint: allow raw-slider (display level)
                egui::Slider::new(&mut h.carry_lines.number, 0.0..=1.0)
                    .show_value(false)
                    ,
            )
            .on_hover_text("How many heat flow lines: low keeps only the main streams of heat, high shows every one found");
            ui.label("Intensity");
            ui.add(
                // ui-lint: allow raw-slider (display level)
                egui::Slider::new(&mut h.carry_lines.intensity, 0.0..=1.0)
                    .show_value(false)
                    ,
            )
            .on_hover_text("How bold the heat flow lines and dashes are: thickness and brightness. Brighter along a line still means more heat per area");
        }
        ui.separator();
        ui.checkbox(&mut probe.on, "Probe").on_hover_text(
            "Click the air to read its temperature and speed there (Esc clears the point)",
        );
        jump = crate::app::heat::spots::menu(ui, &sol.snapshot, tag_of);
        crate::app::heat::numbers::menu(ui, probe, &sol.snapshot, sol.ambient);
        scale_menu(ui, h, crate::app::heat::three_d::range(&sol.snapshot, sol.ambient));
        });
        if probe.on {
          // Its own row, always there while the probe is on, so the strip
          // does not change height when a point is picked.
          heat_group(ui, "", "", |ui| {
            let text = if probe.text.is_empty() {
                "Probe"
            } else {
                probe.text.as_str()
            };
            ui.label(egui::RichText::new(text).small());
            if ui
                .add_enabled(probe.at.is_some(), egui::Button::new("Pin").small())
                .on_hover_text("Keep this point; the Numbers menu lists the pinned points")
                .clicked()
            {
                probe.pin();
            }
            if ui
                .selectable_label(probe.line_on, "Line")
                .on_hover_text("Click two points in the air to plot temperature and speed along the line")
                .clicked()
            {
                probe.line_on = !probe.line_on;
                if !probe.line_on {
                    probe.clear_line();
                }
            }
          });
        }
        if probe.line_on {
            let profile = crate::app::heat::numbers::profile(probe, &sol.snapshot);
            if !crate::app::heat::numbers::plot_window(ui.ctx(), profile.as_ref(), sol.ambient, estimate) {
                probe.line_on = false;
                probe.clear_line();
            }
        }
        if let Some(t) = through {
            heat_group(ui, "", "", |ui| crate::app::heat::flow::through_row(ui, t));
        }
        if h.cloud && h.cloud_moves && !moving.status.is_empty() {
            heat_group(ui, "", "", |ui| {
                ui.label(egui::RichText::new(moving.status.as_str()).small())
                    .on_hover_text(heat_modes::MOVING_NOTE);
            });
        }
        } else {
            // What is shown, at a glance; everything else is behind More.
            heat_group(ui, "Heat", &key.join("\n\n"), |ui| {
                let mut flow_mode = h.flow;
                if crate::app::heat::flow::control(ui, "Air flow", &mut flow_mode, false) {
                    h.set_flow(flow_mode.mode);
                }
                ui.checkbox(&mut h.slice, "Slice")
                    .on_hover_text("A plane through the cabinet coloured by temperature");
                ui.checkbox(&mut h.cloud, "Cloud")
                    .on_hover_text("The cabinet volume coloured by air temperature");
                more_toggle(ui, more);
            });
        }
        let cloud_range = novo_heatview::range::Range {
            lo: range.lo,
            hi: heat_cloud::air_hot_end(&sol.snapshot, range.lo),
        };
        let wall_range = crate::app::heat::surfaces::wall_range(&sol.snapshot, h);
        ui.horizontal_wrapped(|ui| {
            // The colour bars start where the controls above them start; a bar has its own
            // margin for the end figures.
            ui.add_space(HEAT_COLUMN - 4.0);
            crate::app::heat::legend::strip(ui, h, range, cloud_range, wall_range, top_speed, top_flux);
        });
            });
        });
    jump
}

/// Starts a new row unless `width` points are left: a slider, a number field
/// or a menu is not broken by a wrapping row, so it would be cut off.
fn keep_together(ui: &mut egui::Ui, width: f32) {
    if ui.max_rect().right() - ui.cursor().left() < width {
        ui.end_row();
    }
}

/// Width of the name column of the Heat strip rows.
const HEAT_COLUMN: f32 = 70.0;

/// One row of the Heat strip: a name in a fixed column, then the controls of that purpose, which
/// wrap inside the row. An empty name keeps the column for the rows that belong to the one above.
fn heat_group(ui: &mut egui::Ui, name: &str, help: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(HEAT_COLUMN, ui.spacing().interact_size.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                // Claim the column, so every row's first control starts at the same x.
                ui.set_min_width(HEAT_COLUMN);
                ui.label(
                    egui::RichText::new(name).color(crate::theme::ui_palette().text_secondary),
                );
                if !help.is_empty() {
                    super::window_help::mark(ui, help);
                }
            },
        );
        add(ui);
    });
}

/// The Scale menu: the temperature range the colours, the cloud and the
/// shell use. Raising the lower end makes air below it clear in the cloud and
/// spreads the colours over the hot part, which finds a hot spot in a mostly
/// warm cabinet; Auto goes back to ambient to the hottest cell.
const SCALE_MIN_C: f64 = -50.0;
const SCALE_MAX_C: f64 = 300.0;
/// A held range is never narrower than this, so the legend and shell level
/// always have a width.
const SCALE_MIN_WIDTH_K: f64 = 1.0;

/// The held range for typed ends: inside the allowed span, at least
/// [`SCALE_MIN_WIDTH_K`] wide.
pub(in crate::app) fn held_range(lo: f64, hi: f64) -> (f64, f64) {
    let lo = lo.clamp(SCALE_MIN_C, SCALE_MAX_C - SCALE_MIN_WIDTH_K);
    let hi = hi.clamp(lo + SCALE_MIN_WIDTH_K, SCALE_MAX_C);
    (lo, hi)
}

#[cfg(test)]
mod held_range_tests {
    use super::held_range;

    #[test]
    fn typed_top_end_keeps_a_width() {
        assert_eq!(held_range(9999.0, 300.0), (299.0, 300.0));
        assert_eq!(held_range(300.0, 5.0), (299.0, 300.0));
        assert_eq!(held_range(20.0, 20.0), (20.0, 21.0));
        assert_eq!(held_range(-500.0, 40.0), (-50.0, 40.0));
        assert_eq!(held_range(20.0, 80.0), (20.0, 80.0));
    }
}

fn scale_menu(ui: &mut egui::Ui, h: &mut Heat3d, auto: novo_heatview::range::Range) {
    let label = if h.scale.is_some() {
        "Scale: held"
    } else {
        "Scale"
    };
    let config = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(label).config(config).ui(ui, |ui| {
        let (mut lo, mut hi) = h.scale.unwrap_or((auto.lo, auto.hi));
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("From");
            changed |= ui
                .add(
                    novo_theme::kit::NumberField::new(&mut lo)
                        .range(SCALE_MIN_C..=SCALE_MAX_C - SCALE_MIN_WIDTH_K)
                        .step(0.5)
                        .decimals(1)
                        .width(72.0)
                        .unit("°C"),
                )
                .changed();
            ui.label("to");
            changed |= ui
                .add(
                    novo_theme::kit::NumberField::new(&mut hi)
                        .range(lo + SCALE_MIN_WIDTH_K..=SCALE_MAX_C)
                        .step(0.5)
                        .decimals(1)
                        .width(72.0)
                        .unit("°C"),
                )
                .changed();
        });
        if changed {
            h.scale = Some(held_range(lo, hi));
        }
        ui.label(
            egui::RichText::new(
                "Colours, cloud and shell use this range. Air below the lower end is clear in the cloud.",
            )
            .small(),
        );
        ui.horizontal(|ui| {
            crate::app::heat::colours_control(ui);
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(h.scale.is_none(), egui::Button::new("Hold this range"))
                .on_hover_text(
                    "Keep the range now shown, so the colours do not shift while the run goes on or between runs",
                )
                .clicked()
            {
                h.scale = Some(held_range(auto.lo, auto.hi));
            }
            if ui
                .add_enabled(h.scale.is_some(), egui::Button::new("Auto"))
                .on_hover_text("Ambient to the hottest cell")
                .clicked()
            {
                h.scale = None;
            }
        });
    });
}

/// The slice plane's position in millimetres along its axis, with a step to
/// each side (one cell of the result grid).
fn slice_position(ui: &mut egui::Ui, h: &mut Heat3d, snap: &novo_cfd::CfdSnapshot) {
    let edges = crate::app::heat::three_d::slice_edges(snap, h.axis);
    let (lo, hi) = (edges[0], edges[edges.len() - 1]);
    let mut mm = lo + f64::from(h.slice_at) * (hi - lo);
    let back = ui
        .small_button("-")
        .on_hover_text("To the centre of the previous cell")
        .clicked();
    if back {
        mm = crate::app::heat::three_d::step_cell(edges, mm, -1);
    }
    let drag = ui
        .add(
            novo_theme::kit::NumberField::new(&mut mm)
                .range(lo..=hi)
                .step(1.0)
                .decimals(0)
                .width(72.0)
                .unit("mm"),
        )
        .on_hover_text("Where the plane cuts the enclosure; type it");
    let forward = ui
        .small_button("+")
        .on_hover_text("To the centre of the next cell")
        .clicked();
    if forward {
        mm = crate::app::heat::three_d::step_cell(edges, mm, 1);
    }
    if back || forward || drag.changed() {
        h.slice_at = (((mm - lo) / (hi - lo).max(1e-9)) as f32).clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod empty_tests {
    use super::super::gate1_tests::Drive;
    use super::super::workspace::Workspace;
    use crate::actions::Action;
    use eframe::egui;

    #[test]
    fn the_3d_view_of_a_new_project_offers_a_way_to_the_cabinet() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        // How a project reopens when it was last left in 3D.
        d.app.workspace = Workspace::View3d;
        d.frame();
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::View3d);
        // The button sits in the middle column, a little above halfway.
        for y in (200..800).step_by(6) {
            let at = egui::pos2(800.0, y as f32);
            let button = |down| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: down,
                modifiers: Default::default(),
            };
            d.frame_with(vec![egui::Event::PointerMoved(at), button(true)]);
            d.frame_with(vec![button(false)]);
            d.frame();
            if d.app.workspace() == Workspace::Cabinet {
                return;
            }
        }
        panic!("no button on the empty 3D view reached the Cabinet");
    }
}
#[cfg(test)]
mod flags_tests;
#[cfg(test)]
mod move_tests;
#[cfg(test)]
mod pins_tests;
#[cfg(test)]
mod rail_tests;
#[cfg(test)]
mod runs_tests;
#[cfg(test)]
mod scene_job_tests;
#[cfg(test)]
mod surface_devices_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vents_tests;
#[cfg(test)]
mod wire_it_tests;
