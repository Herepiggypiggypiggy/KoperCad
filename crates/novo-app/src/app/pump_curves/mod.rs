//! Pump curves (`sim.pump_curves`, Simulate > Site > Pump curves: energy): the pumps of a station or
//! booster set on their pipe. The window draws the head of one and more pumps against the flow and the
//! pipe between the two states the station works in, marks where they meet, says what that takes from
//! the supply, and compares a year at full speed with a year on frequency drives. While the Pump pit
//! or Booster set window runs, the point the pumps are at now moves along.
//!
//! The points of a data sheet replace the planning curve; they are kept with the sizes of the station
//! in the project, so the live water follows them too.

use eframe::egui;
use novo_core::{Project, Value};
use novo_examples::pumping::booster::{BOOSTER_KEY, BoosterSpec};
use novo_examples::pumping::cooling::{COOLING_KEY, CoolingSpec};
use novo_examples::pumping::pit::{PIT_KEY, PitSpec};
use novo_examples::pumping::pump_set::{self, PumpSet, Working, Year};
use novo_examples::pumping::typical;
use novo_theme::kit::{NumberField, SimSection, sim_section};

use super::process_sim;
use super::process_window::{Marks, plants_of};
use super::state::{Level, NovoApp};

mod plot;
#[cfg(test)]
mod tests;

/// The window at its first opening, in points.
const SIZE: [f32; 2] = [500.0, 640.0];

/// The sizes of a station as the project keeps them.
#[derive(Clone, PartialEq)]
enum Sizes {
    Pit(PitSpec),
    Booster(BoosterSpec),
    Cooling(CoolingSpec),
}

impl Sizes {
    fn curve(&mut self) -> &mut Vec<(f64, f64)> {
        match self {
            Sizes::Pit(s) => &mut s.curve,
            Sizes::Booster(s) => &mut s.curve,
            Sizes::Cooling(s) => &mut s.curve,
        }
    }

    /// Head one pump has to give at its design flow, m.
    fn design_head_m(&self) -> f64 {
        match self {
            Sizes::Pit(s) => s.pump_head_m,
            Sizes::Booster(s) => s.pump_head_m,
            Sizes::Cooling(s) => s.pump_head_m,
        }
    }

    fn to_toml(&self) -> String {
        match self {
            Sizes::Pit(s) => s.to_toml(),
            Sizes::Booster(s) => s.to_toml(),
            Sizes::Cooling(s) => s.to_toml(),
        }
    }
}

/// One station of the project.
struct Station {
    /// The project property it comes from.
    key: String,
    name: String,
    sizes: Sizes,
    set: PumpSet,
}

/// The stations with pumps in the project; or why there is none.
fn stations(project: &Project) -> Result<Vec<Station>, String> {
    let (mut out, mut why) = (Vec::new(), None);
    for (kind, place, word) in [
        (PIT_KEY, "pit", "Pump pit"),
        (BOOSTER_KEY, "booster", "Booster set"),
        (COOLING_KEY, "cooling", "Cooling water"),
    ] {
        for (key, scope, text) in plants_of(project, kind) {
            let drawn = process_sim::pumps(&scope, place);
            let pumps = drawn.len();
            // The smallest motor of the station has to do what every pump does.
            let motor_kw = drawn
                .iter()
                .filter_map(|p| p.rated_kw)
                .min_by(f64::total_cmp);
            let read = match kind {
                PIT_KEY => {
                    PitSpec::parse(text).map(|s| (PumpSet::of_pit(&s, pumps), Sizes::Pit(s)))
                }
                BOOSTER_KEY => BoosterSpec::parse(text)
                    .map(|s| (PumpSet::of_booster(&s, pumps), Sizes::Booster(s))),
                _ => CoolingSpec::parse(text)
                    .map(|s| (PumpSet::of_cooling(&s, pumps), Sizes::Cooling(s))),
            };
            match read {
                Ok((Some(mut set), sizes)) if pumps > 0 => {
                    set.motor_kw = motor_kw.unwrap_or(set.motor_kw);
                    out.push(Station {
                        name: format!("{word} {}", scope.place()).trim().to_owned(),
                        key,
                        sizes,
                        set,
                    });
                }
                Ok(_) => {}
                Err(e) => why = why.or(Some(format!("The station cannot be read: {e}"))),
            }
        }
    }
    if out.is_empty() {
        return Err(why.unwrap_or_else(|| {
            "This project has no pump station. Make one with the Process and pumping kit: it brings \
its pumps and pipe along."
                .into()
        }));
    }
    Ok(out)
}

