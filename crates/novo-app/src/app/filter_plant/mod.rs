//! Filter plant (`sim.filter_plant`, Simulate > Site > Filter plant): the water of a treatment plant
//! in the live view. The valves, pumps and lamp that have voltage in the drawing move the water, the
//! dirt and the solution, and these work the pressure switches, the tank float and the lamp's ready
//! contact of the drawing (engine `novo_examples::pumping::filter`). So the drawn sequence controller
//! finds a dirty filter, washes it and goes back into service by itself.
//!
//! The project says what belongs to the plant: the property `process.filter` holds its sizes, a
//! switch carries `process.filter_watch` and a valve, motor or lamp `process.filter_drive`. The water
//! treatment configurator writes them.

use eframe::egui;
use novo_core::Project;
use novo_examples::pumping::filter::{
    DRIVE_KEY, Drive, Driven, FILTER_KEY, Filter, FilterSpec, WATCH_KEY, Watch,
};
use novo_theme::kit::{NumberField, SimRunState, SimSection, sim_run_bar, sim_section};
use novo_theme::tokens;

use super::live::LiveView;
use super::process_sim::{self, Part, Sensor, TREND_MIN, Trend, motor_word, short, text};
use super::state::NovoApp;

mod picture;
#[cfg(test)]
mod tests;

/// The window at its first opening, in points.
const SIZE: [f32; 2] = [460.0, 620.0];

/// The plant of the open project, bound to its devices.
struct Bound {
    revision: u64,
    plant: Filter,
    parts: Vec<Part<Drive>>,
    sensors: Vec<(Watch, Sensor)>,
    trend: Trend,
}

/// What the window remembers.
#[derive(Default)]
pub(crate) struct FilterPlant {
    pub(super) open: bool,
    running: bool,
    bound: Option<Result<Bound, String>>,
}

/// Finds the plant and its parts in the project.
fn bind(project: &Project) -> Result<Bound, String> {
    let Some(spec) = text(&project.info().properties, FILTER_KEY) else {
        return Err(
            "This project has no water treatment plant. Make one with the Process and pumping kit: \
it brings its sizes along."
                .into(),
        );
    };
    let spec = FilterSpec::parse(spec).map_err(|e| format!("The plant cannot be read: {e}"))?;
    let parts = process_sim::parts(project, DRIVE_KEY, Drive::parse, |d| {
        matches!(d, Drive::WashPump | Drive::Dosing1 | Drive::Dosing2)
    });
    if !parts.iter().any(|p| p.drive == Drive::RawValve) {
        return Err("No valve of this project lets water into the filter.".into());
    }
    Ok(Bound {
        revision: project.revision(),
        plant: Filter::new(spec),
        parts,
        sensors: process_sim::sensors(project, WATCH_KEY, Watch::parse),
        trend: Trend::default(),
    })
}

impl Bound {
    /// The short tag of a load; empty when the drawing has none.
    fn tag(&self, drive: Drive) -> &str {
        self.parts
            .iter()
            .find(|p| p.drive == drive)
            .map_or("", |p| short(&p.tag))
    }

    fn sensor(&self, watch: Watch) -> &str {
        self.sensors
            .iter()
            .find(|(w, _)| *w == watch)
            .map_or("", |(_, s)| short(&s.tag))
    }

    /// What the drawing gives voltage to, from the last solution.
    fn driven(&mut self, live: &LiveView, project: &Project) -> Driven {
        let motors = live.motor_states(project);
        let mut out = Driven::default();
        for part in &mut self.parts {
            match part.drive {
                Drive::RawValve => out.valves[0] = part.is_fed(live, project),
                Drive::WashValve => out.valves[1] = part.is_fed(live, project),
                Drive::RinseValve => out.valves[2] = part.is_fed(live, project),
                Drive::WashPump => out.wash_pump = part.motor(&motors),
                Drive::Dosing1 => out.dosing[0] = part.motor(&motors),
                Drive::Dosing2 => out.dosing[1] = part.motor(&motors),
                Drive::UvLamp => out.lamp = part.is_fed(live, project),
            }
        }
        out
    }
}

impl FilterPlant {
    pub(super) fn runs(&self) -> bool {
        self.open && self.running
    }

