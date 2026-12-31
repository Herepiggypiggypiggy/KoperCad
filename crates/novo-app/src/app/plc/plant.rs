//! Training plants in the PLC program window (`Training plants…`): a sorting conveyor, a tank
//! with a pump or a sliding door in 3D, run by a program you can edit, on the virtual PLC.
//!
//! The plant models, the programs and the closed loop are `novo_examples::plant`; this file is
//! the window. The picture is generated from the plant state every frame, and a sensor in it
//! shows the signal the PLC reads, not what is physically in front of it.

use std::sync::Arc;

use eframe::egui;
use novo_examples::plant::demo::{CoSim, DemoKind};
use novo_examples::plant::from_io::{DrawnRest, InputRest};
use novo_examples::plant::io::IoImage;
use novo_theme::widgets;
use novo_view3d::camera::{Camera, ViewPreset};
use novo_view3d::palette::View3dTheme;
use novo_view3d::widget::{View3d, ViewOptions};
use novo_view3d::{Look, MeshLibrary};

use crate::app::NovoApp;

const VIEW_ID: u64 = 0x4801_5800;
/// The longest stretch of plant time advanced in one frame, s (after a stall).
const MAX_FRAME_S: f64 = 0.2;

const SPEEDS: [(f64, &str); 4] = [(1.0, "1×"), (2.0, "2×"), (5.0, "5×"), (10.0, "10×")];

mod rest;
pub(in crate::app) use rest::drawn_rest;
#[cfg(test)]
use rest::{contact_rest, relay_rest, stays_in};

/// The program a plant from the I/O list starts with: the plant is only the field side, the program is the learner's.
const IO_STARTER_PROGRAM: &str = "(* The buttons and lamps are the channels of this project's I/O list. Write the program here. *)\n";

/// What the Training plant window remembers.
pub(in crate::app) struct PlantRun {
    pub(in crate::app) open: bool,
    kind: DemoKind,
    text: String,
    /// The blocks of "Your own plant", one line per block.
    blocks: String,
    sim: Option<CoSim>,
    running: bool,
    speed: f64,
    error: Option<String>,
    view: View3d,
    library: Arc<MeshLibrary>,
    fit: bool,
    /// Run the plant on the PLC program of the drawing instead of on the window's own program.
    bound: bool,
    /// The size the picture had when it was last fitted, to fit again when the window is resized.
    fitted_for: egui::Vec2,
    /// "Plant from this project's I/O list" was pressed; the window fills it in after drawing.
    io_request: bool,
    /// What the last plant from the I/O list left out, one line per channel, or the reason it failed.
    io_notes: Vec<String>,
    /// Lines of the learner's that stay instead of a generated line on the same addresses.
    io_kept: Vec<String>,
    /// The learner's program of Your own plant while another plant is picked, and the blocks the I/O list last
    /// generated (what is not in them was added by hand and survives a rebuild).
    own_text: Option<String>,
    /// The program and the blocks the running plant was built from: Run plant resumes it only while both are unchanged.
    built_from: (String, String),
    io_generated: String,
    /// The rows the plant was built from, what the drawing says about each input (by raw address) and what the user
    /// set in the list, so that a changed rest state rebuilds the plant.
    io_rows: Vec<novo_plc::IoRow>,
    io_hints: std::collections::BTreeMap<String, DrawnRest>,
    io_user: std::collections::BTreeMap<String, bool>,
    /// The rest state of every input of the plant from the list, with where it came from.
    io_rests: Vec<InputRest>,
    /// One card per plant (summary, signals, faults), built once for the tabs' hover text and the info line.
    cards: Vec<novo_examples::plant::gallery::PlantCard>,
}

