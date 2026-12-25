//! Air unit (`sim.air_unit`, Simulate > Site > Air unit): the air of an air handling unit in the
//! live view. The actuators, fans and heater stages that have voltage in the drawing move the
//! dampers, the air and the heat, and the air works the end switches, pressure switches and
//! thermostats of the drawing (engine `novo_examples::pumping::air_unit`).
//!
//! The project says what belongs to the unit: the property `process.air` holds its sizes, a switch
//! carries `process.air_watch` and a motor, actuator, valve or heater `process.air_drive`. The
//! ventilation unit configurator writes them.

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::air_unit::{
    AIR_KEY, AirSpec, AirUnit, DRIVE_KEY, Drive, Driven, WATCH_KEY, Watch,
};
use novo_theme::kit::NumberField;
use novo_theme::tokens;

use super::live::LiveView;
use super::process_sim::{self, Part, Sensor, TREND_MIN, Trend, motor_word, short};
use super::process_window::{Marks, Process, ProcessWindow, Scope, Words};
use super::state::NovoApp;

#[cfg(test)]
mod tests;

/// The trend shows this range, C.
const TREND_C: [f64; 2] = [-10.0, 40.0];

/// The unit of the open project, bound to its devices.
pub(crate) struct Bound {
    unit: AirUnit,
    parts: Vec<Part<Drive>>,
    sensors: Vec<(Watch, Sensor)>,
    trend: Trend,
}

/// The window and what it runs.
pub(crate) type AirUnitWindow = ProcessWindow<Bound>;

impl Bound {
    fn tag(&self, drive: Drive) -> &str {
        self.parts
            .iter()
            .find(|p| p.drive == drive)
            .map_or("", |p| short(&p.tag))
    }

    fn sensor(&self, watch: Watch) -> Option<&str> {
        self.sensors
            .iter()
            .find(|(w, _)| *w == watch)
            .map(|(_, s)| short(&s.tag))
    }

    /// What the drawing gives voltage to, from the last solution.
    fn driven(&mut self, live: &LiveView, project: &Project) -> Driven {
        let motors = live.motor_states(project);
        let mut out = Driven::default();
        for part in &mut self.parts {
            match part.drive {
                Drive::SupplyFan | Drive::ExtractFan => {
                    out.fans[usize::from(part.drive == Drive::ExtractFan)] = part.motor(&motors);
                }
                Drive::OutdoorDamper => out.dampers[0] = part.is_fed(live, project),
                Drive::ExhaustDamper => out.dampers[1] = part.is_fed(live, project),
                Drive::HeatingValve => out.valve = part.is_fed(live, project),
                Drive::Stage1 => out.stages[0] = part.is_fed(live, project),
                Drive::Stage2 => out.stages[1] = part.is_fed(live, project),
                Drive::Stage3 => out.stages[2] = part.is_fed(live, project),
            }
        }
        out
    }
}

impl Process for Bound {
    const KEY: &'static str = AIR_KEY;
    const WORDS: Words = Words {
        title: "Air unit",
        id: "air_unit",
        help: "The dampers, fans and heater that have voltage in the live view move the air and \
the heat, and the air works the end switches, pressure switches and thermostats of the drawing. The \
fan curve, the running times, the heating water and the set points are planning values; dry air, and \
the building is not modelled: an estimate, not a measurement.",
        missing: "This project has no air handling unit. Make a ventilation unit with the Process and \
pumping kit: it brings its sizes along.",
        what: "air",
        runs: "Air runs",
        fast: None,
        size: [440.0, 600.0],
    };

    fn bind(scope: &Scope, spec: &str) -> Result<Bound, String> {
        let spec = AirSpec::parse(spec).map_err(|e| format!("The unit cannot be read: {e}"))?;
        let parts = process_sim::parts(scope, DRIVE_KEY, Drive::parse, |d| {
            matches!(d, Drive::SupplyFan | Drive::ExtractFan)
        });
        if !parts.iter().any(|p| p.drive == Drive::SupplyFan) {
            return Err("No motor of this project drives the supply fan of the unit.".into());
        }
        Ok(Bound {
            unit: AirUnit::new(spec),
            parts,
            sensors: process_sim::sensors(scope, WATCH_KEY, Watch::parse),
            trend: Trend::default(),
        })
    }

    fn carry_on(&mut self, old: Bound) {
        if self.unit.spec == old.unit.spec {
            self.unit = old.unit;
            self.trend = old.trend;
        }
    }

    fn restart(&mut self) {
        self.unit = self.unit.at_rest();
        self.trend.clear();
    }