    /// Binds to the project when it changed. The water stays as it is while the plant is the same.
    fn sync(&mut self, project: &Project) {
        if matches!(&self.bound, Some(Ok(b)) if b.revision == project.revision()) {
            return;
        }
        let mut new = bind(project);
        if let (Ok(new), Some(Ok(old))) = (&mut new, &mut self.bound)
            && new.plant.spec == old.plant.spec
        {
            std::mem::swap(&mut new.plant, &mut old.plant);
            std::mem::swap(&mut new.trend, &mut old.trend);
        }
        self.bound = Some(new);
    }

    /// The plant at rest again, with what the person set kept.
    fn restart(&mut self) {
        if let Some(Ok(b)) = &mut self.bound {
            b.plant = b.plant.at_rest();
            b.trend.clear();
        }
    }
}

/// Lets the water run for `dt` seconds: what has voltage in the last solution moves, and the
/// switches take the position the water gives them, for the next solution. True while it runs.
pub(super) fn advance(
    window: &mut FilterPlant,
    live: &mut LiveView,
    project: &Project,
    dt: f64,
) -> bool {
    if !(window.runs() && live.on) {
        return false;
    }
    window.sync(project);
    let Some(Ok(b)) = &mut window.bound else {
        return false;
    };
    let driven = b.driven(live, project);
    b.plant.step(dt, &driven);
    for (watch, sensor) in &b.sensors {
        sensor.hold(live, b.plant.holds(*watch));
    }
    b.trend.push(b.plant.time_s, b.plant.drop_kpa);
    true
}