impl Default for PlantRun {
    fn default() -> Self {
        let kind = DemoKind::SortingConveyor;
        Self {
            open: false,
            kind,
            text: kind.build().program().to_owned(),
            blocks: novo_examples::plant::custom::SAMPLE.to_owned(),
            sim: None,
            running: false,
            speed: 1.0,
            error: None,
            view: View3d::new(VIEW_ID),
            library: novo_examples::plant::scene::shared_library(),
            fit: true,
            bound: false,
            fitted_for: egui::Vec2::ZERO,
            io_request: false,
            io_notes: Vec::new(),
            io_kept: Vec::new(),
            own_text: None,
            built_from: Default::default(),
            io_generated: String::new(),
            io_rows: Vec::new(),
            io_hints: Default::default(),
            io_user: Default::default(),
            io_rests: Vec::new(),
            cards: novo_examples::plant::gallery::gallery(),
        }
    }
}

impl PlantRun {
    /// The signals the plant hands the drawing's PLC this frame, while it runs on that PLC.
    pub(in crate::app) fn bound_inputs(&self, plc_running: bool) -> Option<IoImage> {
        if !(self.bound && self.running && plc_running) {
            return None;
        }
        self.sim.as_ref().map(CoSim::bound_inputs)
    }

    /// The plant runs for `dt` seconds on what the drawing's PLC wrote (speed 1×: the plant
    /// keeps the clock of the live view).
    pub(in crate::app) fn bound_step(&mut self, dt: f64, outputs: &IoImage) {
        if let Some(sim) = self.sim.as_mut().filter(|_| self.bound && self.running) {
            sim.step_with(dt, outputs);
        }
    }

