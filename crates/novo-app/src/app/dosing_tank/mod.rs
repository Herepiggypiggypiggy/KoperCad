//! Dosing (`sim.dosing`, Simulate > Site > Dosing: contact tank): the solution tank, the metering pumps
//! and the contact tank of a dosing station in the live view. The pumps whose motors run in the drawing
//! give their solution to the water, and flow, tank, bund and residual work the contacts of the drawing
//! (engine `novo_examples::pumping::dosing`).
//!
//! The project property `process.dosing` holds the sizes, a contact carries `process.dosing_watch` and
//! a pump motor `process.pump`. The dosing station configurator writes them.

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::dosing::{
    DOSING_KEY, Dosing, DosingSpec, EMPTY_SHARE, WATCH_KEY, Watch, t10_share,
};
use novo_theme::kit::NumberField;
use novo_theme::tokens;

use super::live::LiveView;
use super::process_sim::{self, Pump, Sensor, TREND_MIN, Trend, motor_word, short};
use super::process_window::{Marks, Process, ProcessWindow, Scope, Words};
use super::state::NovoApp;

#[cfg(test)]
mod tests;

/// The station of the open project, bound to its devices.
pub(crate) struct Bound {
    station: Dosing,
    pumps: Vec<Pump>,
    contacts: Vec<(Watch, Sensor)>,
    trend: Trend,
}

/// The window and what it runs.
pub(crate) type DosingTank = ProcessWindow<Bound>;

impl Process for Bound {
    const KEY: &'static str = DOSING_KEY;
    const WORDS: Words = Words {
        title: "Dosing",
        id: "dosing_tank",
        help: "The dosing pumps whose motors run in the live view give their solution to the water. On \
drives they follow the flow meter. The water uses up a part of the chemical at once, the rest decays on \
its way through the contact tank, and the analyser at the outlet says what is left. The contact tank is a \
row of mixed cells, and demand and decay are numbers you give: an estimate, not a measurement and no proof \
that water is disinfected.",
        missing: "This project has no dosing station. Make one with the Process and pumping kit: it brings \
its tanks along.",
        what: "water",
        runs: "Water runs",
        fast: Some(("dosing.time", "60×")),
        size: [440.0, 600.0],
    };

    fn bind(scope: &Scope, spec: &str) -> Result<Bound, String> {
        let spec =
            DosingSpec::parse(spec).map_err(|e| format!("The station cannot be read: {e}"))?;
        let pumps = process_sim::pumps(scope, "dosing");
        if pumps.is_empty() {
            return Err("No motor of this project drives a dosing pump.".into());
        }
        let mut station = Dosing::new(spec, pumps.len());
        station.settle();
        Ok(Bound {
            station,
            pumps,
            contacts: process_sim::sensors(scope, WATCH_KEY, Watch::parse),
            trend: Trend::default(),
        })
    }

    fn carry_on(&mut self, old: Bound) {
        if self.station.spec == old.station.spec && self.pumps.len() == old.pumps.len() {
            self.station = old.station;
            self.trend = old.trend;
        }
    }