/// What the window remembers.
pub(crate) struct PumpCurves {
    pub(super) open: bool,
    /// The property of the station in view.
    shown: String,
    /// Share of full speed the curves are drawn at.
    speed: f64,
    m3_per_day: f64,
    /// The design flow of the station when it was last taken up: another project (or a changed station) with
    /// the same property key starts again, with its own points and its own day.
    seen_flow_m3h: f64,
    /// Price of a kWh, in the currency of the person.
    price: f64,
    /// The data sheet points being typed.
    points: Vec<(f64, f64)>,
    /// A table pasted from a data sheet, and why it did not read.
    pasted: String,
    pasted_why: Option<String>,
    /// Frames left to scroll the typical pumps into view after their section was opened.
    reveal: u8,
}

impl Default for PumpCurves {
    fn default() -> Self {
        PumpCurves {
            open: false,
            shown: String::new(),
            speed: 1.0,
            m3_per_day: 0.0,
            seen_flow_m3h: 0.0,
            price: 0.25,
            points: Vec::new(),
            pasted: String::new(),
            pasted_why: None,
            reveal: 0,
        }
    }
}

impl PumpCurves {
    /// Starts on another station: its own curve and a day of eight hours with one pump.
    fn show(&mut self, station: &mut Station) {
        self.shown.clone_from(&station.key);
        self.speed = 1.0;
        self.points.clone_from(station.sizes.curve());
        self.m3_per_day = (station.set.design_flow_m3h * 8.0).round();
        self.seen_flow_m3h = station.set.design_flow_m3h;
    }
}

impl NovoApp {
    /// `sim.pump_curves`: opens or closes the window.
    pub(in crate::app) fn toggle_pump_curves(&mut self) {
        self.wb.sim_windows.pump_curves.open ^= true;
    }