impl NovoApp {
    /// `sim.filter_plant`: opens the window with the water running, and the live view with it.
    pub(in crate::app) fn toggle_filter_plant(&mut self) {
        let state = &mut self.wb.sim_windows.filter_plant;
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

    pub(in crate::app) fn filter_plant_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.filter_plant.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let live_on = self.wb.live.on;
        let waits = process_sim::waits_for_start(&self.wb.live, doc.project());
        let clock = &mut self.wb.sim_windows.process;
        let state = &mut self.wb.sim_windows.filter_plant;
        state.sync(doc.project());
        let mut open = true;
        let mut toggle = false;
        // The controls a lesson points at: id, place, label and whether this frame clicked it.
        let mut marks: Vec<(&str, egui::Response, &str)> = Vec::new();
        process_sim::window(ctx, "Filter plant", SIZE, &mut open).show(ctx, |ui| {
            super::window_help::add(
                ui.ctx(),
                "The valves, pumps and lamp that have voltage in the live view move the water, and \
the water works the pressure switches, the tank float and the lamp's ready contact of the drawing. The \
clean bed follows Kozeny and Carman, the flow that lifts it Wen and Yu. The sand, how much dirt it takes, \
how fast a lifted bed gives it off, the running times and the tank are planning values. Water quality \
and the UV dose are not calculated: an estimate, not a measurement.",
            );
            if waits {
                process_sim::start_note(ui);
            }
            let running = state.running && live_on;
            let bound = match state.bound.as_mut() {
                Some(Ok(b)) => b,
                Some(Err(why)) => {
                    ui.label(why.as_str());
                    return;
                }
                None => return,
            };
            picture::plant(ui, bound);
            picture::trend(ui, bound);
            sim_section(ui, "filter_plant", SimSection::Run, true, |ui| {
                let run = if running {
                    SimRunState::Continuous {
                        caption: "Water runs",
                    }
                } else {
                    SimRunState::Idle
                };
                let out = sim_run_bar(ui, "Run", None, None, run);
                toggle = out.run || out.cancel;
                controls(ui, &mut bound.plant, &mut marks);
                if let Some(ten) = process_sim::factor_row(ui, "water", clock).into_iter().nth(1) {
                    marks.push(("filter_plant.time", ten, "10×"));
                }
            });
            sim_section(ui, "filter_plant", SimSection::Result, true, |ui| {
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
        for (id, response, label) in marks {
            self.anchor_response(id, &response, label);
        }
        if !open {
            self.wb.sim_windows.filter_plant.open = false;
            self.wb.sim_windows.filter_plant.running = false;
        }
        if self.wb.sim_windows.filter_plant.running && live_on {
            ctx.request_repaint_after(super::motion::frame_spacing(ctx));
        }
    }
}

/// What the person sets: the raw water, the state of the filter and what can go wrong.
fn controls(ui: &mut egui::Ui, plant: &mut Filter, marks: &mut Vec<(&str, egui::Response, &str)>) {
    ui.spacing_mut().slider_width = 120.0;
    let mut wash = plant.wash_share * plant.spec.backwash_m3h;
    let most = 1.2 * plant.spec.backwash_m3h;
    egui::Grid::new("filter_plant_inputs").show(ui, |ui| {
        for (label, value, most, unit) in [
            ("Dirt in the raw water", &mut plant.raw_mg_l, 300.0, "mg/l"),
            ("Water temperature", &mut plant.temp_c, 30.0, "°C"),
            ("Backwash flow", &mut wash, most, "m³/h"),
        ] {
            ui.label(label);
            ui.add(egui::Slider::new(value, 0.0..=most).show_value(false));
            ui.add(NumberField::new(value).range(0.0..=most).unit(unit));
            ui.end_row();
        }
    });
    plant.wash_share = wash / plant.spec.backwash_m3h;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut plant.raw_water, "Raw water present");
        if plant.spec.uv {
            let lamp = ui.checkbox(&mut plant.lamp_ok, "UV lamp works");
            marks.push(("filter_plant.lamp", lamp, "UV lamp works"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        let dirty = ui
            .button("Nearly dirty filter")
            .on_hover_text("Fills the bed to just below what works the pressure drop switch");
        if dirty.clicked() {
            plant.set_load(0.99);
        }
        marks.push(("filter_plant.dirty", dirty, "Nearly dirty filter"));
        if !plant.spec.dosing_lph.is_empty() {
            if ui.button("Fill the dosing tank").clicked() {
                plant.tank_l = plant.spec.tank_l;
            }
            if ui.button("Empty it").clicked() {
                plant.tank_l = 0.0;
            }
        }
    });
}

fn results(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let f = &b.plant;
    let water = if f.wash_m3h > 0.0 {
        format!("Backwash {:.1} m³/h", f.wash_m3h)
    } else if f.rinsing {
        format!("Rinse {:.1} m³/h", f.flow_m3h)
    } else {
        format!("Service {:.1} m³/h", f.flow_m3h)
    };
    ui.label(format!(
        "{water} · {:.2} kg of dirt in the bed · after {} min",
        f.dirt_kg,
        (f.time_s / 60.0).floor()
    ));
    let washes = match f.backwashes {
        1 => "1 backwash".to_owned(),
        n => format!("{n} backwashes"),
    };
    ui.label(format!(
        "Treated {:.1} m³ · to the drain {:.1} m³ · {washes}",
        f.treated_m3, f.drain_m3
    ));
    let dosing = f.dosing_lph.iter().any(|q| *q > 0.0) && f.flow_m3h > 0.0;
    if dosing {
        let doses: Vec<String> = (0..f.spec.dosing_lph.len())
            .map(|i| format!("{:.2} mg/l", f.dose_mg_l(i)))
            .collect();
        ui.label(format!("Dose {}", doses.join(" and ")));
    }
    let warn = |ui: &mut egui::Ui, watch: Watch, text: &str| {
        ui.colored_label(pal.error, format!("{}: {text}", b.sensor(watch)));
    };
    if !f.holds(Watch::RawPressure) {
        warn(ui, Watch::RawPressure, "no raw water");
    }
    if f.holds(Watch::FilterDirty) {
        warn(ui, Watch::FilterDirty, "the filter is dirty");
    }
    if f.spec.uv && !f.lamp_ok {
        warn(ui, Watch::UvReady, "the UV lamp is broken");
    }
    if !f.spec.dosing_lph.is_empty() && !f.holds(Watch::TankLevel) {
        warn(ui, Watch::TankLevel, "the dosing tank is empty");
    }
    if f.wash_m3h > 0.0 && !f.is_lifted() {
        ui.colored_label(
            pal.error,
            format!(
                "The backwash does not lift the bed: that takes {:.0} m³/h at {:.0} °C",
                f.spec.lifting_m3h(f.temp_c),
                f.temp_c
            ),
        );
    }
    if f.blocked_s >= 10.0 {
        ui.colored_label(
            pal.error,
            format!(
                "{} ran {:.0} s against a closed valve",
                b.tag(Drive::WashPump),
                f.blocked_s
            ),
        );
    }
    for part in &b.parts {
        if let (word, true) = motor_word(part.run) {
            ui.colored_label(pal.error, format!("{}: {word}", short(&part.tag)));
        }
    }
    if f.raw_water && f.valves == [0.0; 3] && f.lamp_s <= 0.0 && f.lamp_ok {
        ui.label(
            "Nothing runs. In the drawing: put the pumps on automatic and switch the plant on.",
        );
    }
    ui.weak("Estimate: planning sand, dirt capacity and running times");
}
