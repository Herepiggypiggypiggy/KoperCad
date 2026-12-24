//! Air unit (`sim.air_unit`, Simulate > Site > Air unit): the air of an air handling unit in the
//! live view. The actuators, fans and heater stages that have voltage in the drawing move the
//! dampers, the air and the heat, and the air works the end switches, pressure switches and
//! thermostats of the drawing (engine `novo_examples::pumping::air_unit`).
//!
//! The project says what belongs to the unit: the property `process.air` holds its sizes, a switch
//! carries `process.air_watch` and a motor, actuator, valve or heater `process.air_drive`. The
//! ventilation unit configurator writes them.

use eframe::egui;
use novo_core::{Project, SymbolId};
use novo_examples::pumping::air_unit::{
    AIR_KEY, AirSpec, AirUnit, DRIVE_KEY, Drive, Driven, WATCH_KEY, Watch,
};
use novo_sim::MotorRun;
use novo_theme::kit::{NumberField, SimRunState, SimSection, sim_run_bar, sim_section};
use novo_theme::tokens;

use super::live::LiveView;
use super::process_sim::{self, FACTORS, Sensor, TREND_MIN, Trend, motor_word, short, speed, text};
use super::state::NovoApp;

#[cfg(test)]
mod tests;

/// The window at its first opening, in points.
const SIZE: [f32; 2] = [440.0, 600.0];
/// The trend shows this range, C.
const TREND_C: [f64; 2] = [-10.0, 40.0];

struct Part {
    drive: Drive,
    symbol: SymbolId,
    tag: String,
    run: Option<MotorRun>,
}

/// The unit of the open project, bound to its devices.
struct Bound {
    revision: u64,
    unit: AirUnit,
    parts: Vec<Part>,
    sensors: Vec<(Watch, Sensor)>,
    trend: Trend,
}

/// What the window remembers.
#[derive(Default)]
pub(crate) struct AirUnitWindow {
    pub(super) open: bool,
    running: bool,
    /// Index into [`FACTORS`].
    factor: usize,
    bound: Option<Result<Bound, String>>,
}

/// Finds the unit and its parts in the project.
fn bind(project: &Project) -> Result<Bound, String> {
    let Some(spec) = text(&project.info().properties, AIR_KEY) else {
        return Err(
            "This project has no air handling unit. Make a ventilation unit with the Process and \
pumping kit: it brings its sizes along."
                .into(),
        );
    };
    let spec = AirSpec::parse(spec).map_err(|e| format!("The unit cannot be read: {e}"))?;
    let rest = novo_sim::rest_state(project);
    let (mut parts, mut sensors) = (Vec::new(), Vec::new());
    for device in project.devices() {
        if let Some(drive) = text(&device.properties, DRIVE_KEY).and_then(Drive::parse) {
            let symbols = project.symbols_of_device(device.id);
            let fan = matches!(drive, Drive::SupplyFan | Drive::ExtractFan);
            if let Some(symbol) = symbols
                .iter()
                .find(|s| novo_sim::is_motor(s) == fan && s.pins.len() >= 2)
            {
                parts.push(Part {
                    drive,
                    symbol: symbol.id,
                    tag: device.tag.to_string(),
                    run: None,
                });
            }
        }
        if let Some(watch) = text(&device.properties, WATCH_KEY).and_then(Watch::parse) {
            sensors.push((watch, Sensor::of(project, device, &rest)));
        }
    }
    if !parts.iter().any(|p| p.drive == Drive::SupplyFan) {
        return Err("No motor of this project drives the supply fan of the unit.".into());
    }
    parts.sort_by_key(|p| p.drive);
    sensors.sort_by_key(|(w, _)| *w);
    Ok(Bound {
        revision: project.revision(),
        unit: AirUnit::new(spec),
        parts,
        sensors,
        trend: Trend::default(),
    })
}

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
            // The common and the command of a damper actuator are its outer pins.
            let outer = project
                .symbol(part.symbol)
                .map_or(1, |s| s.pins.len().saturating_sub(1)) as u16;
            let fed = || live.is_fed(part.symbol, 0, outer);
            match part.drive {
                Drive::SupplyFan | Drive::ExtractFan => {
                    part.run = motors.get(&part.symbol).copied();
                    out.fans[usize::from(part.drive == Drive::ExtractFan)] = speed(part.run);
                }
                Drive::OutdoorDamper => out.dampers[0] = fed(),
                Drive::ExhaustDamper => out.dampers[1] = fed(),
                Drive::HeatingValve => out.valve = fed(),
                Drive::Stage1 => out.stages[0] = fed(),
                Drive::Stage2 => out.stages[1] = fed(),
                Drive::Stage3 => out.stages[2] = fed(),
            }
        }
        out
    }
}

