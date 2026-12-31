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

/// What the drawing says about an input at rest, from the contact or relay wired to its channel: a normally closed
/// contact rests TRUE, a normally open one FALSE, and the output of a safety relay is TRUE while it is healthy.
/// `None` when no contact is wired to the channel or its kind is not known.
pub(in crate::app) fn drawn_rest(
    project: &novo_core::Project,
    row: &novo_plc::IoRow,
) -> Option<DrawnRest> {
    for (_, id) in &row.connected {
        let novo_core::AnyId::Symbol(sid) = id else {
            continue;
        };
        let Some(sym) = project.symbol(*sid) else {
            continue;
        };
        let novo_core::SymbolRole::Device { device, .. } = &sym.role else {
            continue;
        };
        let Some(d) = project.device(*device) else {
            continue;
        };
        let relay = d.description.to_lowercase().contains("safety relay")
            || d.parts.iter().filter_map(|p| project.part(*p)).any(|p| {
                let t = format!("{} {} {}", p.order_number, p.type_number, p.description)
                    .to_lowercase();
                t.contains("safety relay") || t.contains("safety-relay")
            });
        let key = sym.symbol.0.as_str();
        if relay {
            return Some(DrawnRest {
                closed: true,
                latching: true,
                why: format!("safety relay {}", d.tag),
            });
        }
        match contact_rest(key) {
            Some(true) => {
                return Some(DrawnRest {
                    closed: true,
                    latching: false,
                    why: format!("normally closed contact {}", d.tag),
                });
            }
            Some(false) => {
                return Some(DrawnRest {
                    closed: false,
                    latching: false,
                    why: format!("normally open contact {}", d.tag),
                });
            }
            None => {}
        }
    }
    None
}

