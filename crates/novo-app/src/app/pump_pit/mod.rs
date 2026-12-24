//! Pump pit (`sim.pit`, Simulate > Pump pit: water level): the water of a pump station in the live
//! view. The pumps whose motors run in the drawing empty the pit, and the water lifts and drops the
//! float switches of the drawing, so the drawn control runs by itself (engine
//! `novo_examples::pumping::pit`).
//!
//! The project says what belongs to the pit: the property `process.pit` holds its sizes, a float
//! carries `process.float` and a pump motor `process.pump`. The pump station configurator writes them.

use eframe::egui;
use novo_core::{Project, SymbolId};
use novo_examples::pumping::pit::{FLOAT_KEY, Float, PIT_KEY, PUMP_KEY, Pit, PitSpec};
use novo_sim::MotorRun;
use novo_theme::kit::NumberField;
use novo_theme::tokens;

use super::live::LiveView;
use super::process_sim::{self, Sensor, TREND_MIN, Trend, motor_word, short, speed, text};
use super::process_window::{Marks, Process, ProcessWindow, Scope, Words};
use super::state::NovoApp;

#[cfg(test)]
mod tests;

struct Pump {
    motor: SymbolId,
    tag: String,
    run: Option<MotorRun>,
}

/// The pit of the open project, bound to its devices.
pub(crate) struct Bound {
    pit: Pit,
    pumps: Vec<Pump>,
    floats: Vec<(Float, Sensor)>,
    trend: Trend,
}

/// The window and what it runs.
pub(crate) type PumpPit = ProcessWindow<Bound>;

impl Process for Bound {
    const KEY: &'static str = PIT_KEY;
    const WORDS: Words = Words {
        title: "Pump pit",
        id: "pump_pit",
        help: "The pumps whose motors run in the live view empty the pit, and the water works \
the float switches of the drawing. The pump curve is a planning curve through the design point, the \
pit's shape is a planning value, and motors reach full speed at once: an estimate, not a measurement.",
        missing: "This project has no pump pit. Make a pump station with float switches with the \
Process and pumping kit: it brings the pit along.",
        what: "water",
        runs: "Water runs",
        ten: None,
        size: [420.0, 540.0],
    };

    fn bind(scope: &Scope, spec: &str) -> Result<Bound, String> {
        let spec = PitSpec::parse(spec).map_err(|e| format!("The pit cannot be read: {e}"))?;
        let project = scope.project;
        let mut pumps = Vec::new();
        for device in scope.devices() {
            if text(&device.properties, PUMP_KEY).is_some()
                && let Some(motor) = project
                    .symbols_of_device(device.id)
                    .iter()
                    .find(|s| novo_sim::is_motor(s))
            {
                pumps.push(Pump {
                    motor: motor.id,
                    tag: device.tag.to_string(),
                    run: None,
                });
            }
        }
        if pumps.is_empty() {
            return Err("No motor of this project pumps out of the pit.".into());
        }
        pumps.sort_by(|a, b| a.tag.cmp(&b.tag));
        Ok(Bound {
            pit: Pit::new(spec, pumps.len()),
            pumps,
            floats: process_sim::sensors(scope, FLOAT_KEY, Float::parse),
            trend: Trend::default(),
        })
    }

    fn carry_on(&mut self, old: Bound) {
        if self.pit.spec == old.pit.spec && self.pumps.len() == old.pumps.len() {
            self.pit = old.pit;
            self.trend = old.trend;
        }
    }

    fn restart(&mut self) {
        let inflow = self.pit.inflow_m3h;
        self.pit = Pit::new(self.pit.spec.clone(), self.pumps.len());
        self.pit.inflow_m3h = inflow;
        self.trend.clear();
    }

    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) {
        let motors = live.motor_states(project);
        let mut speeds = Vec::with_capacity(self.pumps.len());
        for pump in &mut self.pumps {
            pump.run = motors.get(&pump.motor).copied();
            speeds.push(speed(pump.run));
        }
        self.pit.step(dt, &speeds);
        for (float, sensor) in &self.floats {
            sensor.hold(live, self.pit.is_up(*float));
        }
        self.trend.push(self.pit.time_s, self.pit.level_m);
    }

    fn picture(&self, ui: &mut egui::Ui) {
        picture(ui, self);
    }

    fn controls(&mut self, ui: &mut egui::Ui, _marks: &mut Marks) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Inflow");
            let most = most_inflow(self);
            ui.spacing_mut().slider_width = 120.0;
            ui.add(egui::Slider::new(&mut self.pit.inflow_m3h, 0.0..=most).show_value(false));
            ui.add(
                NumberField::new(&mut self.pit.inflow_m3h)
                    .range(0.0..=most)
                    .unit("m³/h"),
            );
        });
    }

    fn results(&self, ui: &mut egui::Ui) {
        results(ui, self);
    }
}

impl NovoApp {
    /// `sim.pit`: opens the window with the water running, and the live view with it.
    pub(in crate::app) fn toggle_pump_pit(&mut self) {
        self.toggle_process(|w| &mut w.pump_pit);
    }

    pub(in crate::app) fn pump_pit_window(&mut self, ctx: &egui::Context) {
        self.process_window(ctx, |w| &mut w.pump_pit);
    }
}

