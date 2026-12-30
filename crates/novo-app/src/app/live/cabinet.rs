//! Live in the cabinet: the state of the live view (the same solution the
//! schematic lights its wires from) on the wires and devices of the 2D
//! Cabinet view and the 3D view, with a card to work the push buttons and
//! switches from there.
//!
//! [`NovoApp::live_tick`] advances the simulation in the workspaces where the
//! schematic's live view does not run and reads the [`LiveParts`] off it; the
//! two views only paint them. Time passes at most once per frame, so a view
//! that shows the schematic and the cabinet at once steps the plant once.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use eframe::egui;
use novo_core::{DeviceId, Endpoint, PotentialId, PotentialKind, Project, SymbolId};
use novo_sim::{Live, MotorRun, PoleState, loads_on};
use novo_view3d::{ItemKind, Scene};

use super::{Operator, operate_rows, potential_color, symbol_name};
use crate::app::NovoApp;

/// The wires of a line-up that pass between sections have this added to their
/// id in the 3D scene (`novo-scene3d`, `build/model.rs`).
const TRANSIT_ID_BASE: u64 = 1 << 50;

/// What a wire carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::app) enum WireState {
    Dead,
    Carries(PotentialId),
    Shorted,
}

/// What a device is doing, worst news last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(in crate::app) enum PartState {
    /// No terminal carries a potential.
    Off,
    /// A terminal carries a potential; nothing is running or pulled in.
    Powered,
    /// A coil is pulled in, a lamp is lit, a motor turns or a load draws current.
    On,
    /// Tripped, or a motor with a winding fault.
    Fault,
}

impl PartState {
    /// The word on the device, so colour is never the only cue.
    pub(in crate::app) fn word(self) -> &'static str {
        match self {
            PartState::Off => "off",
            PartState::Powered => "live",
            PartState::On => "on",
            PartState::Fault => "fault",
        }
    }
}

/// The live state of every wire and device of the project.
#[derive(Default)]
pub(in crate::app) struct LiveParts {
    /// By wire id.
    pub(in crate::app) wires: BTreeMap<u64, WireState>,
    /// By device id.
    pub(in crate::app) devices: BTreeMap<u64, PartState>,
    /// The pilot lamps by device id: lens colour name and whether it is lit.
    pub(super) lamps: BTreeMap<u64, (String, bool)>,
    /// Name and colour of each potential, and whether it is protective earth.
    potentials: BTreeMap<PotentialId, (String, egui::Color32, bool)>,
    /// Changes when anything above does.
    stamp: u64,
    story: Option<String>,
    supply: bool,
    /// A metering lesson with a hidden fault: no wire carries a colour, and only devices that
    /// run or have tripped are marked.
    pub(in crate::app) colours_off: bool,
}

impl LiveParts {
    pub(in crate::app) fn wire(&self, id: u64) -> WireState {
        let id = if id >= TRANSIT_ID_BASE {
            id - TRANSIT_ID_BASE
        } else {
            id
        };
        self.wires.get(&id).copied().unwrap_or(WireState::Dead)
    }

    /// The colour of a wire: its potential's, the dead grey or the short red.
    pub(in crate::app) fn wire_colour(&self, id: u64) -> egui::Color32 {
        match self.wire(id) {
            WireState::Dead => novo_theme::canvas::to_color32(crate::theme::potentials().dead),
            WireState::Carries(p) => self
                .potentials
                .get(&p)
                .map_or(crate::theme::ui_palette().accent, |p| p.1),
            WireState::Shorted => crate::theme::ui_palette().error,
        }
    }

    /// The wire's state in words, for hover texts.
    pub(in crate::app) fn wire_words(&self, id: u64) -> String {
        if self.colours_off {
            return super::COLOURS_OFF.to_owned();
        }
        match self.wire(id) {
            WireState::Dead => "carries nothing".to_owned(),
            WireState::Carries(p) => format!(
                "carries {}",
                self.potentials.get(&p).map_or("?", |p| p.0.as_str())
            ),
            WireState::Shorted => "short circuit".to_owned(),
        }
    }