    /// A bound, running plant of `kind` for a test of the closed loop with a drawing.
    #[cfg(test)]
    pub(in crate::app) fn bound_for_test(kind: DemoKind) -> Self {
        Self {
            kind,
            sim: CoSim::new(kind).ok(),
            running: true,
            bound: true,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(in crate::app) fn sim_for_test(&mut self) -> &mut CoSim {
        self.sim.as_mut().expect("a plant is running")
    }

    /// Makes "Your own plant" out of the rows of the project's I/O list: inputs become buttons and outputs
    /// lamps on the channel's own address. What cannot be taken over is listed in `io_notes`; the rest state of
    /// each input comes from the drawing (`hint`) where it is known.
    pub(in crate::app) fn use_io_rows(
        &mut self,
        rows: &[novo_plc::IoRow],
        hints: Vec<Option<DrawnRest>>,
    ) {
        self.io_hints = rows
            .iter()
            .zip(hints)
            .filter_map(|(r, h)| Some((r.address.clone()?, h?)))
            .collect();
        self.io_rows = rows.to_vec();
        self.io_user.clear();
        self.rebuild_from_io(true);
    }

    /// The rest-state list belongs to the plant built from the I/O list, so it shows on Your own plant only.
    fn io_list_visible(&self) -> bool {
        self.kind == DemoKind::Custom && !self.io_rests.is_empty()
    }

    /// Builds the plant again from the remembered rows, hints and the user's rest states.
    /// `first`: the plant is picked and gets the starter program; later rebuilds (a rest state ticked in the list)
    /// keep the program text the user has written.
    fn rebuild_from_io(&mut self, first: bool) {
        use novo_examples::plant::from_io::{Gap, from_io_list_with};
        let line = |g: &Gap| {
            let place = [g.station.as_str(), g.card_tag.as_str(), g.signal.as_str()]
                .iter()
                .filter(|t| !t.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            match &g.address {
                Some(a) => format!("{place} ({a}): {}", g.reason),
                None => format!("{place}: {}", g.reason),
            }
        };
        let hints = self.io_hints.clone();
        let drawn =
            move |r: &novo_plc::IoRow| r.address.as_ref().and_then(|a| hints.get(a).cloned());
        match from_io_list_with(&self.io_rows, &drawn, &self.io_user) {
            Ok(built) => {
                if first {
                    // The program the learner wrote on Your own plant stays, wherever it is kept now.
                    let sample = DemoKind::Custom.build().program().to_owned();
                    let current = if self.kind == DemoKind::Custom {
                        self.text.clone()
                    } else {
                        self.own_text.clone().unwrap_or_default()
                    };
                    self.pick(DemoKind::Custom);
                    self.text = if current.trim().is_empty() || current == sample {
                        IO_STARTER_PROGRAM.to_owned()
                    } else {
                        current
                    };
                }
                // Lines the learner wrote or changed by hand are not in what the list generated last time (or, on the
                // first press, in the sample): they stay, and a generated line on the same addresses gives way to them.
                let sample = novo_examples::plant::custom::SAMPLE;
                let before = if self.io_generated.is_empty() {
                    sample
                } else {
                    &self.io_generated
                };
                let old: std::collections::BTreeSet<&str> = before.lines().collect();
                let added: Vec<&str> = self
                    .blocks
                    .lines()
                    .filter(|l| !l.trim().is_empty() && !old.contains(l))
                    .collect();
                let addresses = |l: &str| -> Vec<String> {
                    l.split(|c: char| c.is_whitespace() || c == '=' || c == ',')
                        .filter(|w| w.starts_with('%'))
                        .map(str::to_owned)
                        .collect()
                };
                let taken: std::collections::BTreeSet<String> =
                    added.iter().flat_map(|l| addresses(l)).collect();
                let mut text = String::new();
                let mut kept = Vec::new();
                for l in built.text.lines() {
                    if addresses(l).iter().any(|a| taken.contains(a)) {
                        // Dropped for a line of the learner's on the same address; that line is listed.
                        kept.extend(
                            added
                                .iter()
                                .filter(|u| addresses(u).iter().any(|a| addresses(l).contains(a)))
                                .map(|u| (*u).to_owned()),
                        );
                    } else {
                        text.push_str(l);
                        text.push('\n');
                    }
                }
                for l in &added {
                    text.push_str(l);
                    text.push('\n');
                }
                self.io_generated = built.text;
                self.blocks = text;
                self.io_notes = built.gaps.iter().map(line).collect();
                kept.sort();
                kept.dedup();
                self.io_kept = kept;
                self.io_rests = built.rests;
                self.start();
            }
            Err(gaps) => {
                self.io_rests.clear();
                self.io_kept.clear();
                self.io_notes = if gaps.is_empty() {
                    vec!["The project's I/O list has no channel with a name and an address.".into()]
                } else {
                    gaps.iter().map(line).collect()
                };
            }
        }
    }

    fn pick(&mut self, kind: DemoKind) {
        if self.kind == DemoKind::Custom {
            self.own_text = Some(self.text.clone());
        }
        if self.io_rests.is_empty() {
            self.io_notes.clear();
        }
        self.kind = kind;
        self.text = match (kind, &self.own_text) {
            (DemoKind::Custom, Some(own)) => own.clone(),
            _ => kind.build().program().to_owned(),
        };
        self.sim = None;
        self.running = false;
        self.error = None;
        self.fit = true;
    }

    /// A fresh plant on the program text; "Your own plant" is built from the block lines first.
    fn make_sim(&self) -> Result<CoSim, String> {
        if self.kind == DemoKind::Custom {
            let plant = novo_examples::plant::custom::Custom::parse(&self.blocks)
                .map_err(|e| format!("Blocks not read, {e}"))?;
            CoSim::with_demo(Box::new(plant), &self.text).map_err(|e| e.to_string())
        } else {
            CoSim::with_program(self.kind, &self.text).map_err(|e| e.to_string())
        }
    }

    /// "Run on the drawing's PLC" was ticked: a fresh plant from its beginning, remembered as built from this text.
    fn start_with_plc(&mut self) {
        match self.make_sim() {
            Ok(sim) => {
                self.sim = Some(sim);
                self.built_from = (self.text.clone(), self.blocks.clone());
                self.running = true;
                self.error = None;
            }
            Err(e) => {
                self.sim = None;
                self.running = false;
                self.error = Some(e);
            }
        }
        self.fit = true;
    }

    /// Whether Run plant goes on with the plant that stands there: it was built from the text and blocks as they are.
    fn resumes(&self) -> bool {
        self.sim.is_some()
            && self.error.is_none()
            && self.built_from == (self.text.clone(), self.blocks.clone())
    }

    /// Parse the text and start a fresh plant on it.
    fn start(&mut self) {
        match self.make_sim() {
            Ok(sim) => {
                self.sim = Some(sim);
                self.built_from = (self.text.clone(), self.blocks.clone());
                self.running = true;
                self.error = None;
                self.fit = self.fit || self.sim.is_none();
            }
            Err(e) => {
                self.error = Some(e);
                self.running = false;
            }
        }
    }
}

/// The standing camera of a plant: one rule for all of them. It looks from the front and a
/// little above; the longer the plant is against its height (a belt), the more it turns to see
/// the length, and it is fitted so that the plant fills the picture.
fn camera_for(bounds: &novo_view3d::Aabb, aspect: f32) -> Camera {
    let (yaw, pitch) = ViewPreset::Iso.angles();
    let size = bounds.size();
    let length = size.x.max(size.z);
    let t = ((length / size.y.max(1.0) - 1.0) / 4.0).clamp(0.0, 1.0);
    let mut cam = Camera {
        yaw: yaw * (0.75 - 0.2 * t),
        pitch: pitch * (0.8 + 0.05 * t),
        ..Camera::default()
    };
    cam.fit_between(bounds, aspect, 0.0, 0.0);
    cam
}

/// The wired signals with a lit dot for each one that is on, in a row or in a column.
fn legend(ui: &mut egui::Ui, rows: &[novo_examples::plant::demo::SignalRow], column: bool) {
    let one = |ui: &mut egui::Ui, row: &novo_examples::plant::demo::SignalRow| {
        let (dot, colour) = if row.on {
            ("\u{25CF}", crate::theme::ui_palette().success)
        } else {
            ("\u{25CB}", ui.visuals().weak_text_color())
        };
        let kind = if row.output { "out" } else { "in" };
        // The dot and the text are one unit that never breaks across two lines.
        let mut job = egui::text::LayoutJob::default();
        let font = egui::TextStyle::Body.resolve(ui.style());
        job.append(
            &format!("{dot} "),
            0.0,
            egui::TextFormat::simple(font.clone(), colour),
        );
        job.append(
            &format!("{} {} ({kind})", row.name, row.address),
            0.0,
            egui::TextFormat::simple(font, ui.visuals().text_color()),
        );
        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
    };
    if column {
        for row in rows {
            ui.horizontal(|ui| one(ui, row));
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            for row in rows {
                one(ui, row);
                ui.add_space(6.0);
            }
        });
    }
}

/// The plant trend: what the plant did against plant time, lane by lane like the PLC trend.
/// Each lane is scaled to its own range; a bit is a step between its low and high.
fn plant_trend(ui: &mut egui::Ui, sim: &mut CoSim) {
    let rows = sim.signals();
    egui::CollapsingHeader::new("Plant trend")
        .id_salt("plant-trend")
        .default_open(false)
        .show(ui, |ui| {
            let p = crate::theme::ui_palette();
            ui.horizontal_wrapped(|ui| {
                for r in &rows {
                    let mut on = sim.trend.has(r.address);
                    if ui.checkbox(&mut on, r.name).on_hover_text(r.address).changed() {
                        if on {
                            sim.trend.add(r);
                        } else {
                            sim.trend.remove(r.address);
                        }
                    }
                }
                if ui.button("Clear").clicked() {
                    sim.trend.clear();
                }
            });
            if sim.trend.channels.is_empty() {
                ui.weak("Tick a signal to record it against plant time.");
                return;
            }
            let colors = [p.accent, p.success, p.warning, p.error, p.info];
            let lane = 34.0_f32;
            let lanes = sim.trend.channels.len() as f32;
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().min(760.0), lane * lanes),
                egui::Sense::hover(),
            );
            ui.painter().rect_filled(rect, 2.0, p.sunken);
            let times: Vec<(f64, f64)> = sim.trend.series(0);
            let (t0, t1) = (
                times.first().map_or(0.0, |s| s.0),
                times.last().map_or(1.0, |s| s.0),
            );
            let width = (t1 - t0).max(1e-9);
            for (i, c) in sim.trend.channels.iter().enumerate() {
                let series = sim.trend.series(i);
                let color = colors[i % colors.len()];
                let top = rect.top() + lane * i as f32;
                let (lo, hi) = if c.analog {
                    let (l, h) = series
                        .iter()
                        .map(|s| s.1)
                        .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
                    (l, h.max(l + 1e-9))
                } else {
                    (0.0, 1.0)
                };
                let points: Vec<egui::Pos2> = series
                    .iter()
                    .map(|(t, v)| {
                        egui::pos2(
                            rect.left() + ((t - t0) / width) as f32 * rect.width(),
                            top + lane - 5.0 - ((v - lo) / (hi - lo)) as f32 * (lane - 10.0),
                        )
                    })
                    .collect();
                if points.len() >= 2 {
                    ui.painter()
                        .add(egui::Shape::line(points, egui::Stroke::new(1.5, color)));
                }
                ui.painter().text(
                    egui::pos2(rect.left() + 4.0, top + 2.0),
                    egui::Align2::LEFT_TOP,
                    {
                        let v = sim.trend.latest(i).unwrap_or(0.0);
                        if c.analog {
                            format!("{} = {v:.0} counts", c.name)
                        } else {
                            format!("{} = {}", c.name, if v > 0.5 { "on" } else { "off" })
                        }
                    },
                    egui::FontId::proportional(11.0),
                    color,
                );
            }
            ui.weak(format!(
                "{} samples, {:.0} s of plant time, one every {:.1} s; each lane scaled to its own range",
                sim.trend.len(),
                t1 - t0,
                sim.trend.every_s
            ));
        });
}

