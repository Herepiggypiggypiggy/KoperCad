//! The "Power quality" tab of the Calculations window: the harmonic current
//! of rectifier drives and the neutral rule for third harmonics. The numbers
//! come from [`novo_checks::power_quality`]; this file only draws.

use eframe::egui;
use novo_checks::power_quality::{FrontEnd, harmonics, neutral};

/// What the user types on the tab.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct PowerQualityForm {
    pub drive_a: f64,
    pub front_end: FrontEnd,
    pub linear_a: f64,
    pub phase_a: f64,
    pub third_pct: f64,
}

impl Default for PowerQualityForm {
    fn default() -> Self {
        PowerQualityForm {
            drive_a: 10.0,
            front_end: FrontEnd::SixPulse,
            linear_a: 20.0,
            phase_a: 39.0,
            third_pct: 20.0,
        }
    }
}

fn amps(ui: &mut egui::Ui, label: &str, value: &mut f64) {
    ui.label(label);
    ui.add(
        egui::DragValue::new(value)
            .range(0.0..=10_000.0)
            .speed(0.5)
            .suffix(" A"),
    );
    ui.end_row();
}

pub(in crate::app) fn tab(
    ui: &mut egui::Ui,
    form: &mut PowerQualityForm,
    copy: &mut Option<String>,
) {
    let mut text = String::from("Power quality (estimate)\n");
    ui.heading("Harmonic current of drives");
    egui::Grid::new("pq_harmonics")
        .num_columns(2)
        .show(ui, |ui| {
            amps(ui, "Drive input current (fundamental)", &mut form.drive_a);
            ui.label("Drive input stage");
            egui::ComboBox::from_id_salt("pq_front_end")
                .selected_text(form.front_end.label())
                .show_ui(ui, |ui| {
                    for f in FrontEnd::ALL {
                        ui.selectable_value(&mut form.front_end, f, f.label());
                    }
                });
            ui.end_row();
            amps(ui, "Other load current (sinusoidal)", &mut form.linear_a);
        });
    let (mid, low, high) = form.front_end.typical_thdi_pct();
    ui.weak(format!(
        "Typical THDi of this input stage: {mid:.0} % (usually {low:.0} to {high:.0} %). The maker's data sheet has the real figure."
    ));
    match harmonics(form.drive_a, form.front_end, form.linear_a) {
        Some(h) => {
            let line = format!(
                "THDi at the supply about {:.0} %: {:.1} A harmonic, {:.1} A rms in the cable",
                h.thdi_pct, h.harmonic_a, h.rms_a
            );
            ui.label(&line);
            text.push_str(&format!(
                "Drives {} A, {}; other load {} A\n{line}\n",
                form.drive_a,
                form.front_end.label(),
                form.linear_a
            ));
        }
        None => {
            ui.weak("Enter a current to see the figures.");
        }
    }
    ui.weak("Currents are added without their phase angles.");

    ui.separator();
    ui.heading("Neutral with third harmonics");
    egui::Grid::new("pq_neutral").num_columns(2).show(ui, |ui| {
        amps(ui, "Phase current", &mut form.phase_a);
        ui.label("Third harmonic in the phase current");
        ui.add(
            egui::DragValue::new(&mut form.third_pct)
                .range(0.0..=100.0)
                .speed(0.5)
                .suffix(" %"),
        );
        ui.end_row();
    });
    match neutral(form.phase_a, form.third_pct) {
        Some(n) => {
            let on = if n.sized_on_neutral {
                "neutral"
            } else {
                "phase"
            };
            let line = format!(
                "Neutral current {:.1} A. Size on the {on} current, factor {}: the cable's three-conductor rating must reach {:.1} A",
                n.neutral_a, n.factor, n.required_rating_a
            );
            ui.label(&line);
            text.push_str(&format!(
                "Phase {} A, third harmonic {} %\n{line}\n",
                form.phase_a, form.third_pct
            ));
        }
        None => {
            ui.weak("Enter a phase current to see the figures.");
        }
    }
    ui.weak("NEN 1010 (IEC 60364-5-52) table 52.E.1: four- and five-core cables, balanced load.");
    if ui.button("Copy as text").clicked() {
        *copy = Some(text);
    }
}