    fn is_earth(&self, state: WireState) -> bool {
        matches!(state, WireState::Carries(p) if self.potentials.get(&p).is_some_and(|p| p.2))
    }

    /// Takes off the plate and the 3D view what would answer a hidden fault: wire states,
    /// potentials, and the "live" and "off" marks on devices.
    fn hide_colours(&mut self) {
        self.colours_off = true;
        self.wires.clear();
        self.potentials.clear();
        self.devices
            .retain(|_, s| matches!(s, PartState::On | PartState::Fault));
        self.seal();
    }

    fn seal(&mut self) {
        let mut h = DefaultHasher::new();
        self.colours_off.hash(&mut h);
        self.wires.hash(&mut h);
        self.devices.hash(&mut h);
        self.lamps.hash(&mut h);
        for (id, (name, colour, _)) in &self.potentials {
            (id, name, colour.to_array()).hash(&mut h);
        }
        self.stamp = h.finish();
    }
}

/// What the live view in the cabinet keeps between frames.
#[derive(Default)]
pub(crate) struct CabinetLive {
    pub(in crate::app) parts: LiveParts,
    /// The frame the simulation was last advanced in.
    ticked: Option<u64>,
    /// The 3D scene with the live colours, for `(scene revision, stamp, devices)`.
    tinted: Option<((u64, u64, bool), Arc<Scene>)>,
    operators: Option<(u64, PoleState, std::rc::Rc<Vec<Operator>>)>,
    /// What the pointer did on the plate's controls in this view.
    pub(super) input: super::plate::PlateInput,
}

impl CabinetLive {
    /// The seconds to advance the plant by in frame `frame`: `dt` for the
    /// first that asks, zero for the rest of the frame.
    pub(super) fn claim(&mut self, frame: u64, dt: f64) -> f64 {
        if self.ticked == Some(frame) {
            return 0.0;
        }
        self.ticked = Some(frame);
        dt
    }

    /// `scene` with its wires, and with `devices` its devices, in their live colours.
    pub(in crate::app) fn tinted(&mut self, scene: &Scene, devices: bool) -> Arc<Scene> {
        let key = (scene.revision, self.parts.stamp, devices);
        match &self.tinted {
            Some((k, s)) if *k == key => s.clone(),
            _ => {
                let s = Arc::new(tint(scene, &self.parts, devices));
                self.tinted = Some((key, s.clone()));
                s
            }
        }
    }

    /// Every push button, switch and breaker of the project, one per device.
    pub(super) fn operators(
        &mut self,
        project: &Project,
        poles: &PoleState,
    ) -> std::rc::Rc<Vec<Operator>> {
        if let Some((rev, p, list)) = &self.operators
            && *rev == project.revision()
            && p == poles
        {
            return list.clone();
        }
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for page in project.pages_in_order() {
            for op in super::operators(project, page.id, poles) {
                let device = project.symbol(op.symbol).and_then(|s| s.device());
                if seen.insert(device) {
                    out.push(op);
                }
            }
        }
        out.sort_by(|a, b| a.label.cmp(&b.label));
        let out = std::rc::Rc::new(out);
        self.operators = Some((project.revision(), poles.clone(), out.clone()));
        out
    }
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8)
}

fn rgb(c: egui::Color32) -> [u8; 3] {
    [c.r(), c.g(), c.b()]
}

/// The colour of a device with no colour of its own.
const PLAIN_DEVICE: [u8; 3] = [0x9a, 0x9f, 0xa6];
/// What a dead device is dimmed towards.
const DIMMED: [u8; 3] = [0x1c, 0x1e, 0x22];