impl NovoApp {
    pub(in crate::app) fn plant_window(&mut self, ctx: &egui::Context) {
        if !self.wb.live.plc.plant.open {
            return;
        }
        let dark = ctx.global_style().visuals.dark_mode;
        let reduced = self.settings.reduce_motion;
        let mut open = true;
        let plc_running = self.wb.live.plc.is_running();
        let p = &mut self.wb.live.plc.plant;
        let bound = p.bound && plc_running;
        let frame_s = f64::from(ctx.input(|i| i.stable_dt)).min(MAX_FRAME_S);
        if p.running
            && !bound
            && let Some(sim) = p.sim.as_mut()
        {
            sim.advance(frame_s * p.speed);
        }
        crate::app::panel::dialog(ctx, "Training plant", [980.0, 820.0])
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                // Wraps: the plants no longer fit in one row at 1366 px.
                ui.horizontal_wrapped(|ui| {
                    let mut chosen = None;
                    for kind in DemoKind::ALL {
                        let tab = ui.selectable_label(p.kind == kind, kind.title());
                        let tab = match p.cards.iter().find(|c| c.kind == kind) {
                            Some(c) => tab.on_hover_text(format!(
                                "{}\n{}: {} signals, {} {} to plant",
                                c.summary,
                                c.difficulty.label(),
                                c.signals.len(),
                                c.faults.len(),
                                if c.faults.len() == 1 { "fault" } else { "faults" }
                            )),
                            None => tab,
                        };
                        if tab.clicked() {
                            chosen = Some(kind);
                        }
                    }
                    if let Some(kind) = chosen.filter(|k| *k != p.kind) {
                        p.pick(kind);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Plant from this project's I/O list")
                        .on_hover_text("Builds Your own plant from the cards of the drawing: every input channel becomes a button (a selector, key switch, pull cord or emergency stop a switch) and every output channel a lamp, on its own address")
                        .clicked()
                    {
                        p.io_request = true;
                    }
                    if p.io_list_visible() {
                        let guessed = p.io_rests.iter().filter(|r| r.safety_unknown).count();
                        let title = if guessed > 0 {
                            format!("Rest state of the inputs, {guessed} to check")
                        } else {
                            "Rest state of the inputs".to_owned()
                        };
                        let mut changed = None;
                        egui::CollapsingHeader::new(title)
                            .id_salt("plant-io-rests")
                            .default_open(guessed > 0)
                            .show(ui, |ui| {
                                ui.weak("A normally closed contact reads TRUE at rest. Where the drawing does not say, the input is assumed normally open: set it here. Changing one rebuilds the plant blocks from the list and keeps your program.");
                                for r in &p.io_rests {
                                    ui.horizontal_wrapped(|ui| {
                                        let mut closed = r.closed;
                                        if ui.checkbox(&mut closed, format!("{} {} rests TRUE", r.signal, r.address)).changed() {
                                            changed = Some((r.address.clone(), closed));
                                        }
                                        let (text, warn) = match &r.source {
                                            novo_examples::plant::from_io::RestSource::Drawing(w) => (format!("from the drawing: {w}"), false),
                                            novo_examples::plant::from_io::RestSource::User => ("set by you".to_owned(), false),
                                            novo_examples::plant::from_io::RestSource::Name => ("guessed from the name".to_owned(), true),
                                            novo_examples::plant::from_io::RestSource::Unknown if r.safety_unknown => ("safety signal, no contact known on the drawing: check it".to_owned(), true),
                                            novo_examples::plant::from_io::RestSource::Unknown => ("no contact known: assumed normally open".to_owned(), false),
                                        };
                                        if warn {
                                            ui.colored_label(ui.visuals().warn_fg_color, text);
                                        } else {
                                            ui.weak(text);
                                        }
                                    });
                                }
                            });
                        if let Some((address, closed)) = changed {
                            p.io_user.insert(address, closed);
                            p.rebuild_from_io(false);
                        }
                    }
                    if !p.io_notes.is_empty() && p.io_rests.is_empty() {
                        // The plant could not be made: say why, in the open.
                        for n in &p.io_notes {
                            ui.colored_label(ui.visuals().warn_fg_color, n);
                        }
                    } else if p.kind == DemoKind::Custom && (!p.io_notes.is_empty() || !p.io_kept.is_empty()) {
                        if !p.io_kept.is_empty() {
                            egui::CollapsingHeader::new(format!("{} of your lines kept instead of generated ones", p.io_kept.len()))
                                .id_salt("plant-io-kept")
                                .show(ui, |ui| {
                                    ui.weak("A generated line on the same address as a line you wrote or changed is not used: yours stays, so a rest state ticked for that input does not change anything.");
                                    for n in &p.io_kept {
                                        ui.weak(n);
                                    }
                                });
                        }
                        if !p.io_notes.is_empty() {
                        egui::CollapsingHeader::new(format!("{} channel(s) left out", p.io_notes.len()))
                            .id_salt("plant-io-notes")
                            .show(ui, |ui| {
                                for n in &p.io_notes {
                                    ui.weak(n);
                                }
                            });
                        }
                    }
                });
                {
                    let (summary, difficulty) = novo_examples::plant::gallery::describe(p.kind);
                    let card = p.cards.iter().find(|c| c.kind == p.kind);
                    // Your own plant has as many signals as its blocks make, not as many as the sample.
                    let counts = card.filter(|_| p.kind != DemoKind::Custom).map_or(String::new(), |c| {
                        format!(
                            " ({} signals, {} {} to plant)",
                            c.signals.len(),
                            c.faults.len(),
                            if c.faults.len() == 1 { "fault" } else { "faults" }
                        )
                    });
                    ui.weak(format!("{}: {summary}{counts}", difficulty.label()));
                }
                ui.horizontal(|ui| {
                    if p.running {
                        if widgets::primary_button(ui, "■ Stop plant").clicked() {
                            p.running = false;
                        }
                    } else if widgets::primary_button(ui, "▶ Run plant").clicked() {
                        if p.resumes() {
                            p.running = true;
                        } else {
                            p.start();
                        }
                    }
                    if ui
                        .button("↻ Restart plant")
                        .on_hover_text("Read the program text again and start the plant from its beginning")
                        .clicked()
                    {
                        p.start();
                    }
                    ui.separator();
                    for (s, label) in SPEEDS {
                        if ui.selectable_label(p.speed == s, label).clicked() {
                            p.speed = s;
                        }
                    }
                    if let Some(sim) = &p.sim {
                        ui.weak(format!("{:.1} s", sim.time_s()));
                    }
                });
                ui.horizontal(|ui| {
                    let hint = if plc_running {
                        "The plant's sensors go to the inputs of the drawing and the drawn outputs drive the plant, so the program in the PLC program window and the PLC cards of the drawing run it. A push button drawn on the same address keeps working."
                    } else {
                        "Run the program in the PLC program window first; then the plant can run on the drawing."
                    };
                    let box_ = ui
                        .add_enabled(plc_running, egui::Checkbox::new(&mut p.bound, "Run on the drawing's PLC"))
                        .on_hover_text(hint);
                    if box_.changed() && p.bound {
                        // The plant starts with the PLC, from its beginning.
                        p.start_with_plc();
                    }
                    if bound {
                        ui.weak("Sensors drive the drawn inputs, the drawn outputs drive the plant. Speed is 1×.");
                    }
                });
                if let Some(e) = &p.error {
                    let note = if e.starts_with("Blocks not read") {
                        e.clone()
                    } else {
                        format!("Program not read: {e}")
                    };
                    ui.colored_label(ui.visuals().error_fg_color, note);
                }
                if p.kind == DemoKind::Custom {
                    egui::CollapsingHeader::new("Plant blocks")
                        .id_salt("plant-blocks")
                        .default_open(true)
                        .show(ui, |ui| {
                            let program_hint = if p.io_generated.is_empty() {
                                "The program below is written for the sample blocks: change it to match your addresses."
                            } else {
                                "These blocks come from the project's I/O list (buttons and lamps on the channels' own addresses): write the program below for them."
                            };
                            ui.weak(format!("One line per block: cylinder, valve, tank, lag (analog process), servo (analog axis), button, switch, lamp. Press Restart plant, or Run plant after a change, to build it. {program_hint}"));
                            egui::ScrollArea::vertical()
                                .id_salt("plant_blocks")
                                .max_height(110.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut p.blocks)
                                            .code_editor()
                                            .desired_rows(5)
                                            .desired_width(f32::INFINITY),
                                    );
                                });
                        });
                }
                if let Some(sim) = p.sim.as_mut() {
                    ui.horizontal_wrapped(|ui| {
                        for op in sim.demo.operators() {
                            let on = sim.inputs().bool_at(op.address);
                            if op.momentary {
                                let b = ui.button(op.label);
                                // NC buttons (Stop) read TRUE while healthy: pressing opens them.
                                let rest = sim.demo.operator_defaults().bool_at(op.address);
                                sim.set_operator(op.address, if b.is_pointer_button_down_on() { !rest } else { rest });
                            } else {
                                let mut v = on;
                                if ui.checkbox(&mut v, op.label).changed() {
                                    sim.set_operator(op.address, v);
                                }
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (name, value) in sim.demo.status() {
                            ui.label(egui::RichText::new(format!("{name}: {value}")).strong());
                        }
                        let outs = sim
                            .outputs()
                            .iter()
                            .filter(|(_, v)| v.as_bool())
                            .map(|(k, _)| k.to_owned())
                            .collect::<Vec<_>>();
                        ui.weak(format!("outputs on: {}", if outs.is_empty() { "none".into() } else { outs.join(" ") }));
                    });
                    let faults = sim.demo.faults();
                    if !faults.is_empty() {
                        egui::CollapsingHeader::new("Plant a fault")
                            .id_salt("plant-faults")
                            .default_open(false)
                            .show(ui, |ui| {
                                for f in faults {
                                    let mut on = f.on;
                                    if ui.checkbox(&mut on, f.name).on_hover_text(f.hint).changed() {
                                        sim.demo.set_fault(f.name, on);
                                    }
                                }
                            });
                    }
                    plant_trend(ui, sim);
                    let scene = {
                        let mut s = sim.scene();
                        s.revision = sim.revision();
                        s.pose_revision = s.revision;
                        Arc::new(s)
                    };
                    let rows = sim.signals();
                    // A compact plant (a tank) in a wide window leaves the sides empty: its
                    // signals stand in a column beside the picture instead of above it.
                    let extent = scene.bounds().size();
                    let compact = extent.x < extent.y * 1.4;
                    if !compact {
                        legend(ui, &rows, false);
                    }
                    let now = ui.input(|i| i.time);
                    let height = (ui.available_height() - 150.0).max(300.0);
                    let column = if compact { 300.0 } else { 0.0 };
                    let size = egui::vec2((ui.available_width() - column).max(300.0), height);
                    // Fitted to the plant at an angle; fitted again when the window is resized.
                    if p.fit || (size - p.fitted_for).abs().max_elem() > 2.0 {
                        p.fit = false;
                        p.fitted_for = size;
                        let aspect = size.x / size.y.max(1.0);
                        p.view
                            .go_to_camera(camera_for(&scene.bounds(), aspect), now, reduced);
                    }
                    let theme = if dark { View3dTheme::Dark } else { View3dTheme::Light };
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui(size, |ui| {
                            p.view.show(
                                ui,
                                &scene,
                                &p.library,
                                &Look::for_theme(theme),
                                ViewOptions {
                                    reduced_motion: reduced,
                                },
                            );
                        });
                        if compact {
                            ui.vertical(|ui| legend(ui, &rows, true));
                        }
                    });
                    ui.label(egui::RichText::new("Picture, not measurement").strong());
                    ui.weak("A training plant: speeds, times and sizes are round numbers, products are boxes, there is no friction or slip. A sensor shows the signal the PLC reads, so a broken wire shows as clear.");
                } else {
                    ui.weak("Press Run plant to start the plant on the program below. The program is a teaching example, not a verified machine program.");
                }
                if bound {
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("plant_text")
                    .max_height(80.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut p.text)
                                .code_editor()
                                .desired_rows(4)
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        if self.wb.live.plc.plant.io_request {
            self.wb.live.plc.plant.io_request = false;
            let rows = self.backend.document().map(|doc| {
                let functions: &dyn novo_plc::index::Functions = match self.library() {
                    Some(library) => library,
                    None => &novo_plc::FromKey,
                };
                let project = doc.project();
                let rows = novo_plc::PlcIndex::build(project, functions).io_rows(project);
                let hints = rows
                    .iter()
                    .map(|r| drawn_rest(project, r))
                    .collect::<Vec<_>>();
                (rows, hints)
            });
            match rows {
                Some((rows, hints)) if !rows.is_empty() => {
                    self.wb.live.plc.plant.use_io_rows(&rows, hints)
                }
                _ => {
                    let plant = &mut self.wb.live.plc.plant;
                    plant.io_rests.clear();
                    plant.io_kept.clear();
                    plant.io_notes =
                        vec!["The project has no PLC cards. Add one first: press Ctrl+K and run Add PLC card".into()];
                }
            }
        }
        if !open {
            self.wb.live.plc.plant.open = false;
        }
        if self.wb.live.plc.plant.running {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests;