impl AirUnitWindow {
    /// Binds to the project when it changed. The air stays as it is while the unit is the same.
    fn sync(&mut self, project: &Project) {
        if matches!(&self.bound, Some(Ok(b)) if b.revision == project.revision()) {
            return;
        }
        let mut new = bind(project);
        if let (Ok(new), Some(Ok(old))) = (&mut new, &mut self.bound)
            && new.unit.spec == old.unit.spec
        {
            std::mem::swap(&mut new.unit, &mut old.unit);
            std::mem::swap(&mut new.trend, &mut old.trend);
        }
        self.bound = Some(new);
    }

    /// The unit at rest again, with what the person set kept.
    fn restart(&mut self) {
        if let Some(Ok(b)) = &mut self.bound {
            b.unit = b.unit.at_rest();
            b.trend.clear();
        }
    }
}

/// Lets the air run for one frame: what has voltage in the last solution moves, and the switches
/// take the position the air gives them, for the next solution. True while it runs.
pub(super) fn advance(
    window: &mut AirUnitWindow,
    live: &mut LiveView,
    project: &Project,
    frame_dt: f64,
) -> bool {
    if !(window.open && window.running && live.on) {
        return false;
    }
    window.sync(project);
    let factor = FACTORS[window.factor.min(FACTORS.len() - 1)];
    let Some(Ok(b)) = &mut window.bound else {
        return false;
    };
    let driven = b.driven(live, project);
    b.unit.step(frame_dt.clamp(0.0, 0.1) * factor, &driven);
    for (watch, sensor) in &b.sensors {
        sensor.hold(live, b.unit.holds(*watch));
    }
    b.trend.push(b.unit.time_s, b.unit.supply_c);
    true
}

impl NovoApp {
    /// `sim.air_unit`: opens the window with the air running, and the live view with it.
    pub(in crate::app) fn toggle_air_unit(&mut self) {
        let state = &mut self.wb.sim_windows.air_unit;
        state.open ^= true;
        if !state.open {
            state.running = false;
            return;
        }
        if let Some(doc) = self.backend.document() {
            state.sync(doc.project());
        }
        state.running = matches!(state.bound, Some(Ok(_)));
        if state.running && !self.wb.live.on {
            self.toggle_live();
        }
    }

    pub(in crate::app) fn air_unit_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.air_unit.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let live_on = self.wb.live.on;
        let state = &mut self.wb.sim_windows.air_unit;
        state.sync(doc.project());
        let mut open = true;
        let mut toggle = false;
        process_sim::window(ctx, "Air unit", SIZE, &mut open).show(ctx, |ui| {
            super::window_help::add(
                ui.ctx(),
                "The dampers, fans and heater that have voltage in the live view move the air and \
the heat, and the air works the end switches, pressure switches and thermostats of the drawing. The \
fan curve, the running times, the heating water and the set points are planning values; dry air, and \
the building is not modelled: an estimate, not a measurement.",
            );
            let running = state.running && live_on;
            let factor = &mut state.factor;
            let bound = match state.bound.as_mut() {
                Some(Ok(b)) => b,
                Some(Err(why)) => {
                    ui.label(why.as_str());
                    return;
                }
                None => return,
            };
            section(ui, bound);
            trend(ui, bound);
            sim_section(ui, "air_unit", SimSection::Run, true, |ui| {
                let run = if running {
                    SimRunState::Continuous {
                        caption: "Air runs",
                    }
                } else {
                    SimRunState::Idle
                };
                let out = sim_run_bar(ui, "Run", None, None, run);
                toggle = out.run || out.cancel;
                controls(ui, bound);
                process_sim::factor_row(ui, "air", factor);
            });
            sim_section(ui, "air_unit", SimSection::Result, true, |ui| {
                results(ui, bound);
            });
        });
        if toggle {
            let start = !(state.running && live_on);
            if start && !state.running {
                state.restart();
            }
            state.running = start;
            if start && !live_on {
                self.toggle_live();
            }
        }
        if !open {
            self.wb.sim_windows.air_unit.open = false;
            self.wb.sim_windows.air_unit.running = false;
        }
        if self.wb.sim_windows.air_unit.running && live_on {
            ctx.request_repaint_after(super::motion::FRAME);
        }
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