/// The 3D scene with the live colours on it. The renderer draws a scene again
/// when its revision changes, so the revision carries the live stamp.
fn tint(scene: &Scene, parts: &LiveParts, devices: bool) -> Scene {
    let palette = crate::theme::ui_palette();
    let mut out = scene.clone();
    out.revision = scene
        .revision
        .wrapping_add(parts.stamp.wrapping_mul(0x9E37_79B9) | 1);
    for w in out.wires.iter_mut().filter(|_| !parts.colours_off) {
        let state = parts.wire(w.id.raw);
        w.tint = Some(rgb(parts.wire_colour(w.id.raw)));
        // Protective earth keeps its green and yellow bands.
        if !parts.is_earth(state) {
            w.stripe = None;
        }
        match state {
            WireState::Dead => {}
            WireState::Carries(_) => w.radius = (w.radius * 1.4).max(1.4),
            WireState::Shorted => w.radius = (w.radius * 1.8).max(2.0),
        }
    }
    if !devices {
        return out;
    }
    for item in &mut out.items {
        if item.id.kind != ItemKind::Device {
            continue;
        }
        let Some(state) = parts.devices.get(&item.id.raw) else {
            continue;
        };
        let own = item.tint.or(item.class_tint).unwrap_or(PLAIN_DEVICE);
        item.tint = Some(match state {
            PartState::Off => mix(own, DIMMED, 0.6),
            PartState::Powered => mix(own, rgb(palette.warning), 0.45),
            PartState::On => rgb(palette.success),
            PartState::Fault => rgb(palette.error),
        });
    }
    out
}

/// Draws a device tag again on a dark backing, above the live wires.
/// `anchor` is the fraction of the text box that sits on `at`.
pub(in crate::app) fn paint_tag(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Vec2,
    text: &str,
    size: f32,
) -> egui::Rect {
    let p = crate::theme::ui_palette();
    let font = egui::FontId::proportional(size);
    let galley = painter.layout_no_wrap(text.to_owned(), font, p.text_strong);
    let chip = galley.size() + egui::vec2(6.0, 1.0);
    let chip = egui::Rect::from_min_size(at - chip * anchor, chip);
    painter.rect_filled(chip, 3.0, p.sunken.gamma_multiply(0.9));
    painter.galley(chip.min + egui::vec2(3.0, 0.5), galley, p.text_strong);
    chip
}

/// Marks a device's footprint on the 2D plate with its live state.
pub(in crate::app) fn paint_device(painter: &egui::Painter, at: egui::Rect, state: PartState) {
    let p = crate::theme::ui_palette();
    let (fill, edge) = match state {
        PartState::Off => (p.sunken.gamma_multiply(0.45), None),
        PartState::Powered => (p.warning.gamma_multiply(0.10), Some(p.warning)),
        PartState::On => (p.success.gamma_multiply(0.30), Some(p.success)),
        PartState::Fault => (p.error.gamma_multiply(0.35), Some(p.error)),
    };
    painter.rect_filled(at, 2.0, fill);
    if let Some(edge) = edge {
        let width = if state == PartState::Powered {
            1.5
        } else {
            2.5
        };
        painter.rect_stroke(
            at,
            2.0,
            egui::Stroke::new(width, edge),
            egui::StrokeKind::Inside,
        );
    }
    // The word, where the device is big enough to hold it.
    let font = egui::FontId::proportional(novo_theme::tokens::FONT_SMALL);
    let ink = edge.map_or(p.text_secondary, |_| p.sunken);
    let galley = painter.layout_no_wrap(state.word().to_owned(), font, ink);
    let chip = galley.size() + egui::vec2(6.0, 1.0);
    if at.width() >= chip.x + 2.0 && at.height() >= chip.y * 2.0 {
        let chip = chip_rect(at, chip);
        painter.rect_filled(chip, 2.0, edge.unwrap_or(p.sunken));
        painter.galley(chip.min + egui::vec2(3.0, 0.5), galley, ink);
    }
}

