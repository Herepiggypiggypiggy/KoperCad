//! The "Power quality" tab of the Calculations window: the harmonic current
//! of rectifier drives and the neutral rule for third harmonics. The numbers
//! come from [`novo_checks::power_quality`]; this file only draws.

use eframe::egui;
use novo_checks::power_quality::{
    FrontEnd, Resonance, ct_burden, detuned, harmonics, neutral, parallel_resonance,
    project_drives, transformer_fault_mva,
};
use novo_core::Project;

/// What the user types on the tab.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct PowerQualityForm {
    pub drive_a: f64,
    pub front_end: FrontEnd,
    pub linear_a: f64,
    pub phase_a: f64,
    pub third_pct: f64,
    pub ct_secondary_a: f64,
    pub ct_length_m: f64,
    pub ct_section_mm2: f64,
    pub ct_instruments_va: f64,
    pub ct_rated_va: f64,
    pub transformer_kva: f64,
    pub uk_pct: f64,
    pub bank_kvar: f64,
    pub reactor_pct: f64,
}

impl Default for PowerQualityForm {
    fn default() -> Self {
        PowerQualityForm {
            drive_a: 10.0,
            front_end: FrontEnd::SixPulse,
            linear_a: 20.0,
            phase_a: 39.0,
            third_pct: 20.0,
            ct_secondary_a: 5.0,
            ct_length_m: 10.0,
            ct_section_mm2: 2.5,
            ct_instruments_va: 1.0,
            ct_rated_va: 5.0,
            transformer_kva: 630.0,
            uk_pct: 6.0,
            bank_kvar: 100.0,
            reactor_pct: 0.0,
        }
    }
}

fn number_row(ui: &mut egui::Ui, label: &str, value: &mut f64, suffix: &str) {
    ui.label(label);
    ui.add(
        egui::DragValue::new(value)
            .range(0.0..=10_000.0)
            .speed(0.25)
            .suffix(suffix),
    );
    ui.end_row();
}

fn current_transformer(ui: &mut egui::Ui, form: &mut PowerQualityForm, text: &mut String) {
    ui.heading("Metering current transformer");
    egui::Grid::new("pq_ct").num_columns(2).show(ui, |ui| {
        ui.label("Secondary current");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut form.ct_secondary_a, 1.0, "1 A");
            ui.selectable_value(&mut form.ct_secondary_a, 5.0, "5 A");
        });
        ui.end_row();
        number_row(ui, "Lead length, one way", &mut form.ct_length_m, " m");
        number_row(ui, "Lead cross-section", &mut form.ct_section_mm2, " mm²");
        number_row(ui, "Instruments", &mut form.ct_instruments_va, " VA");
        number_row(
            ui,
            "Rated burden of the transformer",
            &mut form.ct_rated_va,
            " VA",
        );
    });
    match ct_burden(
        form.ct_secondary_a,
        form.ct_length_m,
        form.ct_section_mm2,
        form.ct_instruments_va,
        form.ct_rated_va,
    ) {
        Some(b) => {
            let verdict = if b.loading_pct > 100.0 {
                "above the rating: the accuracy class is not met"
            } else if b.loading_pct < 25.0 {
                "within the rating, but low: check the maker's lower limit for the class"
            } else {
                "within the rating"
            };
            let line = format!(
                "Leads {:.2} VA, total {:.2} VA ({:.0} % of rated): {verdict}",
                b.lead_va, b.total_va, b.loading_pct
            );
            ui.label(&line);
            let longest = b.longest_m.map_or_else(
                || "The instruments alone are above the rated burden".to_owned(),
                |m| format!("Longest lead within the rating: {m:.0} m one way"),
            );
            ui.weak(&longest);
            text.push_str(&format!(
                "Current transformer {} A secondary, {} m of {} mm², instruments {} VA, rated {} VA\n{line}\n{longest}\n",
                form.ct_secondary_a,
                form.ct_length_m,
                form.ct_section_mm2,
                form.ct_instruments_va,
                form.ct_rated_va
            ));
        }
        None => {
            ui.weak("Enter a section and a rated burden to see the figures.");
        }
    }
    ui.weak("Copper at 40 °C, lead reactance left out. Never open the secondary of a current transformer while current flows (NEN 1010 557.5: no breaking device in it).");
}