    pub(in crate::app) fn pump_curves_window(&mut self, ctx: &egui::Context) {
        if !self.wb.sim_windows.pump_curves.open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            return;
        };
        let mut found = stations(doc.project());
        let mut live = None;
        let mut keep: Option<(String, String)> = None;
        let mut marks = Marks::new();
        let mut state = std::mem::take(&mut self.wb.sim_windows.pump_curves);
        if let Ok(stations) = &mut found {
            let at = stations.iter().position(|s| s.key == state.shown);
            let same = at.is_some_and(|i| stations[i].set.design_flow_m3h == state.seen_flow_m3h);
            if !same {
                state.show(&mut stations[0]);
            }
            live = now_of(&self.wb.sim_windows, &stations[at.unwrap_or(0)]);
        }
        let mut open = true;
        process_sim::window(ctx, "Pump curves", SIZE, &mut open).show(ctx, |ui| {
            super::window_help::add(
                ui.ctx(),
                "The working point is where the pumps and the pipe meet. The pump curve goes through \
the design point unless you give the points of a data sheet; the efficiency away from the best point, \
the motor and the drive are planning values. Energy and cost are estimates for comparing, not a \
guarantee.",
            );
            let stations = match &mut found {
                Ok(s) => s,
                Err(why) => {
                    ui.label(why.as_str());
                    return;
                }
            };
            if stations.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Station");
                    for s in stations.iter_mut() {
                        if ui.selectable_label(s.key == state.shown, &s.name).clicked() {
                            state.show(s);
                        }
                    }
                });
            }
            let Some(station) = stations.iter_mut().find(|s| s.key == state.shown) else {
                return;
            };
            plot::draw(ui, &station.set, state.speed, live);
            sim_section(ui, "pump_curves", SimSection::Result, true, |ui| {
                working(ui, &station.set, &mut state.speed);
            });
            let header = egui::CollapsingHeader::new("Typical pumps for this duty (estimate)")
                .id_salt("pump_curves_typical")
                .show(ui, |ui| {
                    if typical_pumps(ui, &mut state, station, &mut marks) {
                        keep = Some((station.key.clone(), station.sizes.to_toml()));
                    }
                })
                .header_response;
            if header.clicked() {
                state.reveal = 20;
            }
            marks.push(("pump_curves.typical", header, "Typical pumps for this duty (estimate)"));
            ui.strong("Energy in a year");
            energy(ui, &station.set, &mut state);
            egui::CollapsingHeader::new("Points of the data sheet")
                .id_salt("pump_curves_points")
                .show(ui, |ui| {
                    paste(ui, &mut state);
                    if points(ui, &mut state.points, station, &mut marks) {
                        keep = Some((station.key.clone(), station.sizes.to_toml()));
                    }
                });
        });
        state.open = open;
        self.wb.sim_windows.pump_curves = state;
        for (id, response, label) in marks {
            self.anchor_response(id, &response, label);
        }
        if let Some((key, toml)) = keep {
            self.keep_pump_curve(key, toml);
        }
    }

    /// Writes the sizes of a station back, one undo step.
    fn keep_pump_curve(&mut self, key: String, toml: String) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Pump curve", |tx| {
            tx.set_info(|i| {
                i.properties.insert(key, Value::Text(toml));
            })
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.message(Level::Error, format!("Pump curve: {e}")),
        }
    }
}

/// Flow and head of the running pumps, while the water of this station runs.
fn now_of(windows: &super::workbench::SimWindows, station: &Station) -> Option<(f64, f64)> {
    match station.sizes {
        Sizes::Pit(_) => windows
            .pump_pit
            .running_plant(&station.key)?
            .working_point(),
        Sizes::Booster(_) => windows
            .booster_set
            .running_plant(&station.key)?
            .working_point(),
        Sizes::Cooling(_) => windows
            .cooling_loop
            .running_plant(&station.key)?
            .working_point(),
    }
}

/// Where one and more pumps work at the chosen speed.
fn working(ui: &mut egui::Ui, set: &PumpSet, speed: &mut f64) {
    let pal = crate::theme::ui_palette();
    ui.horizontal_wrapped(|ui| {
        ui.label("Speed");
        let mut percent = *speed * 100.0;
        ui.spacing_mut().slider_width = 120.0;
        ui.add(egui::Slider::new(&mut percent, 50.0..=100.0).show_value(false));
        ui.add(
            NumberField::new(&mut percent)
                .range(50.0..=100.0)
                .step(1.0)
                .decimals(0)
                .unit("%"),
        );
        *speed = percent / 100.0;
        ui.weak(set.pipes[0].0);
    });
    let on_drive = *speed < 0.9995;
    egui::Grid::new("pump_curves_working")
        .striped(true)
        .num_columns(7)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for head in ["Pumps", "m³/h", "Head m", "Pump", "kW", "kWh/m³", "m/s"] {
                ui.weak(head);
            }
            ui.end_row();
            for n in 1..=set.pumps {
                ui.label(n.to_string());
                match set.working(&set.pipes[0].1, n, *speed, on_drive) {
                    Some(w) => {
                        for cell in [
                            format!("{:.1}", w.flow_m3h),
                            format!("{:.1}", w.head_m),
                            format!("{:.0} %", w.efficiency * 100.0),
                            format!("{:.2}", w.input_kw),
                            format!("{:.3}", w.kwh_per_m3()),
                            format!("{:.1}", w.velocity_ms),
                        ] {
                            ui.label(cell);
                        }
                    }
                    None => {
                        ui.colored_label(pal.warning, "too slow to lift the water");
                    }
                }
                ui.end_row();
            }
        });
    if let Some(why) = overload(set, *speed) {
        ui.colored_label(pal.error, why);
    }
}

