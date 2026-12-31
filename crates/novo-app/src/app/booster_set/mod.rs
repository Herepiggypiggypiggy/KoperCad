//! Booster set (`sim.booster`, Simulate > Site > Booster set: pressure): the water net of a booster set
//! in the live view. The pumps whose motors run in the drawing fill the membrane vessel, the taps
//! empty it, and the pressure works the pressure switches of the drawing (engine
//! `novo_examples::pumping::booster`).
//!
//! The project property `process.booster` holds the sizes, a pressure switch carries
//! `process.booster_watch` and a pump motor `process.pump`. The pump station configurator writes them.

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::booster::{BOOSTER_KEY, Booster, BoosterSpec, WATCH_KEY, Watch};
use novo_examples::pumping::pit::{PUMP_WATCH_KEY, PumpWatch};
use novo_theme::kit::NumberField;
use novo_theme::tokens;

use super::live::LiveView;
use super::process_faults::{Faults, Plant};
use super::process_sim::{self, Pump, Sensor, TREND_MIN, Trend, short};
use super::process_window::{Marks, Process, ProcessWindow, Scope, Words};
use super::state::NovoApp;

#[cfg(test)]
mod tests;

/// The set of the open project, bound to its devices.
pub(crate) struct Bound {
    set: Booster,
    pumps: Vec<Pump>,
    switches: Vec<(Watch, Sensor)>,
    /// The sensors inside the pumps, when the station has them.
    watches: Vec<(PumpWatch, Sensor)>,
    trend: Trend,
    faults: Faults,
}

/// The window and what it runs.
pub(crate) type BoosterSet = ProcessWindow<Bound>;

impl Bound {
    /// The Faults fold and what it can break here.
    fn breakable(&mut self) -> (&mut Faults, Plant<'_>) {
        let plant = Plant {
            pumps: &self.pumps,
            monitored: !self.watches.is_empty(),
            runs: &mut self.set.pumps,
            switches: self
                .switches
                .iter()
                .map(|(w, s)| (*w as usize, format!("{} {}", short(&s.tag), watch_word(*w))))
                .collect(),
            stuck: &mut self.set.stuck,
            silent: [(Watch::Inlet as usize, true), (Watch::Lag as usize, true)],
            hangs: ["Stays at pressure", "Stays without pressure"],
        };
        (&mut self.faults, plant)
    }

    /// Flow and head of the running pumps together; `None` when none delivers.
    pub(super) fn working_point(&self) -> Option<(f64, f64)> {
        let flow = self.set.inflow_m3h();
        (flow > 0.0).then_some((flow, self.set.head_m))
    }
}

impl Process for Bound {
    const KEY: &'static str = BOOSTER_KEY;
    const WORDS: Words = Words {
        title: "Booster set",
        id: "booster_set",
        help: "The pumps whose motors run in the live view fill the net and its membrane vessel, the \
taps empty them, and the pressure works the pressure switches of the drawing. The air in the vessel \
follows Boyle's law. The pump curve is a planning curve through the design point unless you gave the \
points of a data sheet, the taps are one opening, and motors reach full speed at once: an estimate, \
not a measurement.",
        missing: "This project has no booster set. Make a pump station with pressure control with the \
Process and pumping kit: it brings its vessel and set points along.",
        what: "water",
        runs: "Water runs",
        fast: Some(("booster.time", "10×")),
        size: [440.0, 580.0],
    };

    fn bind(scope: &Scope, spec: &str) -> Result<Bound, String> {
        let spec = BoosterSpec::parse(spec).map_err(|e| format!("The set cannot be read: {e}"))?;
        let pumps = process_sim::pumps(scope, "booster");
        if pumps.is_empty() {
            return Err("No motor of this project pumps into the net.".into());
        }
        Ok(Bound {
            set: Booster::new(spec, pumps.len()),
            pumps,
            switches: process_sim::sensors(scope, WATCH_KEY, Watch::parse),
            watches: process_sim::sensors(scope, PUMP_WATCH_KEY, PumpWatch::parse),
            trend: Trend::default(),
            faults: Faults::default(),
        })
    }

    fn carry_on(&mut self, old: Bound) {
        if self.set.spec == old.set.spec && self.pumps.len() == old.pumps.len() {
            self.set = old.set;
            self.trend = old.trend;
            self.faults = old.faults;
        }
    }

