//! The "Energy" tab of the Calculations window (Check > Calculations > Energy): kWh per year of
//! each motor from its plate power, efficiency and load profile, the standby draw of the devices
//! that state one, reactive power and the capacitor bank for a target power factor, and a pump
//! on a throttle against the same pump on a drive. The numbers come from
//! [`novo_checks::energy`]; this file reads the project and draws. A model, never a
//! measurement: every typical value is marked `~`.

use eframe::egui;
use novo_checks::energy::{
    self, EnergySheet, IDLE_HOURS, MotorEnergy, PRICE_PER_KWH, correction_kvar, drive_case,
};
use novo_core::{DeviceId, Project, Value};

use crate::app::model_labels::{Model, badge};

/// What the user chooses on the tab; the motors and hours come from the project.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct EnergyForm {
    /// Power factor the capacitor bank must reach.
    pub target_pf: f64,
    /// Share of the pump head that does not fall with the flow, percent.
    pub static_head_pct: f64,
    /// Losses of the drive, percent of its output.
    pub drive_loss_pct: f64,
    /// Price of the drive, in the project's currency, for the payback.
    pub drive_price: f64,
    /// The motor the drive comparison is made for.
    pub pick: Option<DeviceId>,
    price_text: String,
    idle_text: String,
}

impl Default for EnergyForm {
    fn default() -> Self {
        EnergyForm {
            target_pf: 0.95,
            static_head_pct: 20.0,
            drive_loss_pct: 3.0,
            drive_price: 0.0,
            pick: None,
            price_text: String::new(),
            idle_text: String::new(),
        }
    }
}

/// A change to the project's energy keys the window asks for.
pub(in crate::app) type Edit = (&'static str, Option<Value>);

const HELP: &str = "Input power is the shaft power over the efficiency, energy is power times the hours of the load profile. Type the efficiency, the power factor and the load profile (hours@percent) of a motor in the Inspector, under Calculation inputs. What you do not state is a typical value for the size, marked ~. Standby is the Standby power row of any device, counted over the hours the machine is stopped.";

fn kwh(v: f64) -> String {
    // A sum of nothing is -0.0 in floating point; show it as 0.
    let v = if v.abs() < 0.5 { 0.0 } else { v };
    format!("{v:.0}")
}

fn tilde(stated: bool) -> &'static str {
    if stated { "" } else { "~" }
}

fn number_text(v: Option<f64>) -> String {
    v.map_or_else(String::new, |v| {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    })
}

/// A text field for a project key: shows the stored number, commits on Enter or focus loss.
fn project_field(
    ui: &mut egui::Ui,
    id: &str,
    buffer: &mut String,
    stored: Option<f64>,
    hint: &str,
    key: &'static str,
    edits: &mut Vec<Edit>,
) {
    let eid = egui::Id::new(("energy_field", id));
    if !crate::app::inspector::still_typing(ui.ctx(), eid) {
        *buffer = number_text(stored);
    }
    let r = ui.add(
        egui::TextEdit::singleline(buffer)
            .id(eid)
            .hint_text(hint)
            .desired_width(110.0),
    );
    crate::app::inspector::select_whole_value(ui, &r, buffer);
    if r.lost_focus() {
        let t = buffer.trim().replace(',', ".");
        if t.is_empty() {
            if stored.is_some() {
                edits.push((key, None));
            }
        } else if let Ok(v) = t.parse::<f64>()
            && v.is_finite()
            && v >= 0.0
            && Some(v) != stored
        {
            edits.push((key, Some(Value::Float(v))));
        }
    }
}

