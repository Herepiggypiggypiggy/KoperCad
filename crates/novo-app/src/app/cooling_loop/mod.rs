//! Cooling water (`sim.cooling`, Simulate > Site > Cooling water: temperature): the warm basin and the
//! cooling tower of a cooling water station in the live view. The machines warm the basin, the pumps
//! whose motors run in the drawing lift its water over the tower, and the temperature works the
//! temperature switches of the drawing (engine `novo_examples::pumping::cooling`).
//!
//! The project property `process.cooling` holds the sizes, a switch carries `process.cooling_watch` and a
//! pump motor `process.pump`. The pump station configurator writes them.

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::cooling::{
    COOLING_KEY, Cooling, CoolingSpec, DRY_SHARE, WATCH_KEY, Watch,
};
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

/// The station of the open project, bound to its devices.
pub(crate) struct Bound {
    station: Cooling,
    pumps: Vec<Pump>,
    switches: Vec<(Watch, Sensor)>,
    /// The sensors inside the pumps, when the station has them.
    watches: Vec<(PumpWatch, Sensor)>,
    trend: Trend,
    faults: Faults,
}

/// The window and what it runs.
pub(crate) type CoolingLoop = ProcessWindow<Bound>;

impl Bound {
    /// The Faults fold and what it can break here.
    fn breakable(&mut self) -> (&mut Faults, Plant<'_>) {
        let plant = Plant {
            pumps: &self.pumps,
            monitored: !self.watches.is_empty(),
            runs: &mut self.station.pumps,
            switches: self
                .switches
                .iter()
                .map(|(w, s)| (*w as usize, format!("{} {}", short(&s.tag), watch_word(*w))))
                .collect(),
            stuck: &mut self.station.stuck,
            silent: [(Watch::Basin as usize, true), (Watch::High as usize, false)],
            hangs: ["Stays closed", "Stays open"],
        };
        (&mut self.faults, plant)
    }

    /// Flow and head of the running pumps together; `None` when none delivers.
    pub(super) fn working_point(&self) -> Option<(f64, f64)> {
        let flow = self.station.flow_m3h();
        (flow > 0.0).then_some((flow, self.station.head_m))
    }
}

impl Process for Bound {
    const KEY: &'static str = COOLING_KEY;
    const WORDS: Words = Words {
        title: "Cooling water",
        id: "cooling_loop",
        help: "The machines warm the water of the basin. The pumps whose motors run in the live view \
lift it over the cooling tower, and the temperature of the basin works the temperature switches of the \
drawing. A tower cannot cool water below the wet bulb temperature of the air. The basin is one mixed body \
of water, the tower follows a planning rule for its packing and the pump curve is a planning curve unless \
you gave the points of a data sheet: an estimate, not a measurement.",
        missing: "This project has no cooling water station. Make a pump station that cools water over a \
tower with the Process and pumping kit: it brings its basin and tower along.",
        what: "water",
        runs: "Water runs",
        fast: Some(("cooling.time", "10×")),
        size: [440.0, 600.0],
    };

    fn bind(scope: &Scope, spec: &str) -> Result<Bound, String> {
        let spec =
            CoolingSpec::parse(spec).map_err(|e| format!("The station cannot be read: {e}"))?;
        let pumps = process_sim::pumps(scope, "cooling");
        if pumps.is_empty() {
            return Err("No motor of this project pumps water over the tower.".into());
        }
        Ok(Bound {
            station: Cooling::new(spec, pumps.len()),
            pumps,
            switches: process_sim::sensors(scope, WATCH_KEY, Watch::parse),
            watches: process_sim::sensors(scope, PUMP_WATCH_KEY, PumpWatch::parse),
            trend: Trend::default(),
            faults: Faults::default(),
        })
    }

    fn carry_on(&mut self, old: Bound) {
        if self.station.spec == old.station.spec && self.pumps.len() == old.pumps.len() {
            self.station = old.station;
            self.trend = old.trend;
            self.faults = old.faults;
        }
    }