    fn restart(&mut self) {
        self.set = self.set.at_rest();
        self.trend.clear();
    }

    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) {
        let motors = live.motor_states(project);
        let speeds: Vec<f64> = self.pumps.iter_mut().map(|p| p.speed(&motors)).collect();
        self.set.step(dt, &speeds);
        self.faults.load_motors(live, &self.pumps, &self.set.pumps);
        for (watch, sensor) in &self.switches {
            sensor.hold(live, self.set.holds(*watch));
        }
        for (watch, sensor) in &self.watches {
            sensor.hold(live, watch.reports(&self.set.pumps));
        }
        self.trend.push(self.set.time_s, self.set.pressure_bar);
    }

    fn values(&self) -> Vec<(&'static str, &'static str, f64)> {
        vec![("pressure", "bar", self.set.pressure_bar)]
    }

    fn picture(&self, ui: &mut egui::Ui) {
        picture(ui, self);
    }

    fn controls(&mut self, ui: &mut egui::Ui, marks: &mut Marks) {
        let most = most_demand(self);
        ui.horizontal_wrapped(|ui| {
            ui.label("Water used");
            ui.spacing_mut().slider_width = 120.0;
            ui.add(egui::Slider::new(&mut self.set.demand_m3h, 0.0..=most).show_value(false));
            ui.add(
                NumberField::new(&mut self.set.demand_m3h)
                    .range(0.0..=most)
                    .unit("m³/h"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            let inlet = ui.checkbox(&mut self.set.inlet_water, "Water at the inlet");
            marks.push(("booster.inlet", inlet, "Water at the inlet"));
            let mut air = !self.set.air_lost;
            let vessel = ui.checkbox(&mut air, "Air in the vessel").on_hover_text(
                "Without its air the vessel gives no water: the pumps start and stop all the time",
            );
            self.set.air_lost = !air;
            marks.push(("booster.air", vessel, "Air in the vessel"));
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
    /// `sim.booster`: opens the window with the water running, and the live view with it.
    pub(in crate::app) fn toggle_booster_set(&mut self) {
        self.toggle_process(|w| &mut w.booster_set);
    }

    pub(in crate::app) fn booster_set_window(&mut self, ctx: &egui::Context) {
        self.process_window(ctx, |w| &mut w.booster_set);
    }
}

/// What a switch does in the drawing, in a word.
fn watch_word(watch: Watch) -> &'static str {
    match watch {
        Watch::Inlet => "inlet",
        Watch::CutOut => "stop",
        Watch::CutIn => "start",
        Watch::Lag => "second pump",
    }
}

/// The slider ends a third above what all pumps deliver by design, so the pressure can fall away.
fn most_demand(b: &Bound) -> f64 {
    let all = b.set.spec.pump_flow_m3h * b.pumps.len() as f64 * 4.0 / 3.0;
    (all / 5.0).ceil() * 5.0
}

/// The vessel with its water and air, and the pressure over time beside it with the set points.
fn picture(ui: &mut egui::Ui, b: &Bound) {
    let size = egui::vec2(ui.available_width().max(280.0), 190.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pal = crate::theme::ui_palette();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let (set, spec) = (&b.set, &b.set.spec);
    let area = rect.shrink2(egui::vec2(10.0, 14.0));
    let vessel = egui::Rect::from_min_max(
        area.min,
        egui::pos2(area.left() + area.width() * 0.26, area.bottom()),
    );
    // The words of the set points stand right of the line, where it never comes.
    let plot = egui::Rect::from_min_max(
        egui::pos2(vessel.right() + 14.0, area.top()),
        egui::pos2(area.right() - 112.0, area.bottom()),
    );
    let inside = vessel.shrink(2.0);
    let filled = set.vessel_filled() as f32;
    let water = egui::Rect::from_min_max(
        egui::pos2(inside.left(), inside.bottom() - filled * inside.height()),
        inside.max,
    );
    let round = egui::CornerRadius::same(18);
    p.rect_filled(vessel, round, pal.raised);
    if filled > 0.0 {
        p.with_clip_rect(water)
            .rect_filled(inside, round, pal.info.gamma_multiply(0.45));
        if !set.air_lost {
            p.hline(
                water.x_range(),
                water.top(),
                egui::Stroke::new(2.0, pal.info),
            );
        }
    }
    p.rect_stroke(
        vessel,
        round,
        egui::Stroke::new(2.0, pal.border_strong),
        egui::StrokeKind::Inside,
    );
    let centre = |y: f32, anchor: egui::Align2, text: String, ink: egui::Color32| {
        p.text(
            egui::pos2(vessel.center().x, y),
            anchor,
            text,
            font.clone(),
            ink,
        );
    };
    if set.air_lost {
        centre(
            vessel.top() + 14.0,
            egui::Align2::CENTER_TOP,
            "No air".into(),
            pal.error,
        );
    } else {
        centre(
            vessel.top() + 14.0,
            egui::Align2::CENTER_TOP,
            "Air".into(),
            pal.text_secondary,
        );
    }
    p.text(
        egui::pos2(vessel.center().x, vessel.bottom() - 14.0),
        egui::Align2::CENTER_BOTTOM,
        format!("{:.1} bar", set.pressure_bar),
        egui::FontId::proportional(tokens::FONT_BODY),
        pal.text_strong,
    );

    // A third above the cut-out pressure fits; more is drawn at the top.
    let most = spec.cut_out_bar * 1.3;
    let y = |bar: f64| plot.bottom() - ((bar / most).clamp(0.0, 1.0)) as f32 * plot.height();
    for (watch, bar) in [
        (Watch::CutOut, spec.cut_out_bar),
        (Watch::CutIn, spec.cut_in_bar),
        (Watch::Lag, spec.lag_bar),
    ] {
        let tag = b
            .switches
            .iter()
            .find(|(w, _)| *w == watch)
            .map_or("", |(_, s)| short(&s.tag));
        let reached = set.holds(watch);
        p.hline(
            plot.left()..=area.right(),
            y(bar),
            egui::Stroke::new(1.0, pal.border_subtle),
        );
        // The lag pump's set point lies close under cut-in: its words go below its line.
        let (anchor, gap) = if watch == Watch::Lag {
            (egui::Align2::LEFT_TOP, 1.0)
        } else {
            (egui::Align2::LEFT_BOTTOM, -1.0)
        };
        let word = watch_word(watch);
        p.text(
            egui::pos2(plot.right() + 6.0, y(bar) + gap),
            anchor,
            format!("{tag} {word} {bar:.1}"),
            font.clone(),
            if reached {
                pal.success
            } else {
                pal.text_secondary
            },
        );
    }
    if let Some(bar) = spec.setpoint_bar {
        p.hline(plot.x_range(), y(bar), egui::Stroke::new(1.0, pal.info));
        p.text(
            egui::pos2(plot.right(), y(bar) - 1.0),
            egui::Align2::RIGHT_BOTTOM,
            format!("drives {bar:.1}"),
            font.clone(),
            pal.info,
        );
    }
    p.add(b.trend.line((set.time_s, set.pressure_bar), plot, y));
    p.text(
        egui::pos2(area.right(), rect.bottom() - 1.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
    response.on_hover_text(format!(
        "Membrane vessel {:.2} m³, air at {:.1} bar without water, {:.0} % water now",
        spec.vessel_m3,
        spec.precharge_bar,
        set.vessel_filled() * 100.0
    ));
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let set = &b.set;
    if let Some(bar) = set.spec.setpoint_bar {
        ui.label(if !b.pumps.iter().any(|p| p.is_fed()) {
            format!("The drives hold {bar:.1} bar when a pump runs")
        } else if set.filling {
            "Hardly any water is used: the drives fill the vessel and stop".into()
        } else {
            format!(
                "The drives hold {bar:.1} bar at {:.0} % speed",
                set.drive_speed * 100.0
            )
        });
    }
    ui.label(format!(
        "Used {:.1} m³/h · pumped {:.1} m³/h · after {} min",
        set.taken_m3h,
        set.inflow_m3h(),
        (set.time_s / 60.0).floor()
    ));
    let kwh: f64 = set.pumps.iter().map(|p| p.shaft_kwh).sum();
    if set.delivered_m3 > 0.05 {
        ui.label(format!(
            "{:.1} m³ delivered · {:.3} kWh/m³ at the shaft",
            set.delivered_m3,
            kwh / set.delivered_m3
        ));
    }
    process_sim::pump_table(
        ui,
        "booster_set_pumps",
        &b.pumps,
        &set.pumps,
        set.head_m,
        set.time_s,
        !set.inlet_water,
    );
    if set.pressure_bar < set.spec.lag_bar && set.demand_m3h > 0.0 && set.time_s > 0.0 {
        let runs = b.pumps.iter().any(|p| p.is_fed());
        let why = if !set.inlet_water {
            "no water at the inlet"
        } else if !runs {
            "no pump runs: switch the pumps to automatic in the drawing, and press Reset and Start"
        } else {
            "more water is used than the running pumps give, or the net still fills"
        };
        ui.colored_label(pal.warning, format!("The pressure is too low: {why}"));
    }
    // The whole set shares the vessel, so its starts together count against what it was sized for.
    let (starts, sized) = (set.starts_last_hour(), set.spec.starts_per_hour);
    if starts as f64 > 1.5 * sized {
        ui.colored_label(
            pal.error,
            format!(
                "{starts} starts in the last hour, sized for {sized:.0}: {}",
                if set.air_lost {
                    "the vessel has no air"
                } else {
                    "the vessel is too small for this use"
                }
            ),
        );
    }
    ui.weak("Estimate: planning pump curve, one tap for the whole net");
}