    fn advance(&mut self, live: &mut LiveView, project: &Project, dt: f64) {
        let driven = self.driven(live, project);
        self.unit.step(dt, &driven);
        for (watch, sensor) in &self.sensors {
            sensor.hold(live, self.unit.holds(*watch));
        }
        self.trend.push(self.unit.time_s, self.unit.supply_c);
    }

    fn values(&self) -> Vec<(&'static str, &'static str, f64)> {
        vec![
            ("supply air temperature", "°C", self.unit.supply_c),
        ]
    }

    fn picture(&self, ui: &mut egui::Ui) {
        section(ui, self);
        trend(ui, self);
    }

    fn controls(&mut self, ui: &mut egui::Ui, _marks: &mut Marks) {
        controls(ui, self);
    }

    fn results(&self, ui: &mut egui::Ui) {
        results(ui, self);
    }
}

impl NovoApp {
    /// `sim.air_unit`: opens the window with the air running, and the live view with it.
    pub(in crate::app) fn toggle_air_unit(&mut self) {
        self.toggle_process(|w| &mut w.air_unit);
    }

    pub(in crate::app) fn air_unit_window(&mut self, ctx: &egui::Context) {
        self.process_window(ctx, |w| &mut w.air_unit);
    }
}

/// What the person sets: the weather, the filters and what can go wrong.
fn controls(ui: &mut egui::Ui, b: &mut Bound) {
    let unit = &mut b.unit;
    ui.spacing_mut().slider_width = 120.0;
    ui.horizontal_wrapped(|ui| {
        ui.label("Outdoors");
        ui.add(egui::Slider::new(&mut unit.outdoor_c, -25.0..=40.0).show_value(false));
        ui.add(
            NumberField::new(&mut unit.outdoor_c)
                .range(-25.0..=40.0)
                .unit("°C"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Dirt in the filters");
        ui.add(egui::Slider::new(&mut unit.filter_dirt, 0.0..=1.3).show_value(false));
        ui.weak(format!(
            "{:.0} % of the change limit",
            unit.filter_dirt * 100.0
        ));
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut unit.fire_damper_open, "Fire damper open");
        if unit.spec.coil_kw > 0.0 {
            ui.checkbox(&mut unit.hot_water, "Hot water");
        }
        if unit.holds(Watch::Overheat) && ui.button("Reset overheat limiter").clicked() {
            unit.reset_overheat();
        }
    });
}

/// The unit in section: extract air above, supply air below, with what stands in each.
fn section(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let size = egui::vec2(ui.available_width().max(280.0), 142.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let unit = &b.unit;
    let area = rect.shrink(8.0);
    let duct = |top: f32| {
        egui::Rect::from_min_size(
            egui::pos2(area.left(), area.top() + top),
            egui::vec2(area.width(), 40.0),
        )
    };
    let cell = |d: egui::Rect, i: usize| {
        let w = d.width() / 5.0;
        egui::Rect::from_min_size(
            egui::pos2(d.left() + w * i as f32, d.top()),
            egui::vec2(w, d.height()),
        )
    };
    let wall = egui::Stroke::new(1.5, pal.border_strong);
    let label = |r: egui::Rect, name: &str, value: String, ink: egui::Color32| {
        p.text(
            egui::pos2(r.center().x, r.top() + 3.0),
            egui::Align2::CENTER_TOP,
            name,
            font.clone(),
            pal.text_secondary,
        );
        p.text(
            egui::pos2(r.center().x, r.bottom() - 3.0),
            egui::Align2::CENTER_BOTTOM,
            value,
            font.clone(),
            ink,
        );
    };
    let extract = unit.spec.extract_share > 0.0;
    let state = |on: bool| if on { pal.success } else { pal.text_primary };
    for (side, d) in [(1, duct(0.0)), (0, duct(62.0))] {
        if side == 1 && !extract {
            continue;
        }
        if unit.flow[side] > 0.01 {
            p.rect_filled(d, 0.0, pal.info.gamma_multiply(0.18));
        }
        p.rect_stroke(d, 0.0, wall, egui::StrokeKind::Inside);
        for i in 1..5 {
            let x = cell(d, i).left();
            p.vline(x, d.y_range(), egui::Stroke::new(1.0, pal.border_subtle));
        }
        let (damper, fan, filter) = if side == 0 {
            (Drive::OutdoorDamper, Drive::SupplyFan, Watch::SupplyFilter)
        } else {
            (
                Drive::ExhaustDamper,
                Drive::ExtractFan,
                Watch::ExtractFilter,
            )
        };
        let open = unit.dampers[side];
        label(
            cell(d, 0),
            b.tag(damper),
            format!("{:.0} % open", open * 100.0),
            state(open > 0.95),
        );
        let dirty = unit.holds(filter);
        // Air passes the filter first on both sides: it lies at the inlet of each.
        let (filter_cell, fan_cell) = if side == 0 { (1, 3) } else { (3, 1) };
        label(
            cell(d, filter_cell),
            if dirty { "Filter dirty" } else { "Filter" },
            format!("{:.0} Pa", unit.filter_pa(side)),
            if dirty { pal.warning } else { pal.text_primary },
        );
        label(
            cell(d, fan_cell),
            b.tag(fan),
            format!("{:.0} %", unit.fans[side] * 100.0),
            state(unit.fans[side] > 0.05),
        );
        if unit.spec.recovery > 0.0 && extract {
            let value = if side == 0 && unit.flow[0] > 0.01 {
                format!("{:.1} °C", unit.inlet_c)
            } else {
                "-".into()
            };
            label(cell(d, 2), "Recovery", value, pal.text_primary);
        }
    }
    let heater = cell(duct(62.0), 4);
    let (name, value, on) = if unit.spec.coil_kw > 0.0 {
        (
            b.tag(Drive::HeatingValve),
            format!("{:.0} % open", unit.valve * 100.0),
            unit.valve > 0.05,
        )
    } else if unit.spec.stages > 0 {
        (
            b.tag(Drive::Stage1),
            format!("{:.0} °C", unit.element_c),
            unit.heat_kw > 0.1,
        )
    } else {
        ("No heater", String::new(), false)
    };
    label(heater, name, value, state(on));
    p.text(
        egui::pos2(area.left(), area.bottom()),
        egui::Align2::LEFT_BOTTOM,
        format!("Outdoors {:.0} °C", unit.outdoor_c),
        font.clone(),
        pal.text_primary,
    );
    p.text(
        egui::pos2(area.right(), area.bottom()),
        egui::Align2::RIGHT_BOTTOM,
        format!("Supply {:.1} °C", unit.supply_c),
        font,
        pal.text_strong,
    );
    response.on_hover_text("Extract air above, right to left; supply air below, left to right");
}

/// The supply temperature over time, with its set point and the frost limit.
fn trend(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let size = egui::vec2(ui.available_width().max(280.0), 84.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let mut plot = rect.shrink(6.0);
    plot.max.x -= 64.0;
    let [low, high] = TREND_C;
    let y = |c: f64| {
        let share = ((c - low) / (high - low)).clamp(0.0, 1.0) as f32;
        plot.bottom() - share * plot.height()
    };
    for (c, name, ink) in [
        (b.unit.spec.supply_c, "set", pal.success),
        (b.unit.spec.frost_c, "frost", pal.warning),
    ] {
        p.hline(
            plot.x_range(),
            y(c),
            egui::Stroke::new(1.0, ink.gamma_multiply(0.6)),
        );
        p.text(
            egui::pos2(plot.right() + 4.0, y(c)),
            egui::Align2::LEFT_CENTER,
            format!("{name} {c:.0} °C"),
            font.clone(),
            ink,
        );
    }
    p.add(b.trend.line((b.unit.time_s, b.unit.supply_c), plot, y));
    p.text(
        rect.right_bottom() - egui::vec2(6.0, 2.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let unit = &b.unit;
    let s = &unit.spec;
    ui.label(format!(
        "Supply {:.0} m³/h at {:.1} °C · heater {:.1} kW · after {} min",
        unit.flow[0] * s.flow_m3h,
        unit.supply_c,
        unit.heat_kw,
        (unit.time_s / 60.0).floor()
    ));
    ui.label(format!(
        "Fans {:.2} kWh at the shaft · heat {:.2} kWh",
        unit.fan_kwh, unit.heat_kwh
    ));
    let warn = |ui: &mut egui::Ui, watch: Watch, text: &str| {
        let tag = b.sensor(watch).unwrap_or("");
        ui.colored_label(pal.error, format!("{tag}: {text}"));
    };
    if !unit.fire_damper_open {
        warn(ui, Watch::FireDamperOpen, "the fire damper is closed");
    }
    if !unit.holds(Watch::NoFrost) {
        warn(ui, Watch::NoFrost, "frost after the heater");
    }
    if unit.holds(Watch::Overheat) && s.stages > 0 {
        warn(ui, Watch::Overheat, "the heater got too hot");
    }
    for part in &b.parts {
        if let (word, true) = motor_word(part.run) {
            ui.colored_label(pal.error, format!("{}: {word}", short(&part.tag)));
        }
    }
    let still = unit.dampers == [0.0; 2] && unit.fans.iter().all(|f| *f < 0.01);
    if still && unit.fire_damper_open && unit.holds(Watch::NoFrost) {
        ui.label(
            "Nothing runs. In the drawing: put the fans in service, press the reset and switch the \
unit on.",
        );
    }
    ui.weak("Estimate: planning fan curve, running times and set points");
}