    fn restart(&mut self) {
        self.station = self.station.at_rest();
        self.trend.clear();
    }

    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) {
        let motors = live.motor_states(project);
        let speeds: Vec<f64> = self.pumps.iter_mut().map(|p| p.speed(&motors)).collect();
        self.station.step(dt, &speeds);
        self.faults
            .load_motors(live, &self.pumps, &self.station.pumps);
        for (watch, sensor) in &self.switches {
            sensor.hold(live, self.station.holds(*watch));
        }
        for (watch, sensor) in &self.watches {
            sensor.hold(live, watch.reports(&self.station.pumps));
        }
        self.trend.push(self.station.time_s, self.station.temp_c);
    }

    fn values(&self) -> Vec<(&'static str, &'static str, f64)> {
        vec![("water temperature", "°C", self.station.temp_c)]
    }

    fn picture(&self, ui: &mut egui::Ui) {
        picture(ui, self);
    }

    fn controls(&mut self, ui: &mut egui::Ui, marks: &mut Marks) {
        let s = &mut self.station;
        let most = (1.5 * s.spec.load_kw / 10.0).ceil() * 10.0;
        let air = (s.spec.wet_bulb_c - 15.0).max(-10.0)..=s.spec.wet_bulb_c + 10.0;
        for (label, value, range, unit) in [
            ("Heat", &mut s.load_kw, 0.0..=most, "kW"),
            ("Wet bulb outside", &mut s.wet_bulb_c, air, "°C"),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.label(label);
                ui.spacing_mut().slider_width = 120.0;
                ui.add(egui::Slider::new(value, range.clone()).show_value(false));
                ui.add(NumberField::new(value).range(range).unit(unit));
            });
        }
        ui.horizontal_wrapped(|ui| {
            let fan = ui
                .checkbox(&mut s.fan, "Tower fan")
                .on_hover_text("Without its fan a tower keeps about a tenth of its draught");
            marks.push(("cooling.fan", fan, "Tower fan"));
            ui.checkbox(&mut s.make_up, "Make-up water")
                .on_hover_text("Replaces the water that evaporates in the tower");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Strainer clogged");
            ui.spacing_mut().slider_width = 120.0;
            let mut percent = s.dirt * 100.0;
            ui.add(egui::Slider::new(&mut percent, 0.0..=95.0).suffix(" %"));
            s.dirt = percent / 100.0;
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
    /// `sim.cooling`: opens the window with the water running, and the live view with it.
    pub(in crate::app) fn toggle_cooling_loop(&mut self) {
        self.toggle_process(|w| &mut w.cooling_loop);
    }

    pub(in crate::app) fn cooling_loop_window(&mut self, ctx: &egui::Context) {
        self.process_window(ctx, |w| &mut w.cooling_loop);
    }
}

/// What a switch does in the drawing, in a word.
fn watch_word(watch: Watch) -> &'static str {
    match watch {
        Watch::Basin => "dry",
        Watch::Start => "start",
        Watch::Stop => "stop",
        Watch::High => "high",
    }
}