    fn restart(&mut self) {
        self.station = self.station.at_rest();
        self.station.settle();
        self.trend.clear();
    }

    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) {
        let motors = live.motor_states(project);
        let on: Vec<bool> = self
            .pumps
            .iter_mut()
            .map(|p| p.speed(&motors) > 0.0)
            .collect();
        self.station.step(dt, &on);
        for (watch, sensor) in &self.contacts {
            sensor.hold(live, self.station.holds(*watch));
        }
        self.trend
            .push(self.station.time_s, self.station.residual_mg_l());
    }

    fn values(&self) -> Vec<(&'static str, &'static str, f64)> {
        vec![
            (
                "residual at the outlet",
                "mg/l",
                self.station.residual_mg_l(),
            ),
            ("chemical in the tank", "l", self.station.tank_l),
        ]
    }

    fn picture(&self, ui: &mut egui::Ui) {
        picture(ui, self);
    }

    fn controls(&mut self, ui: &mut egui::Ui, marks: &mut Marks) {
        let s = &mut self.station;
        let most = 1.5 * s.spec.design_flow_m3h;
        ui.horizontal_wrapped(|ui| {
            ui.label("Water flow");
            ui.spacing_mut().slider_width = 120.0;
            let slide = ui.add(egui::Slider::new(&mut s.flow_m3h, 0.0..=most).show_value(false));
            marks.push(("dosing.flow", slide, "Water flow"));
            ui.add(
                NumberField::new(&mut s.flow_m3h)
                    .range(0.0..=most)
                    .unit("m³/h"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            let fill = ui.button("Fill the tank").on_hover_text(
                "Fresh solution up to the brim, the leak closed and the bund pumped dry",
            );
            if fill.clicked() {
                s.tank_l = s.spec.tank_l;
                s.bund_l = 0.0;
                s.leaks = false;
            }
            marks.push(("dosing.fill", fill, "Fill the tank"));
            let flush = ui
                .button("Flush the contact tank")
                .on_hover_text("Clean water in it, as at the first start");
            if flush.clicked() {
                s.flush();
            }
            marks.push(("dosing.flush", flush, "Flush the contact tank"));
            let leak = ui
                .checkbox(&mut s.leaks, "The tank leaks")
                .on_hover_text("The solution runs into the bund around the tank");
            marks.push(("dosing.leak", leak, "The tank leaks"));
        });
    }

    fn results(&self, ui: &mut egui::Ui) {
        results(ui, self);
    }

    fn faults(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Faults")
            .id_salt("dosing_tank_faults")
            .show(ui, |ui| {
                for (pump, run) in self.pumps.iter().zip(&mut self.station.pumps) {
                    ui.checkbox(
                        &mut run.gas,
                        format!("Gas in the pump head of {}", short(&pump.tag)),
                    )
                    .on_hover_text("The motor turns and no solution comes. Only the residual contact sees that, and later");
                }
                for (watch, sensor) in &self.contacts {
                    let stuck = &mut self.station.stuck[*watch as usize];
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} {}", short(&sensor.tag), watch_word(*watch)));
                        for (word, value) in [
                            ("Works", None),
                            ("Says yes", Some(true)),
                            ("Says no", Some(false)),
                        ] {
                            ui.selectable_value(stuck, value, word);
                        }
                    });
                }
            });
    }
}

impl NovoApp {
    /// `sim.dosing`: opens the window with the water running, and the live view with it.
    pub(in crate::app) fn toggle_dosing_tank(&mut self) {
        self.toggle_process(|w| &mut w.dosing_tank);
    }

    pub(in crate::app) fn dosing_tank_window(&mut self, ctx: &egui::Context) {
        self.process_window(ctx, |w| &mut w.dosing_tank);
    }
}

/// What a contact says when its case is there.
fn watch_word(watch: Watch) -> &'static str {
    match watch {
        Watch::Flow => "water flows",
        Watch::Tank => "tank not empty",
        Watch::Bund => "liquid in the bund",
        Watch::Residual => "residual is enough",
    }
}