/// Where the state word goes: the bottom right corner, or the top right one on
/// a device so small that its breaker lever or button would cover the word.
fn chip_rect(at: egui::Rect, chip: egui::Vec2) -> egui::Rect {
    let bottom = egui::Rect::from_min_size(at.right_bottom() - chip - egui::vec2(1.0, 1.0), chip);
    if super::plate::control_rect(at).is_some_and(|c| c.shrink(1.0).intersects(bottom)) {
        let corner = egui::pos2(at.right() - chip.x - 1.0, at.top() + 1.0);
        egui::Rect::from_min_size(corner, chip)
    } else {
        bottom
    }
}

impl NovoApp {
    /// Advances the live view while the schematic is not the workspace and reads
    /// the state the Cabinet and 3D views paint. Does nothing while Live is off.
    pub(in crate::app) fn live_tick(&mut self, ctx: &egui::Context) {
        if !self.wb.live.on {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let live = &mut self.wb.live;
        if let Some(view) = self.canvas.schematic_ref() {
            live.plc.sync(project, view.editor.catalog.library());
        }
        let dt = live.cabinet.claim(
            ctx.cumulative_frame_nr(),
            f64::from(ctx.input(|i| i.stable_dt)),
        );
        live.pace.tick(ctx.input(|i| i.time));
        let dt = live.pace.apply(dt);
        let running = crate::app::hoist_run::advance(
            &mut self.wb.sim_windows.hoist,
            &mut self.wb.live,
            project,
            dt,
        ) | crate::app::drive_run::advance(
            &mut self.wb.sim_windows.drive_run,
            &mut self.wb.live,
            project,
            dt,
        );
        let solve_dt = crate::app::process_sim::advance(
            &mut self.wb.sim_windows,
            &mut self.wb.live,
            project,
            dt,
            running,
        );
        let colours_off = self
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.lesson().hide_live_colours);
        let live = &mut self.wb.live;
        let masked = live.defects.any_masked();
        live.solved(project, solve_dt);
        let solved = live.solved.as_ref().expect("solved above");
        let states = novo_sim::device_states(project, &solved.netlist, &solved.settled);
        let analysis = self
            .wb
            .sim
            .analysis(project, &solved.netlist, &solved.settled.poles);
        let tripped: BTreeSet<DeviceId> = project
            .symbols()
            .filter_map(|s| s.device())
            .filter(|d| {
                live.protect
                    .bench
                    .guard(*d)
                    .is_some_and(|g| g.tripped.is_some())
            })
            .collect();
        let loads: BTreeSet<SymbolId> =
            loads_on(project, &solved.netlist, &solved.settled.solution)
                .into_iter()
                .filter(|s| analysis.load(*s).is_none_or(|f| f.current > 1e-6))
                .collect();
        let mut parts = read_parts(project, solved, &states, &loads, &tripped);
        parts.story = novo_sim::explain::story_hiding(
            project,
            &solved.settled,
            &states,
            &|s| symbol_name(project, s),
            masked,
        );
        parts.supply = novo_sim::explain::has_supply(&solved.netlist);
        if colours_off && masked {
            parts.hide_colours();
        }
        let timing = solved.settled.timing;
        live.cabinet.parts = parts;
        if timing
            || running
            || live.plc.is_running()
            || live.cogs.running()
            || live.defects.flickering()
        {
            ctx.request_repaint_after(crate::app::motion::frame_spacing(ctx));
        }
    }

    /// The wire colours of a split's schematic pane that does not have the
    /// focus: the pane's canvas is in the app's field while this runs.
    pub(in crate::app) fn live_pane_wires(&mut self, ctx: &egui::Context) {
        if !self.wb.live.on {
            if !self.wb.emc_sch.on {
                self.light_wires(HashMap::new());
            }
            return;
        }
        if let Some(snap) = self.live_snapshot(ctx) {
            self.live_wire_looks(&snap);
        }
    }