pub(in crate::app) fn tab(
    ui: &mut egui::Ui,
    project: &Project,
    form: &mut EnergyForm,
    copy: &mut Option<String>,
) -> Vec<Edit> {
    let sheet = energy::energy_sheet(project);
    let mut edits = Vec::new();
    ui.horizontal(|ui| {
        ui.label("Energy per year");
        badge(ui, Model::Energy);
        crate::app::dialog_ui::help(ui, HELP);
    });
    let props = &project.info().properties;
    let stored = |key: &str| match props.get(key) {
        Some(Value::Float(f)) => Some(*f),
        Some(Value::Int(i)) => Some(*i as f64),
        _ => None,
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Price per kWh");
        let (mut buf, mut idle) = (
            std::mem::take(&mut form.price_text),
            std::mem::take(&mut form.idle_text),
        );
        project_field(
            ui,
            "price",
            &mut buf,
            stored(PRICE_PER_KWH),
            "e.g. 0.22",
            PRICE_PER_KWH,
            &mut edits,
        );
        ui.add_space(12.0);
        ui.label("Hours stopped per year");
        project_field(
            ui,
            "idle",
            &mut idle,
            stored(IDLE_HOURS),
            &format!("{:.0}", sheet.idle_hours),
            IDLE_HOURS,
            &mut edits,
        );
        form.price_text = buf;
        form.idle_text = idle;
        if !sheet.idle_stated {
            ui.weak("(8760 h minus the longest load profile)");
        }
    });
    ui.add_space(4.0);
    if sheet.motors.is_empty() && sheet.standby.is_empty() {
        ui.label(
            "No motor with a power is drawn. Give a motor its power (power_kw) and, in the Inspector, a load profile such as 4000@100 to see its kWh per year.",
        );
        return edits;
    }
    motors_table(ui, &sheet);
    standby_table(ui, &sheet);
    totals(ui, &sheet);
    ui.separator();
    reactive(ui, &sheet, form);
    ui.separator();
    drive(ui, &sheet, form);
    ui.separator();
    if ui.button("Copy the energy sheet as text").clicked() {
        *copy = Some(sheet_text(&sheet));
    }
    edits
}

fn motors_table(ui: &mut egui::Ui, sheet: &EnergySheet) {
    if sheet.motors.is_empty() {
        return;
    }
    ui.strong("Motors");
    egui::Grid::new("energy_motors")
        .striped(true)
        .num_columns(8)
        .show(ui, |ui| {
            for h in [
                "Motor",
                "Shaft kW",
                "Efficiency",
                "cos phi",
                "In kW",
                "Hours",
                "kWh/year",
                "Share",
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for m in &sheet.motors {
                ui.label(&m.tag);
                ui.label(format!("{:.2}", m.shaft_kw));
                ui.label(format!(
                    "{}{:.1} %",
                    tilde(m.efficiency_stated),
                    m.efficiency * 100.0
                ));
                ui.label(format!(
                    "{}{:.2}",
                    tilde(m.power_factor_stated),
                    m.power_factor
                ));
                ui.label(format!("{:.2}", m.input_kw));
                if let Some(e) = &m.profile_error {
                    ui.colored_label(crate::theme::ui_palette().warning, "profile?")
                        .on_hover_text(e);
                    ui.label("");
                } else if m.profile.is_empty() {
                    ui.weak("no profile");
                    ui.weak("0");
                } else {
                    ui.label(format!("{:.0}", m.run_hours));
                    ui.label(kwh(m.run_kwh));
                }
                ui.label(format!("{:.0} %", sheet.share(m.run_kwh).max(0.0) + 0.0));
                ui.end_row();
            }
        });
}

fn standby_table(ui: &mut egui::Ui, sheet: &EnergySheet) {
    if sheet.standby.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.strong("Standby");
    egui::Grid::new("energy_standby")
        .striped(true)
        .num_columns(4)
        .show(ui, |ui| {
            for h in ["Device", "Standby W", "kWh/year", "Share"] {
                ui.strong(h);
            }
            ui.end_row();
            for s in &sheet.standby {
                ui.label(&s.tag);
                ui.label(format!("{:.1}", s.watts));
                ui.label(kwh(s.kwh));
                ui.label(format!("{:.0} %", sheet.share(s.kwh).max(0.0) + 0.0));
                ui.end_row();
            }
        });
    ui.weak(format!(
        "Counted over {:.0} stopped hours a year.",
        sheet.idle_hours
    ));
}

fn totals(ui: &mut egui::Ui, sheet: &EnergySheet) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Total {} kWh per year", kwh(sheet.total_kwh())));
        ui.label(format!(
            "(running {}, standby {})",
            kwh(sheet.run_kwh()),
            kwh(sheet.standby_kwh())
        ));
        if let Some(c) = sheet.cost() {
            ui.label(format!("costing {c:.0} a year"));
        }
    });
}

fn weighted_pf(sheet: &EnergySheet) -> f64 {
    let (p, _, s) = sheet.plate_totals();
    if s > 0.0 { p / s } else { 1.0 }
}

fn reactive(ui: &mut egui::Ui, sheet: &EnergySheet, form: &mut EnergyForm) {
    if sheet.motors.is_empty() {
        return;
    }
    let (p, q, s) = sheet.plate_totals();
    ui.strong("Reactive power at the plate loads");
    ui.label(format!(
        "{p:.2} kW real, {q:.2} kvar reactive, {s:.2} kVA apparent: power factor {:.2} for all motors at their plate load together.",
        weighted_pf(sheet)
    ));
    ui.horizontal(|ui| {
        ui.label("Target power factor");
        ui.add(
            novo_theme::kit::NumberField::new(&mut form.target_pf)
                .range(0.5..=1.0)
                .step(0.005)
                .decimals(2)
                .width(60.0),
        );
        let pf = weighted_pf(sheet);
        let kvar = correction_kvar(p, pf, form.target_pf);
        if kvar > 0.0 {
            ui.label(format!(
                "a capacitor bank of about {kvar:.1} kvar lifts the plate loads to it"
            ));
        } else {
            ui.label("nothing to add: the power factor is already at the target");
        }
    });
}