/// The tower over its basin, and the temperature over time beside it with the set points.
fn picture(ui: &mut egui::Ui, b: &Bound) {
    let size = egui::vec2(ui.available_width().max(280.0), 200.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pal = crate::theme::ui_palette();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let (s, spec) = (&b.station, &b.station.spec);
    let area = rect.shrink2(egui::vec2(10.0, 12.0));
    let plant = egui::Rect::from_min_max(
        area.min,
        egui::pos2(area.left() + area.width() * 0.28, area.bottom()),
    );
    // The words of the set points stand right of the line, where it never comes.
    let plot = egui::Rect::from_min_max(
        egui::pos2(plant.right() + 14.0, area.top()),
        egui::pos2(area.right() - 92.0, area.bottom() - 8.0),
    );
    tower(&p, plant, s, pal, &font);

    // From the wet bulb to a little above the alarm; what is higher is drawn at the top.
    let low = spec.wet_bulb_c.min(s.wet_bulb_c) - 1.0;
    let top = spec.high_c + (spec.high_c - spec.stop_c);
    let y =
        |c: f64| plot.bottom() - (((c - low) / (top - low)).clamp(0.0, 1.0)) as f32 * plot.height();
    p.hline(
        plot.x_range(),
        y(s.wet_bulb_c),
        egui::Stroke::new(1.0, pal.info),
    );
    p.text(
        egui::pos2(plot.right() + 6.0, y(s.wet_bulb_c)),
        egui::Align2::LEFT_CENTER,
        format!("wet bulb {:.0}", s.wet_bulb_c),
        font.clone(),
        pal.info,
    );
    for (watch, c) in [
        (Watch::High, spec.high_c),
        (Watch::Start, spec.start_c),
        (Watch::Stop, spec.stop_c),
    ] {
        let tag = b
            .switches
            .iter()
            .find(|(w, _)| *w == watch)
            .map_or("", |(_, s)| short(&s.tag));
        p.hline(
            plot.x_range(),
            y(c),
            egui::Stroke::new(1.0, pal.border_subtle),
        );
        let ink = match (s.holds(watch), watch) {
            (true, Watch::High) => pal.error,
            (true, _) => pal.success,
            (false, _) => pal.text_secondary,
        };
        p.text(
            egui::pos2(plot.right() + 6.0, y(c)),
            egui::Align2::LEFT_CENTER,
            format!("{tag} {} {c:.0}", watch_word(watch)),
            font.clone(),
            ink,
        );
    }
    p.add(b.trend.line((s.time_s, s.temp_c), plot, y));
    p.text(
        egui::pos2(plot.right(), rect.bottom() - 1.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
    response.on_hover_text(format!(
        "Basin of {:.1} m³, {:.0} % full. The dry-run float opens below {:.0} %.",
        spec.basin_m3,
        s.filled() * 100.0,
        DRY_SHARE * 100.0
    ));
}

/// The tower with its fan and its rain, and the basin below it.
fn tower(
    p: &egui::Painter,
    plant: egui::Rect,
    s: &Cooling,
    pal: &novo_theme::Palette,
    font: &egui::FontId,
) {
    let basin = egui::Rect::from_min_max(
        egui::pos2(plant.left(), plant.bottom() - plant.height() * 0.36),
        plant.max,
    );
    let (cx, half) = (plant.center().x, plant.width() * 0.5);
    let (head, foot) = (plant.top() + 16.0, basin.top() - 14.0);
    let line = egui::Stroke::new(2.0, pal.border_strong);
    // The shell narrows to the fan.
    for side in [-1.0f32, 1.0] {
        p.line_segment(
            [
                egui::pos2(cx + side * half * 0.5, head),
                egui::pos2(cx + side * half * 0.85, foot),
            ],
            line,
        );
    }
    let ink = if s.fan { pal.success } else { pal.error };
    p.hline(
        (cx - half * 0.42)..=(cx + half * 0.42),
        plant.top() + 8.0,
        egui::Stroke::new(3.0, ink),
    );
    p.circle_filled(egui::pos2(cx, plant.top() + 8.0), 3.0, ink);
    let share = (s.flow_m3h() / s.spec.design_flow_m3h).clamp(0.0, 1.0);
    if share > 0.01 {
        let drops = 3 + (share * 6.0) as usize;
        for i in 0..drops {
            let at = (i as f32 + 0.5) / drops as f32 * 2.0 - 1.0;
            p.line_segment(
                [
                    egui::pos2(cx + at * half * 0.45, head + 12.0),
                    egui::pos2(cx + at * half * 0.72, foot + 10.0),
                ],
                egui::Stroke::new(1.5, pal.info.gamma_multiply(0.7)),
            );
        }
        p.text(
            egui::pos2(cx, 0.5 * (head + foot)),
            egui::Align2::CENTER_CENTER,
            format!("{:.0} kW", s.cooled_kw),
            font.clone(),
            pal.text_strong,
        );
    }
    p.rect_filled(basin, 0.0, pal.raised);
    let full = s.filled().clamp(0.0, 1.0) as f32;
    // The colour goes from cool to warm between the set points.
    let warm = ((s.temp_c - s.spec.stop_c) / (s.spec.high_c - s.spec.stop_c)).clamp(0.0, 1.0);
    let water = pal.info.lerp_to_gamma(pal.error, warm as f32);
    p.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(basin.left(), basin.bottom() - full * (basin.height() - 4.0)),
            basin.max,
        ),
        0.0,
        water.gamma_multiply(0.45),
    );
    p.rect_stroke(basin, 0.0, line, egui::StrokeKind::Inside);
    p.text(
        basin.center(),
        egui::Align2::CENTER_CENTER,
        format!("{:.1} °C", s.temp_c),
        egui::FontId::proportional(tokens::FONT_BODY),
        pal.text_strong,
    );
}

/// Why the water is above the alarm temperature, in words; `None` when it is not.
fn too_warm(b: &Bound) -> Option<&'static str> {
    let (s, spec) = (&b.station, &b.station.spec);
    if s.temp_c < spec.high_c || s.time_s <= 0.0 {
        return None;
    }
    let flow = s.flow_m3h();
    let fed = b.pumps.iter().any(|p| p.is_fed());
    Some(if !s.holds(Watch::Basin) {
        "the basin is too low, so the dry-run float stops the pumps"
    } else if !fed {
        "no pump runs: switch the pumps to automatic in the drawing, and press Reset and Start"
    } else if !s.fan {
        "the tower fan stands still"
    } else if s.wet_bulb_c > spec.wet_bulb_c + 0.5 {
        "the air is damper and warmer than the tower was sized for"
    } else if s.load_kw > spec.load_kw {
        "more heat comes in than the station was sized for"
    } else if flow < 0.8 * spec.design_flow_m3h && s.dirt > 0.3 {
        "the clogged strainer lets too little water through"
    } else {
        "the running pumps still work it down, or give too little"
    })
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let s = &b.station;
    let (flow, spec) = (s.flow_m3h(), &s.spec);
    ui.label(if flow > 0.0 {
        format!(
            "Tower takes {:.0} kW · water back at {:.1} °C · after {} min",
            s.cooled_kw,
            s.back_c,
            (s.time_s / 60.0).floor()
        )
    } else {
        format!(
            "No water over the tower · after {} min",
            (s.time_s / 60.0).floor()
        )
    });
    ui.label(format!(
        "Basin {:.0} % full · {:.2} m³ evaporated",
        s.filled() * 100.0,
        s.evaporated_m3
    ));
    process_sim::pump_table(
        ui,
        "cooling_loop_pumps",
        &b.pumps,
        &s.pumps,
        s.head_m,
        s.time_s,
        s.filled() <= 0.1,
    );
    if let Some(why) = too_warm(b) {
        ui.colored_label(pal.warning, format!("The water is too warm: {why}"));
    }
    if s.filled() < 0.6 && !s.make_up {
        ui.colored_label(
            pal.warning,
            "The basin runs empty: evaporated water is not replaced",
        );
    }
    let (starts, sized) = (s.starts_last_hour(), spec.starts_per_hour);
    if starts as f64 > 1.5 * sized * spec.design_flow_m3h / spec.pump_flow_m3h {
        ui.colored_label(
            pal.error,
            format!("{starts} starts in the last hour, sized for {sized:.0} a pump"),
        );
    }
    ui.weak("Estimate: planning pump curve and tower, one mixed basin");
}