    /// The cards of the live view over the Cabinet and 3D views.
    pub(in crate::app) fn live_cabinet_cards(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if !self.wb.live.on {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let live = &mut self.wb.live;
        let poles = live
            .solved_parts()
            .map_or_else(|| live.poles.clone(), |(_, poles)| poles);
        let operators = live.cabinet.operators(project, &poles);
        let latched: BTreeSet<SymbolId> = operators
            .iter()
            .filter(|o| o.momentary && live.latched(project, o.symbol))
            .map(|o| o.symbol)
            .collect();
        let tripped: BTreeSet<SymbolId> = operators
            .iter()
            .filter(|o| live.tripped_guard(project, o.symbol).is_some())
            .map(|o| o.symbol)
            .collect();
        let parts = &live.cabinet.parts;
        let mut leave = false;
        let mut reset = false;
        let mut to_schematic = false;
        let mut pressed = None;
        let mut clicked = None;
        let card = crate::app::panel::Panel::new(
            "live_card",
            "Live potentials",
            canvas,
            crate::app::panel::Side::Right,
            240.0,
        )
        .top(10.0)
        .fixed_open()
        .fit()
        .dockable()
        .scrolls()
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .small_button("× Close")
                    .on_hover_text(crate::app::tips::hover(ui.ctx(), "Close", "sim.live"))
                    .clicked()
                {
                    leave = true;
                }
                if ui
                    .small_button("Reset")
                    .on_hover_text("Back to the plant at rest")
                    .clicked()
                {
                    reset = true;
                }
            });
            if !parts.supply {
                ui.add(egui::Label::new(novo_sim::explain::NO_SUPPLY_FIX).wrap());
            } else {
                let said = parts.story.as_deref().unwrap_or("Nothing running");
                ui.add(egui::Label::new(egui::RichText::new(said).strong()).wrap());
            }
            if parts.colours_off {
                ui.add(egui::Label::new(egui::RichText::new(super::COLOURS_OFF).weak()).wrap());
            }
            if !operators.is_empty() {
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .max_height((canvas.height() - 330.0).clamp(120.0, 420.0))
                    .auto_shrink([false, true])
                    .id_salt("live_operate")
                    .show(ui, |ui| {
                        operate_rows(
                            ui,
                            &operators,
                            &tripped,
                            &latched,
                            &mut pressed,
                            &mut clicked,
                        );
                    });
            }
            ui.add_space(4.0);
            let p = crate::theme::ui_palette();
            ui.horizontal_wrapped(|ui| {
                if parts.colours_off {
                    return;
                }
                for (colour, text) in [
                    (p.success, "on"),
                    (p.warning, "live"),
                    (p.text_tertiary, "off"),
                    (p.error, "fault"),
                ] {
                    let (dot, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(9.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.5, colour);
                    ui.label(text);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (name, colour, _) in parts.potentials.values() {
                    let (bar, _) =
                        ui.allocate_exact_size(egui::vec2(14.0, 4.0), egui::Sense::hover());
                    ui.painter().rect_filled(bar, 2.0, *colour);
                    ui.label(name);
                }
            });
            if ui
                .small_button("Show on schematic")
                .on_hover_text("Why? and Measure work on the drawing; Live stays on")
                .clicked()
            {
                to_schematic = true;
            }
        });
        if let Some(card) = card {
            self.anchor("live.card", card.response.rect, "Live potentials");
        }
        if to_schematic {
            self.switch_workspace(crate::app::workspace::Workspace::Schematic);
        }
        if leave {
            self.wb.live.leave();
        }
        if reset {
            self.live_reset();
            self.learn_signal("live_reset");
        }
        if leave || reset || to_schematic || clicked.is_some() {
            ctx.request_repaint();
        }
        // Coil-driven contacts are not in the operate list, so nothing here is driven.
        self.live_hold(ctx, pressed, &BTreeSet::new(), true);
        if let Some((symbol, group, together)) = clicked {
            self.live_pole_clicked(symbol, group, together);
        }
        self.controller_card(ctx, canvas);
        self.defects_card(ctx, canvas);
        self.protect_card(ctx, canvas);
    }
}