fn pick_motor<'a>(sheet: &'a EnergySheet, form: &mut EnergyForm) -> Option<&'a MotorEnergy> {
    let usable: Vec<&MotorEnergy> = sheet
        .motors
        .iter()
        .filter(|m| !m.profile.is_empty())
        .collect();
    if form
        .pick
        .is_none_or(|d| !usable.iter().any(|m| m.device == d))
    {
        form.pick = usable.first().map(|m| m.device);
    }
    usable.into_iter().find(|m| Some(m.device) == form.pick)
}

fn drive(ui: &mut egui::Ui, sheet: &EnergySheet, form: &mut EnergyForm) {
    ui.strong("Pump or fan: throttle against a drive");
    let Some(m) = pick_motor(sheet, form).cloned() else {
        ui.label("Give a motor a load profile, where the percent is the flow, to compare a throttle valve with a drive.");
        return;
    };
    let choices: Vec<(Option<DeviceId>, String)> = sheet
        .motors
        .iter()
        .filter(|m| !m.profile.is_empty())
        .map(|m| (Some(m.device), m.tag.clone()))
        .collect();
    egui::Grid::new("energy_drive_form")
        .num_columns(4)
        .show(ui, |ui| {
            ui.label("Motor");
            novo_theme::kit::dropdown_of(ui, "energy_drive_motor", &mut form.pick, &choices);
            ui.label("Static head");
            ui.add(
                novo_theme::kit::NumberField::new(&mut form.static_head_pct)
                    .range(0.0..=100.0)
                    .unit("%"),
            );
            ui.end_row();
            ui.label("Drive losses");
            ui.add(
                novo_theme::kit::NumberField::new(&mut form.drive_loss_pct)
                    .range(0.0..=15.0)
                    .step(0.1)
                    .decimals(1)
                    .unit("%"),
            );
            ui.label("Drive price");
            ui.add(novo_theme::kit::NumberField::new(&mut form.drive_price).range(0.0..=1.0e7));
            ui.end_row();
        });
    let case = drive_case(
        m.shaft_kw,
        m.efficiency,
        &m.profile,
        form.static_head_pct / 100.0,
        form.drive_loss_pct / 100.0,
    );
    ui.label(format!(
        "{}: throttled {} kWh a year, on a drive {} kWh a year, difference {} kWh ({:.0} %).",
        m.tag,
        kwh(case.throttle_kwh),
        kwh(case.drive_kwh),
        kwh(case.saving_kwh()),
        if case.throttle_kwh > 0.0 {
            100.0 * case.saving_kwh() / case.throttle_kwh
        } else {
            0.0
        }
    ));
    if let Some(price) = sheet.price_per_kwh {
        let money = case.saving_kwh() * price;
        let mut line = format!("That is {money:.0} a year at the price per kWh.");
        if form.drive_price > 0.0 && money > 0.0 {
            line.push_str(&format!(
                " Simple payback of the drive: {:.1} years.",
                form.drive_price / money
            ));
        }
        ui.label(line);
    } else {
        ui.weak("Type a price per kWh above for the money and the payback.");
    }
    ui.weak(
        "The throttled pump follows a fixed pump curve, the drive follows the cube law with the static head; pump efficiency is held constant.",
    );
}

/// The sheet as plain text for the clipboard.
pub(in crate::app) fn sheet_text(sheet: &EnergySheet) -> String {
    let mut out = String::from("Energy per year (model; ~ is a typical value)\n");
    for m in &sheet.motors {
        out.push_str(&format!(
            "{}: {:.2} kW shaft, efficiency {}{:.1} %, {:.0} h, {} kWh\n",
            m.tag,
            m.shaft_kw,
            tilde(m.efficiency_stated),
            m.efficiency * 100.0,
            m.run_hours,
            kwh(m.run_kwh)
        ));
    }
    for s in &sheet.standby {
        out.push_str(&format!(
            "{}: standby {:.1} W, {} kWh\n",
            s.tag,
            s.watts,
            kwh(s.kwh)
        ));
    }
    out.push_str(&format!("Total: {} kWh per year\n", kwh(sheet.total_kwh())));
    out
}