/// The solution tank and the cells of the contact tank, and below them the residual over time.
fn picture(ui: &mut egui::Ui, b: &Bound) {
    let size = egui::vec2(ui.available_width().max(280.0), 210.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pal = crate::theme::ui_palette();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let (s, spec) = (&b.station, &b.station.spec);
    let area = rect.shrink2(egui::vec2(10.0, 12.0));
    let plant = egui::Rect::from_min_max(
        area.min,
        egui::pos2(area.right(), area.top() + area.height() * 0.48),
    );
    let most = (1.2 * spec.dose_mg_l)
        .max(1.2 * spec.min_residual_mg_l)
        .max(1e-6);
    tanks(&p, plant, s, most, pal, &font);

    // The words of the lines stand right of the plot, where the trend never comes.
    let plot = egui::Rect::from_min_max(
        egui::pos2(area.left(), plant.bottom() + 14.0),
        egui::pos2(area.right() - 92.0, area.bottom() - 8.0),
    );
    let y = |c: f64| plot.bottom() - (c / most).clamp(0.0, 1.0) as f32 * plot.height();
    let enough = s.holds(Watch::Residual);
    let tag = b
        .contacts
        .iter()
        .find(|(w, _)| *w == Watch::Residual)
        .map_or("", |(_, c)| short(&c.tag));
    p.hline(
        plot.x_range(),
        y(spec.min_residual_mg_l),
        egui::Stroke::new(1.0, pal.border_subtle),
    );
    p.text(
        egui::pos2(plot.right() + 6.0, y(spec.min_residual_mg_l)),
        egui::Align2::LEFT_CENTER,
        format!("{tag} low {:.2}", spec.min_residual_mg_l),
        font.clone(),
        if enough {
            pal.text_secondary
        } else {
            pal.warning
        },
    );
    p.add(b.trend.line((s.time_s, s.residual_mg_l()), plot, y));
    p.text(
        egui::pos2(plot.right(), rect.bottom() - 1.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("residual, last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
    response.on_hover_text(format!(
        "Contact tank of {:.1} m³ as {} mixed cells. Solution tank of {:.0} l; its float opens below {:.0} %.",
        spec.contact_m3,
        spec.cells,
        spec.tank_l,
        EMPTY_SHARE * 100.0
    ));
}

fn tanks(
    p: &egui::Painter,
    plant: egui::Rect,
    s: &Dosing,
    most: f64,
    pal: &novo_theme::Palette,
    font: &egui::FontId,
) {
    let line = egui::Stroke::new(1.5, pal.border_strong);
    let tank = egui::Rect::from_min_max(
        plant.min + egui::vec2(6.0, 0.0),
        egui::pos2(plant.left() + 62.0, plant.bottom() - 8.0),
    );
    // The bund around it.
    let bund = [
        egui::pos2(plant.left(), plant.bottom() - 26.0),
        egui::pos2(plant.left(), plant.bottom() - 3.0),
        egui::pos2(tank.right() + 6.0, plant.bottom() - 3.0),
        egui::pos2(tank.right() + 6.0, plant.bottom() - 26.0),
    ];
    if s.bund_l > 0.0 {
        let wet = (4.0 + 16.0 * (s.bund_l / (0.1 * s.spec.tank_l)).min(1.0)) as f32;
        p.rect_filled(
            egui::Rect::from_min_max(egui::pos2(bund[1].x, bund[1].y - wet), bund[2]),
            0.0,
            pal.error.gamma_multiply(0.5),
        );
    }
    p.line(bund.to_vec(), line);
    p.rect_filled(tank, 2.0, pal.raised);
    let full = (s.tank_l / s.spec.tank_l).clamp(0.0, 1.0);
    p.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(tank.left(), tank.bottom() - full as f32 * tank.height()),
            tank.max,
        ),
        2.0,
        pal.warning.gamma_multiply(0.45),
    );
    p.rect_stroke(tank, 2.0, line, egui::StrokeKind::Inside);
    p.text(
        tank.center(),
        egui::Align2::CENTER_CENTER,
        format!("{:.0} l", s.tank_l),
        egui::FontId::proportional(tokens::FONT_BODY),
        pal.text_strong,
    );

    let water = egui::Rect::from_min_max(egui::pos2(tank.right() + 44.0, plant.top()), plant.max);
    // The hose from the pumps to the inlet, coloured while solution comes.
    let gives = s.pumps.iter().any(|q| q.lph > 0.0);
    p.line(
        vec![
            tank.right_top() + egui::vec2(0.0, 12.0),
            egui::pos2(water.left(), tank.top() + 12.0),
        ],
        egui::Stroke::new(
            2.0,
            if gives {
                pal.warning
            } else {
                pal.border_subtle
            },
        ),
    );
    let n = s.cells.len();
    let width = water.width() / n as f32;
    for (i, c) in s.cells.iter().enumerate() {
        let cell = egui::Rect::from_min_size(
            egui::pos2(water.left() + width * i as f32, water.top()),
            egui::vec2(width, water.height() - 8.0),
        );
        // Clean water is blue and turns towards the colour of the solution with what it holds.
        let ink = pal
            .info
            .lerp_to_gamma(pal.warning, (c / most).clamp(0.0, 1.0) as f32);
        p.rect_filled(cell, 0.0, ink.gamma_multiply(0.45));
        if i > 0 {
            // Baffles stand by turns on the floor and at the surface.
            let gap = if i % 2 == 0 { 0.0..=0.8 } else { 0.2..=1.0 };
            p.vline(
                cell.left(),
                (cell.top() + gap.start() * cell.height())
                    ..=(cell.top() + gap.end() * cell.height()),
                line,
            );
        }
        if n <= 6 {
            p.text(
                cell.center(),
                egui::Align2::CENTER_CENTER,
                format!("{c:.2}"),
                font.clone(),
                pal.text_strong,
            );
        }
    }
    let shell =
        egui::Rect::from_min_max(water.min, egui::pos2(water.right(), water.bottom() - 8.0));
    p.rect_stroke(shell, 0.0, line, egui::StrokeKind::Inside);
}

/// Why too little of the chemical is left, in words; `None` when enough is.
fn too_low(b: &Bound) -> Option<&'static str> {
    let (s, spec) = (&b.station, &b.station.spec);
    if s.residual_mg_l() >= spec.min_residual_mg_l || s.flow_m3h <= 0.0 {
        return None;
    }
    let fed = b.pumps.iter().any(|p| p.is_fed());
    let gives = s.pumps.iter().any(|p| p.lph > 0.0);
    Some(if !fed && !s.holds(Watch::Tank) {
        "the dosing tank is empty, so its float stops the pumps"
    } else if !fed && s.holds(Watch::Bund) {
        "there is liquid in the bund, so its float stops the pumps"
    } else if !fed && !s.holds(Watch::Flow) {
        "the flow switch sees no flow, so the pumps stand still"
    } else if !fed {
        "no pump runs: switch the pumps to automatic in the drawing, and press Reset and Start"
    } else if !gives {
        "a pump runs and gives nothing: gas in its head, or an empty tank"
    } else if spec.settled_mg_l(s.flow_m3h, s.dose_mg_l) >= spec.min_residual_mg_l {
        "the dosed water has not reached the outlet yet"
    } else {
        "the dose is too low for this water and this stay in the tank"
    })
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let (s, spec) = (&b.station, &b.station.spec);
    ui.label(format!(
        "Dose {:.2} mg/l · {:.2} mg/l left at the outlet · after {} min",
        s.dose_mg_l,
        s.residual_mg_l(),
        (s.time_s / 60.0).floor()
    ));
    if let Some(stay) = spec.stay_min(s.flow_m3h) {
        ui.label(format!(
            "In the contact tank {stay:.0} min, a tenth is out after {:.0} min",
            stay * t10_share(spec.cells)
        ))
        .on_hover_text(
            "Water does not all stay as long. The time after which a tenth has left is what contact \
times are judged by",
        );
        ui.label(format!(
            "Contact value {:.1} mg/l min",
            s.ct_mg_min_l().unwrap_or(0.0)
        ))
        .on_hover_text(
            "What is left at the outlet times the time a tenth of the water left in. What a water \
needs depends on the chemical, the germ, temperature and pH: take it from your own rules",
        );
    }
    egui::Grid::new("dosing_tank_pumps")
        .striped(true)
        .num_columns(5)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for head in ["Pump", "", "l/h", "Given l", "Starts"] {
                ui.weak(head);
            }
            ui.end_row();
            for (pump, run) in b.pumps.iter().zip(&s.pumps) {
                ui.label(short(&pump.tag)).on_hover_text(&pump.tag);
                match motor_word(pump.run) {
                    ("runs", _) if run.lph <= 0.0 => ui.colored_label(pal.error, "gives nothing"),
                    ("runs", _) => ui.colored_label(pal.success, "runs"),
                    (word, true) => ui.colored_label(pal.error, word),
                    (word, false) => ui.weak(word),
                };
                ui.label(format!("{:.2}", run.lph));
                ui.label(format!("{:.2}", run.given_l));
                ui.label(run.starts.to_string());
                ui.end_row();
            }
        });
    if let Some(days) = s.tank_days() {
        ui.label(format!("The tank lasts {days:.1} days at this delivery"));
    }
    if let Some(why) = too_low(b) {
        ui.colored_label(pal.warning, format!("Too little is left: {why}"));
    }
    if s.dose_mg_l > 1.5 * spec.dose_mg_l {
        ui.colored_label(
            pal.warning,
            "More than one and a half times the wanted dose: the pumps do not follow the flow, or several flow-following pumps run together",
        );
    }
    if s.flow_m3h <= 0.0 && s.pumps.iter().any(|p| p.lph > 0.0) {
        ui.colored_label(
            pal.error,
            "The pumps dose into standing water: the chemical piles up at the inlet",
        );
    }
    ui.weak("Estimate: mixed cells, demand and decay as you gave them");
}