/// Reads wire and device states off a solution.
fn read_parts(
    project: &Project,
    solved: &super::Solved,
    states: &novo_sim::DeviceStates,
    loads: &BTreeSet<SymbolId>,
    tripped: &BTreeSet<DeviceId>,
) -> LiveParts {
    let netlist = &solved.netlist;
    let solution = &solved.settled.solution;
    let mut parts = LiveParts {
        potentials: project
            .potentials()
            .map(|p| {
                let earth = p.kind == PotentialKind::ProtectiveEarth;
                (p.id, (p.name.clone(), potential_color(p), earth))
            })
            .collect(),
        ..LiveParts::default()
    };
    for wire in project.wires() {
        let state = match solved.wire_net(wire).map(|n| solution.net(n)) {
            None | Some(Live::Dead) => WireState::Dead,
            Some(Live::Carries(p)) => WireState::Carries(*p),
            Some(Live::Shorted(_)) => WireState::Shorted,
        };
        parts.wires.insert(wire.id.raw(), state);
    }
    for symbol in project.symbols() {
        let Some(device) = symbol.device() else {
            continue;
        };
        let motor = states.motors.get(&symbol.id);
        let on = solved.settled.energized.contains(&symbol.id)
            || states.lamps.get(&symbol.id) == Some(&true)
            || matches!(motor, Some(MotorRun::Running { .. }))
            || (motor.is_none() && loads.contains(&symbol.id));
        // Protective earth on a terminal does not make a device live.
        let powered = (0..symbol.pins.len()).any(|pin| {
            match solution.of(netlist, Endpoint::pin(symbol.id, pin as u16)) {
                Live::Dead => false,
                Live::Carries(p) => !parts.potentials.get(p).is_some_and(|p| p.2),
                Live::Shorted(_) => true,
            }
        });
        let state = if tripped.contains(&device) || matches!(motor, Some(MotorRun::Fault)) {
            PartState::Fault
        } else if on {
            PartState::On
        } else if powered {
            PartState::Powered
        } else {
            PartState::Off
        };
        let slot = parts.devices.entry(device.raw()).or_insert(state);
        *slot = (*slot).max(state);
        if let Some(lit) = states.lamps.get(&symbol.id) {
            let colour = novo_sim::lamp_color(project, symbol).unwrap_or_default();
            parts.lamps.insert(device.raw(), (colour, *lit));
        }
    }
    parts.seal();
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_support::drive_with_cabinet;
    use crate::app::workspace::Workspace;
    use novo_core::PinRef;

    fn id_of(d: &crate::app::gate1_tests::Drive, code: &str) -> u64 {
        let project = d.app.backend.document().unwrap().project();
        let found = project.symbols().filter_map(|s| s.device()).find(|id| {
            project
                .device(*id)
                .is_some_and(|d| d.tag.device_code() == Some(code))
        });
        found.unwrap_or_else(|| panic!("no {code}")).raw()
    }

    fn symbol_of(project: &Project, code: &str, key: &str) -> SymbolId {
        project
            .symbols()
            .find(|s| {
                s.symbol.0.contains(key)
                    && s.pins.len() >= 2
                    && project
                        .pin_designation(PinRef::new(s.id, 0))
                        .is_some_and(|d| d.contains(code))
            })
            .unwrap_or_else(|| panic!("no {code} {key}"))
            .id
    }

    #[test]
    fn live_stays_in_the_cabinet_and_lights_wires_and_devices() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = drive_with_cabinet(dir.path());
        let ctx = d.ctx.clone();
        for shown in [Workspace::Cabinet, Workspace::View3d] {
            d.app.switch_workspace(shown);
            d.frame();
            d.app.run_command(&ctx, "sim.live", None);
            for _ in 0..3 {
                d.frame();
            }
            assert!(d.app.wb.live.on);
            assert_eq!(d.app.workspace(), shown, "no jump to the schematic");
            let parts = &d.app.wb.live.cabinet.parts;
            assert!(
                parts
                    .wires
                    .values()
                    .any(|w| matches!(w, WireState::Carries(_)))
            );
            assert!(parts.wires.values().any(|w| *w == WireState::Dead));
            // At rest the fuse has voltage and the contactor is not pulled in.
            assert_eq!(parts.devices[&id_of(&d, "F1")], PartState::Powered);
            assert_ne!(parts.devices[&id_of(&d, "K1")], PartState::On);

            let project = d.app.backend.document().unwrap().project();
            let start = symbol_of(project, "S1", "pushbutton_no");
            d.app.live_pole_pressed(start, 0);
            for _ in 0..3 {
                d.frame_held(
                    egui::Modifiers::NONE,
                    vec![egui::Event::PointerButton {
                        pos: egui::pos2(5.0, 5.0),
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            let parts = &d.app.wb.live.cabinet.parts;
            assert_eq!(parts.devices[&id_of(&d, "K1")], PartState::On);
            // The button comes up and the seal-in contact holds the contactor.
            d.frame_held(
                egui::Modifiers::NONE,
                vec![egui::Event::PointerButton {
                    pos: egui::pos2(5.0, 5.0),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            d.frame();
            d.frame();
            assert!(!d.app.wb.live.hold_is_down());
            let parts = &d.app.wb.live.cabinet.parts;
            assert_eq!(parts.devices[&id_of(&d, "K1")], PartState::On);
            d.app.run_command(&ctx, "sim.live", None);
            d.frame();
            assert!(!d.app.wb.live.on);
            // The next view starts from a plant that has never run.
            d.app.wb.live.invalidate();
        }
    }

    #[test]
    fn shift_l_switches_live_on_in_the_cabinet() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = drive_with_cabinet(dir.path());
        d.app.switch_workspace(Workspace::Cabinet);
        d.frame();
        d.key(egui::Key::L, egui::Modifiers::SHIFT);
        d.frame();
        assert_eq!(d.app.workspace(), Workspace::Cabinet);
        assert!(d.app.wb.live.on);
    }

    #[test]
    fn live_stays_on_between_the_drawing_the_plate_and_the_3d_view() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = drive_with_cabinet(dir.path());
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "sim.live", None);
        for shown in [Workspace::Cabinet, Workspace::Schematic, Workspace::View3d] {
            d.app.switch_workspace(shown);
            d.frame();
            assert!(d.app.wb.live.on, "{shown:?}");
        }
        d.app.switch_workspace(Workspace::Reports);
        assert!(!d.app.wb.live.on);
    }

    #[test]
    fn the_3d_scene_takes_the_live_colours_and_redraws() {
        use glam::Vec3;
        use novo_view3d::scene::{Item as Box3d, ItemId, PlateFrame, Pose, Shape, Wire};
        let mut scene = Scene::new(PlateFrame {
            width: 100.0,
            height: 100.0,
        });
        scene.push(Box3d::new(
            ItemId::new(ItemKind::Device, 7),
            Shape::Box,
            Pose::IDENTITY,
            Vec3::splat(10.0),
        ));
        for id in [1, TRANSIT_ID_BASE + 2] {
            scene.wires.push(Wire {
                id: ItemId::new(ItemKind::Wire, id),
                points: vec![Vec3::ZERO, Vec3::X],
                radius: 0.5,
                tint: None,
                stripe: Some([1, 2, 3]),
                mark: Default::default(),
                label: None,
            });
        }
        let mut live = CabinetLive::default();
        live.parts.devices.insert(7, PartState::On);
        live.parts.wires.insert(2, WireState::Shorted);
        live.parts.seal();
        let on = live.tinted(&scene, true);
        assert_ne!(on.revision, scene.revision, "the renderer draws it again");
        assert_eq!(
            on.wires[1].tint,
            Some(rgb(crate::theme::ui_palette().error))
        );
        assert!(on.wires[1].radius > on.wires[0].radius);
        assert_eq!(on.wires[0].stripe, None);
        assert_eq!(
            on.items[0].tint,
            Some(rgb(crate::theme::ui_palette().success))
        );
        assert!(Arc::ptr_eq(&on, &live.tinted(&scene, true)));
        // Heat keeps its colours on the devices.
        assert_eq!(live.tinted(&scene, false).items[0].tint, None);
        live.parts.devices.insert(7, PartState::Off);
        live.parts.seal();
        assert_ne!(live.tinted(&scene, true).revision, on.revision);
    }

    #[test]
    fn a_breaker_and_a_button_on_the_plate_work_by_the_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = drive_with_cabinet(dir.path());
        let ctx = d.ctx.clone();
        let extra = [(id_of(&d, "S1"), 100.0), (id_of(&d, "F3"), 400.0)];
        let doc = d.app.backend.document_mut().unwrap();
        let cab = doc.project().structures().next().unwrap().id;
        doc.transact("Place", |tx| {
            for (id, x) in extra {
                let at = novo_core::Point::new(x, 350.0);
                tx.place_device(novo_core::DeviceId::from(id), cab, at, false, None)?;
            }
            Ok(())
        })
        .unwrap();
        d.app.switch_workspace(Workspace::Cabinet);
        d.frame();
        d.app.run_command(&ctx, "sim.live", None);
        for _ in 0..4 {
            d.frame();
        }
        let centre = |d: &crate::app::gate1_tests::Drive, code: &str| {
            let id = id_of(d, code);
            d.ctx
                .read_response(egui::Id::new(("live_plate_control", id)))
                .unwrap_or_else(|| panic!("no control on {code}"))
                .rect
                .center()
        };
        let press = |d: &mut crate::app::gate1_tests::Drive, at: egui::Pos2, pressed: bool| {
            d.frame_held(
                egui::Modifiers::NONE,
                vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        };
        // The start button held on the plate pulls the contactor in, and it
        // seals in after the button comes up.
        let start = centre(&d, "S1");
        press(&mut d, start, true);
        d.frame();
        d.frame();
        press(&mut d, start, false);
        d.frame();
        d.frame();
        assert!(!d.app.wb.live.hold_is_down());
        let k1 = id_of(&d, "K1");
        assert_eq!(d.app.wb.live.cabinet.parts.devices[&k1], PartState::On);
        // The control breaker switched off on the plate drops it.
        let f3 = centre(&d, "F3");
        press(&mut d, f3, true);
        press(&mut d, f3, false);
        for _ in 0..3 {
            d.frame();
        }
        assert_ne!(d.app.wb.live.cabinet.parts.devices[&k1], PartState::On);
    }

    #[test]
    fn a_split_keeps_live_running_beside_the_drawing() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = drive_with_cabinet(dir.path());
        let ctx = d.ctx.clone();
        d.app.switch_workspace(Workspace::Schematic);
        d.app.open_in_split(
            Workspace::Cabinet,
            None,
            crate::app::split::layout::Zone::Right,
        );
        d.frame();
        // The drawing has the focus: the cabinet pane beside it is still fed.
        d.app.switch_workspace(Workspace::Schematic);
        d.app.run_command(&ctx, "sim.live", None);
        for _ in 0..3 {
            d.frame();
        }
        assert!(!d.app.wb.live.cabinet.parts.devices.is_empty());
        // Going to the cabinet, or to 3D in the drawing's place, keeps it on.
        d.app.switch_workspace(Workspace::Cabinet);
        d.frame();
        assert!(d.app.wb.live.on);
        d.app.switch_workspace(Workspace::View3d);
        d.frame();
        assert!(d.app.wb.live.on);
    }

    #[test]
    fn time_passes_once_a_frame() {
        let mut live = CabinetLive::default();
        assert_eq!(live.claim(4, 0.1), 0.1);
        assert_eq!(live.claim(4, 0.1), 0.0);
        assert_eq!(live.claim(5, 0.1), 0.1);
    }

    #[test]
    fn the_state_word_leaves_the_corner_a_control_covers() {
        let chip = egui::vec2(28.0, 14.0);
        let small = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(40.0, 40.0));
        let big = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(90.0, 120.0));
        assert!(chip_rect(small, chip).max.y < small.center().y);
        assert!(chip_rect(big, chip).min.y > big.center().y);
    }
}