/// A sentence when a pump asks more of its motor than that is rated for, in the easier state of the
/// pipe, where a pump gives the most.
fn overload(set: &PumpSet, speed: f64) -> Option<String> {
    let at = set.working(&set.pipes[1].1, 1, speed, false)?;
    // The rated power of a motor falls with its speed: it gives its torque.
    let rated = set.motor_kw * speed;
    (at.shaft_kw > rated).then(|| {
        format!(
            "One pump alone takes {:.2} kW {}, more than its {:.2} kW motor gives",
            at.shaft_kw, set.pipes[1].0, rated
        )
    })
}

/// The year at full speed beside the year on drives.
fn energy(ui: &mut egui::Ui, set: &PumpSet, state: &mut PumpCurves) {
    let pal = crate::theme::ui_palette();
    ui.horizontal_wrapped(|ui| {
        ui.label("Water a day");
        ui.add(
            NumberField::new(&mut state.m3_per_day)
                .range(0.0..=1e6)
                .step(10.0)
                .decimals(0)
                .unit("m³"),
        );
        ui.label("A kWh costs");
        ui.add(
            NumberField::new(&mut state.price)
                .range(0.0..=100.0)
                .step(0.01),
        );
    });
    if state.m3_per_day <= 0.0 {
        return;
    }
    let full = set.year_at_full_speed(1, state.m3_per_day);
    let drives = set.year_on_drives(1, state.m3_per_day);
    let (Some(full), Some(drives)) = (full, drives) else {
        ui.colored_label(
            pal.warning,
            "One pump does not get this much water away in a day.",
        );
        return;
    };
    egui::Grid::new("pump_curves_energy")
        .striped(true)
        .num_columns(5)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for head in [
                "One pump",
                "Speed",
                "Hours a day",
                "kWh a year",
                "Cost a year",
            ] {
                ui.weak(head);
            }
            ui.end_row();
            for (name, year) in [("On and off", &full), ("On a drive", &drives)] {
                ui.label(name);
                ui.label(format!("{:.0} %", year.at.speed * 100.0));
                ui.label(format!("{:.1}", year.hours_per_day));
                ui.label(format!("{:.0}", year.kwh));
                ui.label(format!("{:.0}", year.kwh * state.price));
                ui.end_row();
            }
        });
    ui.label(verdict(set, &full, &drives));
    ui.weak("Estimate: planning efficiency of pump, motor and drive");
}

/// What the comparison says, with the reason.
fn verdict(set: &PumpSet, full: &Year, drives: &Year) -> String {
    let saves = 1.0 - drives.kwh / full.kwh;
    let Working { head_m, .. } = full.at;
    let lift = set.pipes[0].1.static_head_m / head_m * 100.0;
    if saves > 0.02 {
        format!(
            "A drive at {:.0} % speed saves about {:.0} %: {:.0} % of the head is lift, the rest is friction that falls with the flow.",
            drives.at.speed * 100.0,
            saves * 100.0,
            lift
        )
    } else {
        format!(
            "A drive does not save energy here: {lift:.0} % of the head is lift, which slower pumping does not make smaller."
        )
    }
}