/// The slider ends a third above what all pumps deliver by design, so the pit can overflow.
fn most_inflow(b: &Bound) -> f64 {
    let all = b.pit.spec.pump_flow_m3h * b.pumps.len() as f64 * 4.0 / 3.0;
    (all / 5.0).ceil() * 5.0
}

/// The pit in section with its water and floats, and the level over time beside it.
fn picture(ui: &mut egui::Ui, b: &Bound) {
    let size = egui::vec2(ui.available_width().max(260.0), 180.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pal = crate::theme::ui_palette();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let spec = &b.pit.spec;
    let area = rect.shrink2(egui::vec2(10.0, 14.0));
    let y = |level: f64| area.bottom() - (level / spec.height_m) as f32 * area.height();
    let tank = egui::Rect::from_min_max(
        area.min,
        egui::pos2(area.left() + area.width() * 0.34, area.bottom()),
    );
    let plot = egui::Rect::from_min_max(egui::pos2(tank.right() + 74.0, area.top()), area.max);
    let water = egui::Rect::from_min_max(egui::pos2(tank.left(), y(b.pit.level_m)), tank.max);
    p.rect_filled(water, 0.0, pal.info.gamma_multiply(0.45));
    p.line_segment(
        [water.left_top(), water.right_top()],
        egui::Stroke::new(2.0, pal.info),
    );
    let wall = egui::Stroke::new(2.0, pal.border_strong);
    p.line_segment([tank.left_top(), tank.left_bottom()], wall);
    p.line_segment([tank.left_bottom(), tank.right_bottom()], wall);
    p.line_segment([tank.right_bottom(), tank.right_top()], wall);
    for (float, sensor) in &b.floats {
        let at = y(spec.level_of(*float));
        let up = b.pit.is_up(*float);
        let ink = if up { pal.success } else { pal.text_secondary };
        p.line_segment(
            [egui::pos2(tank.right(), at), egui::pos2(plot.right(), at)],
            egui::Stroke::new(1.0, pal.border_subtle),
        );
        p.circle(
            egui::pos2(tank.right() - 9.0, at),
            4.0,
            if up { ink } else { pal.sunken },
            egui::Stroke::new(1.5, ink),
        );
        p.text(
            egui::pos2(tank.right() + 5.0, at),
            egui::Align2::LEFT_CENTER,
            format!("{} {}", short(&sensor.tag), float.key()),
            font.clone(),
            ink,
        );
    }
    p.add(b.trend.line((b.pit.time_s, b.pit.level_m), plot, y));
    p.text(
        egui::pos2(tank.left() + 6.0, tank.bottom() - 4.0),
        egui::Align2::LEFT_BOTTOM,
        format!("{:.2} m", b.pit.level_m),
        egui::FontId::proportional(tokens::FONT_BODY),
        pal.text_strong,
    );
    p.text(
        egui::pos2(plot.right(), rect.bottom() - 1.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
    response.on_hover_text(format!(
        "Water {:.2} m of {:.2} m, {:.2} m² of surface",
        b.pit.level_m, spec.height_m, spec.area_m2
    ));
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let pit = &b.pit;
    ui.label(format!(
        "Level {:.2} m · in {:.1} m³/h · out {:.1} m³/h · after {} min",
        pit.level_m,
        pit.inflow_m3h,
        pit.outflow_m3h(),
        (pit.time_s / 60.0).floor()
    ));
    if pit.overflow_m3 > 0.001 {
        ui.colored_label(
            pal.error,
            format!("The pit ran over: {:.2} m³ lost", pit.overflow_m3),
        );
    }
    egui::Grid::new("pump_pit_pumps")
        .striped(true)
        .num_columns(6)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for head in ["Pump", "", "m³/h", "Head m", "Starts/h", "kWh"] {
                ui.weak(head);
            }
            ui.end_row();
            for (i, pump) in b.pumps.iter().enumerate() {
                let run = &pit.pumps[i];
                let dry = run.speed > 0.0 && pit.level_m <= pit.spec.inlet_m;
                ui.label(short(&pump.tag)).on_hover_text(&pump.tag);
                match motor_word(pump.run) {
                    ("runs", _) if dry => ui.colored_label(pal.error, "runs dry"),
                    ("runs", _) => ui.colored_label(pal.success, "runs"),
                    (word, true) => ui.colored_label(pal.error, word),
                    (word, false) => ui.weak(word),
                };
                ui.label(format!("{:.1}", run.flow_m3h));
                ui.label(if run.flow_m3h > 0.0 {
                    format!("{:.1}", pit.head_m)
                } else {
                    "0.0".into()
                });
                ui.label(pit.starts_last_hour(i).to_string())
                    .on_hover_text(format!(
                        "{} starts and {:.2} running hours since the water started",
                        run.starts.len(),
                        run.hours
                    ));
                ui.label(format!("{:.2}", run.shaft_kwh))
                    .on_hover_text("Energy at the pump shaft, without the losses of the motor");
                ui.end_row();
            }
        });
    if pit.is_up(Float::Start) && pit.pumps.iter().all(|p| p.speed <= 0.0) {
        ui.label(
            "The water is above the start float and no pump runs: switch the pumps to automatic in \
the drawing.",
        );
    }
    ui.weak("Estimate: planning pump curve and pit shape");
}
