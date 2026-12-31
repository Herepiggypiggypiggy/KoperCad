//! Pump pit (`sim.pit`, Simulate > Pump pit: water level): the water of a pump station in the live
//! view. The pumps whose motors run in the drawing empty the pit, and the water lifts and drops the
//! float switches of the drawing, so the drawn control runs by itself (engine
//! `novo_examples::pumping::pit`).
//!
//! The project says what belongs to the pit: the property `process.pit` holds its sizes, a float
//! carries `process.float` and a pump motor `process.pump`. The pump station configurator writes them.

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::pit::{
    FLOAT_KEY, Float, PIT_KEY, PUMP_WATCH_KEY, Pit, PitSpec, PumpWatch,
};
use novo_theme::kit::NumberField;
use novo_theme::tokens;

use super::live::LiveView;
use super::process_faults::{Faults, Plant};
use super::process_sim::{self, Pump, Sensor, TREND_MIN, Trend, short};
use super::process_window::{Marks, Process, ProcessWindow, Scope, Words};
use super::state::NovoApp;

#[cfg(test)]
mod tests;

/// The pit of the open project, bound to its devices.
pub(crate) struct Bound {
    pit: Pit,
    pumps: Vec<Pump>,
    floats: Vec<(Float, Sensor)>,
    /// The sensors inside the pumps, when the station has them.
    watches: Vec<(PumpWatch, Sensor)>,
    trend: Trend,
    faults: Faults,
}

/// The window and what it runs.
pub(crate) type PumpPit = ProcessWindow<Bound>;

impl Bound {
    /// The Faults fold and what it can break here.
    fn breakable(&mut self) -> (&mut Faults, Plant<'_>) {
        let plant = Plant {
            pumps: &self.pumps,
            monitored: !self.watches.is_empty(),
            runs: &mut self.pit.pumps,
            switches: self
                .floats
                .iter()
                .map(|(w, s)| (*w as usize, format!("{} {}", short(&s.tag), w.key())))
                .collect(),
            stuck: &mut self.pit.stuck,
            silent: [(Float::Dry as usize, true), (Float::High as usize, false)],
            hangs: ["Hangs up", "Hangs down"],
        };
        (&mut self.faults, plant)
    }

    /// Flow and head of the running pumps together; `None` when none delivers.
    pub(super) fn working_point(&self) -> Option<(f64, f64)> {
        let flow = self.pit.outflow_m3h();
        (flow > 0.0).then_some((flow, self.pit.head_m))
    }
}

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
        fast: Some(("pump_pit.time", "10×")),
        size: [420.0, 540.0],
    };

    fn bind(scope: &Scope, spec: &str) -> Result<Bound, String> {
        let spec = PitSpec::parse(spec).map_err(|e| format!("The pit cannot be read: {e}"))?;
        let pumps = process_sim::pumps(scope, "pit");
        if pumps.is_empty() {
            return Err("No motor of this project pumps out of the pit.".into());
        }
        Ok(Bound {
            pit: Pit::new(spec, pumps.len()),
            pumps,
            floats: process_sim::sensors(scope, FLOAT_KEY, Float::parse),
            watches: process_sim::sensors(scope, PUMP_WATCH_KEY, PumpWatch::parse),
            trend: Trend::default(),
            faults: Faults::default(),
        })
    }

    fn carry_on(&mut self, old: Bound) {
        if self.pit.spec == old.pit.spec && self.pumps.len() == old.pumps.len() {
            self.pit = old.pit;
            self.trend = old.trend;
            self.faults = old.faults;
        }
    }

    fn restart(&mut self) {
        self.pit = self.pit.at_rest();
        self.trend.clear();
    }

    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) {
        let motors = live.motor_states(project);
        let speeds: Vec<f64> = self.pumps.iter_mut().map(|p| p.speed(&motors)).collect();
        self.pit.step(dt, &speeds);
        self.faults.load_motors(live, &self.pumps, &self.pit.pumps);
        for (float, sensor) in &self.floats {
            sensor.hold(live, self.pit.is_up(*float));
        }
        for (watch, sensor) in &self.watches {
            sensor.hold(live, watch.reports(&self.pit.pumps));
        }
        self.trend.push(self.pit.time_s, self.pit.level_m);
    }

    fn values(&self) -> Vec<(&'static str, &'static str, f64)> {
        vec![("water level", "m", self.pit.level_m)]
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

    fn faults(&mut self, ui: &mut egui::Ui) {
        let (faults, mut plant) = self.breakable();
        faults.show(ui, Self::WORDS.id, &mut plant);
    }

    fn stopped(&mut self, live: &mut LiveView) {
        self.faults.unload_motors(live);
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
    let dry = pit.level_m <= pit.spec.inlet_m;
    process_sim::pump_table(
        ui,
        "pump_pit_pumps",
        &b.pumps,
        &pit.pumps,
        pit.head_m,
        pit.time_s,
        dry,
    );
    if pit.is_up(Float::Start) && !b.pumps.iter().any(|p| p.is_fed()) {
        ui.label(
            "The water is above the start float and no pump runs: switch the pumps to automatic in \
the drawing, and press Reset and Start.",
        );
    }
    ui.weak("Estimate: planning pump curve and pit shape");
}