/// Whether a symbol key is a contact that rests closed (`Some(true)`), open (`Some(false)`), or neither or not known
/// (`None`: a changeover, or something that is not a contact). Looks at the words of the last part of the key:
/// `nc`, `pushbutton_nc`, `nc_delay_on` and `position_nc` are normally closed, `no`, `no_delay_off` ... normally open;
/// an emergency stop is a normally closed contact.
pub(in crate::app) fn contact_rest(key: &str) -> Option<bool> {
    let last = key.rsplit('/').next().unwrap_or(key);
    let words: Vec<&str> = last.split('_').collect();
    if words.contains(&"nc") || last == "emergency_stop" {
        Some(true)
    } else if words.contains(&"no") {
        Some(false)
    } else {
        None
    }
}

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
                    self.pick(DemoKind::Custom);
                    self.text = IO_STARTER_PROGRAM.to_owned();
                }
                self.blocks = built.text;
                self.io_notes = built.gaps.iter().map(line).collect();
                self.io_rests = built.rests;
                self.start();
            }
            Err(gaps) => {
                self.io_rests.clear();
                self.io_notes = if gaps.is_empty() {
                    vec!["The project's I/O list has no channel with a name and an address.".into()]
                } else {
                    gaps.iter().map(line).collect()
                };
            }
        }
    }

    fn pick(&mut self, kind: DemoKind) {
        self.kind = kind;
        self.text = kind.build().program().to_owned();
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

    /// Parse the text and start a fresh plant on it.
    fn start(&mut self) {
        match self.make_sim() {
            Ok(sim) => {
                self.sim = Some(sim);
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
                                "{}\n{}: {} signals, {} faults to plant",
                                c.summary,
                                c.difficulty.label(),
                                c.signals.len(),
                                c.faults.len()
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
                        .on_hover_text("Builds Your own plant from the cards of the drawing: every input channel becomes a button and every output channel a lamp, on its own address")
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
                    if !p.io_notes.is_empty() {
                        egui::CollapsingHeader::new(format!("{} channel(s) left out", p.io_notes.len()))
                            .id_salt("plant-io-notes")
                            .show(ui, |ui| {
                                for n in &p.io_notes {
                                    ui.weak(n);
                                }
                            });
                    }
                });
                {
                    let (summary, difficulty) = novo_examples::plant::gallery::describe(p.kind);
                    let card = p.cards.iter().find(|c| c.kind == p.kind);
                    let counts = card.map_or(String::new(), |c| {
                        format!(" ({} signals, {} faults to plant)", c.signals.len(), c.faults.len())
                    });
                    ui.weak(format!("{}: {summary}{counts}", difficulty.label()));
                }
                ui.horizontal(|ui| {
                    if p.running {
                        if widgets::primary_button(ui, "■ Stop plant").clicked() {
                            p.running = false;
                        }
                    } else if widgets::primary_button(ui, "▶ Run plant").clicked() {
                        if p.sim.is_some() && p.error.is_none() {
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
                        match p.make_sim() {
                            Ok(sim) => {
                                p.sim = Some(sim);
                                p.running = true;
                                p.error = None;
                            }
                            Err(e) => {
                                p.sim = None;
                                p.running = false;
                                p.error = Some(e);
                            }
                        }
                        p.fit = true;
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
                            ui.weak("One line per block: cylinder, valve, tank, lag (analog process), servo (analog axis), button, switch, lamp. Press Run plant or Restart plant to build it. The program below is written for the sample blocks: change it to match your addresses.");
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
                    self.wb.live.plc.plant.io_notes =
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
mod tests {
    use super::*;

    #[test]
    fn a_program_mistake_is_reported_and_nothing_starts() {
        let mut p = PlantRun {
            text: "PROGRAM Broken VAR x : BOOL; END_VAR x := ;".into(),
            ..PlantRun::default()
        };
        p.start();
        assert!(p.error.is_some());
        assert!(!p.running && p.sim.is_none());
    }

    #[test]
    fn a_block_mistake_is_reported_with_its_line_and_your_own_blocks_run() {
        let mut p = PlantRun::default();
        p.pick(DemoKind::Custom);
        p.blocks = "lamp a address=%QX0.0\nlag b drive=%QX0.1 value=%IW64".into();
        p.start();
        let e = p.error.clone().unwrap();
        assert!(e.starts_with("Blocks not read, line 2"), "{e}");
        assert!(p.sim.is_none());
        p.blocks = "servo arm setpoint=%QW64 position=%IW64\nlamp a address=%QX0.0".into();
        p.start();
        assert!(p.running && p.error.is_none());
        assert_eq!(p.sim.as_ref().unwrap().demo.status()[0].1, "2");
    }

    #[test]
    fn the_plc_cabinet_io_list_becomes_a_plant_with_buttons_lamps_and_a_list_of_gaps() {
        let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
        novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
        let project = doc.into_project();
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
        let mut p = PlantRun::default();
        let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
        p.use_io_rows(&rows, hints);
        assert_eq!(p.kind, DemoKind::Custom);
        assert!(p.error.is_none(), "{:?}", p.error);
        assert!(p.running, "the plant runs at once");
        let sim = p.sim.as_ref().unwrap();
        assert!(!sim.demo.operators().is_empty(), "inputs became buttons");
        assert!(p.blocks.contains("lamp "), "{}", p.blocks);
        // Analog channels and spares cannot be taken over, and the window says so.
        assert!(p.io_notes.iter().all(|n| !n.is_empty()));
        assert!(
            novo_examples::plant::demo::CoSim::with_demo(
                Box::new(novo_examples::plant::custom::Custom::parse(&p.blocks).unwrap()),
                &p.text
            )
            .is_ok()
        );
    }

    #[test]
    fn a_project_without_channels_leaves_a_reason_and_keeps_the_plant() {
        let mut p = PlantRun::default();
        p.use_io_rows(&[], Vec::new());
        assert_eq!(p.kind, DemoKind::SortingConveyor);
        assert_eq!(p.io_notes.len(), 1);
    }

    #[test]
    fn the_cabinets_stop_and_emergency_stop_ok_rest_true_from_the_drawing_and_start_rests_false() {
        let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
        novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
        let project = doc.into_project();
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
        let mut p = PlantRun::default();
        let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
        p.use_io_rows(&rows, hints);
        let rest = |name: &str| {
            p.io_rests
                .iter()
                .find(|r| r.signal == name)
                .unwrap_or_else(|| panic!("{name}: {:?}", p.io_rests))
        };
        let stop = rest("Stop");
        assert!(stop.closed && !stop.latching, "{stop:?}");
        assert!(
            matches!(&stop.source, novo_examples::plant::from_io::RestSource::Drawing(w) if w.contains("normally closed"))
        );
        let ok = rest("Emergency stop ok");
        assert!(ok.closed && ok.latching, "{ok:?}");
        assert!(
            matches!(&ok.source, novo_examples::plant::from_io::RestSource::Drawing(w) if w.contains("safety relay"))
        );
        let start = rest("Start");
        assert!(!start.closed, "{start:?}");
        // The plant itself starts with both TRUE, so a correct program can start.
        let sim = p.sim.as_ref().unwrap();
        assert!(sim.inputs().bool_at(&stop.address) && sim.inputs().bool_at(&ok.address));
        assert!(!sim.inputs().bool_at(&start.address));
    }

    #[test]
    fn a_rest_state_set_in_the_list_rebuilds_the_plant_and_is_kept() {
        let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
        novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
        let project = doc.into_project();
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
        let mut p = PlantRun::default();
        let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
        p.use_io_rows(&rows, hints);
        let start = p
            .io_rests
            .iter()
            .find(|r| r.signal == "Start")
            .unwrap()
            .address
            .clone();
        p.io_user.insert(start.clone(), true);
        p.rebuild_from_io(false);
        let r = p.io_rests.iter().find(|r| r.address == start).unwrap();
        assert!(r.closed);
        assert_eq!(r.source, novo_examples::plant::from_io::RestSource::User);
        assert!(p.sim.as_ref().unwrap().inputs().bool_at(&start));
    }

    #[test]
    fn every_contact_symbol_of_the_library_that_is_nc_or_no_gives_its_rest_state() {
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let mut seen = 0;
        for sym in library.iter() {
            let last = sym.id.rsplit('/').next().unwrap();
            let words: Vec<&str> = last.split('_').collect();
            let expect = if words.contains(&"nc") {
                Some(true)
            } else if words.contains(&"no") {
                Some(false)
            } else {
                None
            };
            if expect.is_some() {
                seen += 1;
            }
            assert_eq!(
                contact_rest(&sym.id),
                expect.or(if last == "emergency_stop" {
                    Some(true)
                } else {
                    None
                }),
                "{}",
                sym.id
            );
        }
        assert!(seen > 30, "{seen} contact symbols walked");
        // The ones the review named.
        for key in [
            "iec/contacts/nc",
            "iec/contacts/nc_delay_on",
            "iec/contacts/nc_delay_off",
        ] {
            assert_eq!(contact_rest(key), Some(true), "{key}");
        }
        for key in [
            "iec/contacts/no",
            "iec/contacts/no_delay_on",
            "iec/contacts/no_delay_off",
        ] {
            assert_eq!(contact_rest(key), Some(false), "{key}");
        }
        assert_eq!(contact_rest("iec/contacts/changeover"), None);
    }

    #[test]
    fn a_rest_state_ticked_in_the_list_keeps_the_learners_program_and_the_list_shows_only_on_your_own_plant()
     {
        let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
        novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
        let project = doc.into_project();
        let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
        let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
        let mut p = PlantRun::default();
        let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
        p.use_io_rows(&rows, hints);
        assert!(p.io_list_visible());
        p.text = "(* the learner's own program *)\n".to_owned();
        let start = p
            .io_rests
            .iter()
            .find(|r| r.signal == "Start")
            .unwrap()
            .address
            .clone();
        p.io_user.insert(start, true);
        p.rebuild_from_io(false);
        assert_eq!(p.text, "(* the learner's own program *)\n");
        assert!(p.io_list_visible());
        // On another plant's tab the list is gone, and picking back does not bring the old list's plant with it.
        p.pick(DemoKind::SortingConveyor);
        assert!(!p.io_list_visible());
    }

    #[test]
    fn each_plant_starts_on_its_own_program_and_picking_another_resets() {
        let mut p = PlantRun::default();
        p.start();
        assert!(p.running && p.error.is_none());
        let first = p.text.clone();
        p.pick(DemoKind::SlidingDoor);
        assert!(!p.running && p.sim.is_none());
        assert_ne!(p.text, first);
        p.start();
        assert!(p.running);
        p.sim.as_mut().unwrap().advance(0.5);
        assert!(p.sim.as_ref().unwrap().time_s() >= 0.5);
    }
}