fn where_it_is(r: Resonance) -> String {
    let near = r.near.map_or_else(
        || "clear of harmonics 5, 7, 11 and 13".to_owned(),
        |n| format!("near harmonic {n}"),
    );
    format!("order {:.1} ({:.0} Hz), {near}", r.order, r.hz)
}

fn capacitor_bank(ui: &mut egui::Ui, form: &mut PowerQualityForm, text: &mut String) {
    ui.heading("Capacitor bank resonance");
    egui::Grid::new("pq_bank").num_columns(2).show(ui, |ui| {
        number_row(ui, "Transformer", &mut form.transformer_kva, " kVA");
        number_row(ui, "Short-circuit voltage uk", &mut form.uk_pct, " %");
        number_row(ui, "Capacitor bank", &mut form.bank_kvar, " kvar");
        number_row(
            ui,
            "Series reactor (0 for none)",
            &mut form.reactor_pct,
            " %",
        );
    });
    let mut lines = Vec::new();
    if form.reactor_pct > 0.0 {
        if let Some(d) = detuned(form.reactor_pct, 50.0) {
            lines.push(format!(
                "Reactor and capacitor tune to {}",
                where_it_is(d.tuned)
            ));
            lines.push(format!(
                "The capacitor sees {:.1} % of the mains voltage: rate it for that",
                d.capacitor_voltage_pct
            ));
        }
    } else if let Some(r) = transformer_fault_mva(form.transformer_kva, form.uk_pct)
        .and_then(|s| parallel_resonance(s, form.bank_kvar, 50.0))
    {
        lines.push(format!("Bank and supply resonate at {}", where_it_is(r)));
        if r.near.is_some() {
            lines.push(
                "A detuned bank (series reactor) or another bank size moves it away".to_owned(),
            );
        }
    }
    if lines.is_empty() {
        ui.weak("Enter a transformer and a bank to see the figures.");
    }
    for line in &lines {
        ui.label(line);
    }
    if !lines.is_empty() {
        text.push_str(&format!(
            "Capacitor bank {} kvar on {} kVA, uk {} %, reactor {} %\n{}\n",
            form.bank_kvar,
            form.transformer_kva,
            form.uk_pct,
            form.reactor_pct,
            lines.join("\n")
        ));
    }
    ui.weak("An estimate at 50 Hz: only the transformer limits the fault power, cables and the grid are left out, and \"near\" means within 10 % of the order.");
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

/// Fills the drive current from the drives drawn in the project.
fn from_project(ui: &mut egui::Ui, project: &Project, form: &mut PowerQualityForm, voltage: f64) {
    let found = project_drives(project, voltage);
    let button = ui.add_enabled(
        !found.drives.is_empty(),
        egui::Button::new(format!("Use the project's drives ({})", found.drives.len())),
    );
    if button.clicked() {
        form.drive_a = found.input_a;
    }
    for (tag, a, estimated) in &found.drives {
        let how = if *estimated {
            " (estimated from its power)"
        } else {
            ""
        };
        ui.weak(format!("{tag}: {a:.1} A{how}"));
    }
    if !found.unknown.is_empty() {
        ui.weak(format!(
            "Not counted, no input current or power: {}",
            found.unknown.join(", ")
        ));
    }
}

pub(in crate::app) fn tab(
    ui: &mut egui::Ui,
    project: &Project,
    voltage: f64,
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
    from_project(ui, project, form, voltage);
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
    ui.separator();
    current_transformer(ui, form, &mut text);
    ui.separator();
    capacitor_bank(ui, form, &mut text);
    if ui.button("Copy as text").clicked() {
        *copy = Some(text);
    }
}