/// The typical curves for the duty of one pump. True when one was taken.
fn typical_pumps(
    ui: &mut egui::Ui,
    state: &mut PumpCurves,
    station: &mut Station,
    marks: &mut Marks,
) -> bool {
    let (flow, head) = (station.set.design_flow_m3h, station.sizes.design_head_m());
    ui.label(format!(
        "Calculated from {flow:.1} m³/h at {head:.1} m by specific speed. No maker's pump: order by the data sheet of a real one."
    ));
    let found = typical::typical(flow, head);
    if found.is_empty() {
        ui.weak("No typical centrifugal pump for this duty.");
        return false;
    }
    let mut taken = false;
    egui::Grid::new("pump_curves_typical_grid")
        .striped(true)
        .num_columns(6)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for head in ["1/min", "Stages", "nq", "Wheel", "Head without flow", ""] {
                ui.weak(head);
            }
            ui.end_row();
            for (i, t) in found.iter().enumerate() {
                ui.label(format!("{:.0}", t.rpm));
                ui.label(t.stages.to_string());
                ui.label(format!("{:.0}", t.nq));
                ui.label(t.wheel());
                ui.label(format!("{:.1} m", t.shutoff_m));
                let button = ui.button("Use");
                if button.clicked() {
                    state.points.clone_from(&t.points);
                    station.sizes.curve().clone_from(&t.points);
                    taken = true;
                }
                if i == 0 {
                    // A section that opens below the fold would hide its own buttons.
                    if state.reveal > 0 {
                        state.reveal -= 1;
                        button.scroll_to_me(None);
                        ui.ctx().request_repaint();
                    }
                    marks.push(("pump_curves.typical_use", button, "Use"));
                }
                ui.end_row();
            }
        });
    taken
}

/// A table copied from a data sheet goes into the points below.
fn paste(ui: &mut egui::Ui, state: &mut PumpCurves) {
    ui.label("Paste a table from a data sheet: a flow in m³/h and a head in m on every line.");
    ui.add(
        egui::TextEdit::multiline(&mut state.pasted)
            .hint_text("0; 24,5\n20; 21\n40; 14")
            .desired_rows(3),
    );
    if ui
        .add_enabled(
            !state.pasted.trim().is_empty(),
            egui::Button::new("Read the table"),
        )
        .clicked()
    {
        match typical::read_table(&state.pasted) {
            Ok(points) => {
                state.points = points;
                state.pasted.clear();
                state.pasted_why = None;
            }
            Err(why) => state.pasted_why = Some(why),
        }
    }
    if let Some(why) = &state.pasted_why {
        ui.colored_label(crate::theme::ui_palette().error, why);
    }
}

/// The points of the maker's curve. True when the project has to keep the station as it is now.
fn points(
    ui: &mut egui::Ui,
    typed: &mut Vec<(f64, f64)>,
    station: &mut Station,
    marks: &mut Marks,
) -> bool {
    let pal = crate::theme::ui_palette();
    let used = !station.sizes.curve().is_empty();
    ui.label(if used {
        "The station uses these points."
    } else {
        "The station uses a planning curve. Read two or more points off the curve of the pump at full speed, from the head without flow to the largest flow."
    });
    let mut remove = None;
    egui::Grid::new("pump_curves_sheet").show(ui, |ui| {
        for (i, (q, h)) in typed.iter_mut().enumerate() {
            ui.add(NumberField::new(q).range(0.0..=1e5).unit("m³/h"));
            ui.add(NumberField::new(h).range(0.0..=2000.0).unit("m"));
            if ui.button("Remove").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        typed.remove(i);
    }
    let fitted = pump_set::fit(typed);
    let mut keep = false;
    ui.horizontal_wrapped(|ui| {
        let add = ui.button("Add point");
        if add.clicked() {
            typed.push(
                typed
                    .last()
                    .copied()
                    .unwrap_or((0.0, station.set.h0.round())),
            );
        }
        marks.push(("pump_curves.add", add, "Add point"));
        let changed = *typed != *station.sizes.curve();
        let take = ui.add_enabled(
            fitted.is_ok() && changed,
            egui::Button::new("Use these points"),
        );
        if take.clicked() {
            station.sizes.curve().clone_from(typed);
            keep = true;
        }
        marks.push(("pump_curves.use", take, "Use these points"));
        if used && ui.button("Back to the planning curve").clicked() {
            typed.clear();
            station.sizes.curve().clear();
            keep = true;
        }
    });
    match fitted {
        Ok((_, off)) => {
            ui.weak(format!(
                "A smooth curve goes through the points, at most {off:.1} m beside one"
            ));
        }
        Err(why) if typed.len() > 1 => {
            ui.colored_label(pal.error, why);
        }
        Err(_) => {}
    }
    keep
}
