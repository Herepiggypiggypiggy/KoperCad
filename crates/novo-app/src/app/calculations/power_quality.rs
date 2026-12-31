//! The Power quality tab of the Calculations window (Check > Calculations): drive harmonics, the burden on a
//! metering current transformer and a power factor correction bank against the supply. The numbers come from
//! [`novo_checks::calc::power_quality`]; this file holds the inputs and draws the results.
//!
//! The inputs live in the window, not in the project: drives, meters and capacitor banks are not in the data
//! model. Every result is an estimate, and no harmonic, capacitor or transformer standard is checked.

use std::fmt::Write as _;

use eframe::egui;
use novo_checks::calc::mechanical::Verdict;
use novo_checks::calc::power_quality::{
    Bank, BankKind, BankResult, CtLoop, CtResult, FrontEnd, bank, ct_burden, distortion, neutral,
    project_drives, supply_ratio,
};
use novo_core::Project;

use super::mechanical::{drag, fmt, result_line, row};
use crate::app::model_labels::{Model, badge};

/// What the tab remembers between frames.
#[derive(Debug, Clone)]
pub(in crate::app) struct PowerState {
    drive_a: f64,
    demand_a: f64,
    /// Short-circuit current, kA; zero takes the supply's from Electrical inputs.
    isc_ka: f64,
    front_end: FrontEnd,
    /// Design current of a phase and the third harmonic in it, for the neutral.
    phase_a: f64,
    third_pct: f64,
    ct: CtLoop,
    bank: Bank,
}

impl Default for PowerState {
    fn default() -> Self {
        PowerState {
            drive_a: 60.0,
            demand_a: 250.0,
            isc_ka: 0.0,
            front_end: FrontEnd::Reactor5,
            phase_a: 39.0,
            third_pct: 20.0,
            ct: CtLoop {
                primary_a: 100.0,
                secondary_a: 5.0,
                load_a: 60.0,
                run_m: 20.0,
                cross_section_mm2: 2.5,
                meter_va: 0.5,
                rated_va: 5.0,
            },
            bank: Bank {
                kind: BankKind::Standard,
                kvar: 50.0,
                volts: 400.0,
                hz: 50.0,
                isc_ka: 10.0,
                lowest_harmonic: 5,
            },
        }
    }
}

impl PowerState {
    /// The short-circuit current in use: the typed one, else the supply's.
    fn isc(&self, supply_ka: Option<f64>) -> f64 {
        if self.isc_ka > 0.0 {
            self.isc_ka
        } else {
            supply_ka.unwrap_or(0.0)
        }
    }

    fn bank_input(&self, supply_ka: Option<f64>) -> Bank {
        Bank {
            isc_ka: self.isc(supply_ka),
            ..self.bank
        }
    }
}

const NO_ISC: &str = "Enter the short-circuit current, or set the supply's in Electrical inputs.";

fn ranged((lo, hi): (f64, f64), unit: &str) -> String {
    format!("{} to {} {unit}", fmt(lo), fmt(hi))
}

fn harmonic_lines(s: &PowerState, supply_ka: Option<f64>) -> Vec<(Verdict, String)> {
    let Some(d) = distortion(s.front_end, s.drive_a, s.demand_a) else {
        return vec![(
            Verdict::Note,
            "Enter the drive current and the maximum demand current.".into(),
        )];
    };
    let mut out = vec![(
        Verdict::Note,
        format!(
            "{}: harmonic current {}, TDD {} of the demand current, true RMS current of the drives {}",
            s.front_end.label(),
            ranged(d.harmonic_a, "A"),
            ranged(d.tdd_percent, "%"),
            ranged(d.rms_a, "A"),
        ),
    )];
    out.push((
        Verdict::Note,
        match supply_ratio(s.isc(supply_ka), s.demand_a) {
            Some(r) => format!(
                "Supply ratio Isc / IL is {}: a larger ratio is a stiffer supply, with less voltage distortion for the same current",
                fmt(r)
            ),
            None => format!("Supply ratio not calculated. {NO_ISC}"),
        },
    ));
    out
}

fn neutral_lines(phase_a: f64, third_pct: f64) -> Vec<(Verdict, String)> {
    let Some(n) = neutral(phase_a, third_pct) else {
        return vec![(Verdict::Note, "Enter a phase current.".into())];
    };
    let on = if n.sized_on_neutral {
        "neutral"
    } else {
        "phase"
    };
    vec![(
        Verdict::Note,
        format!(
            "Neutral current {} A. Size on the {on} current, factor {}: the cable's three-conductor rating must reach {} A",
            fmt(n.neutral_a),
            n.factor,
            fmt(n.required_rating_a)
        ),
    )]
}

fn ct_lines(l: &CtLoop) -> Vec<(Verdict, String)> {
    let Some(r): Option<CtResult> = ct_burden(l) else {
        return vec![(
            Verdict::Note,
            "Enter the transformer's ratio and the cable.".into(),
        )];
    };
    let mut out = vec![(
        Verdict::Note,
        format!(
            "Secondary current now {} A. Cable {} ohm, {} VA at {} A",
            fmt(r.secondary_now_a),
            fmt(r.wire_ohm),
            fmt(r.wire_va),
            fmt(l.secondary_a),
        ),
    )];
    out.push(match r.used_percent {
        Some(p) if p <= 100.0 => (
            Verdict::Pass,
            format!(
                "Burden {} VA with the meter, {} % of the rated {} VA",
                fmt(r.total_va),
                fmt(p),
                fmt(l.rated_va)
            ),
        ),
        Some(p) => (
            Verdict::Fail,
            format!(
                "Burden {} VA with the meter is {} % of the rated {} VA: use a thicker or shorter cable, a 1 A secondary or a larger transformer",
                fmt(r.total_va),
                fmt(p),
                fmt(l.rated_va)
            ),
        ),
        None => (
            Verdict::Note,
            format!(
                "Burden {} VA with the meter. Read the rated burden on the transformer's data sheet and enter it",
                fmt(r.total_va)
            ),
        ),
    });
    out
}

fn bank_lines(b: &Bank) -> Vec<(Verdict, String)> {
    let Some(r): Option<BankResult> = bank(b) else {
        return vec![(Verdict::Note, NO_ISC.into())];
    };
    let mut out = vec![(
        Verdict::Note,
        format!(
            "Bank current {} A; long-time breaker setting about {} A ({} x, a typical factor for this kind)",
            fmt(r.current_a),
            fmt(r.long_time_a),
            b.kind.long_time_factor()
        ),
    )];
    if let Some(h) = r.resonance_order {
        out.push(match r.near {
            Some(o) => (
                Verdict::Fail,
                format!(
                    "Resonates with the supply at order {h:.2} ({:.0} Hz), near the {o}th harmonic: use a detuned bank or a filter",
                    h * b.hz
                ),
            ),
            None => (
                Verdict::Note,
                format!(
                    "Resonates with the supply ({} MVA) at order {h:.2} ({:.0} Hz), not near the 5th, 7th, 11th or 13th. A change of supply or bank step moves it",
                    fmt(r.ssc_mva),
                    h * b.hz
                ),
            ),
        });
    }
    if let Some(t) = r.tuning_order {
        out.push((
            if r.tuned_too_high { Verdict::Fail } else { Verdict::Pass },
            format!(
                "Tuned to order {t:.2} ({:.0} Hz), {} the lowest harmonic present ({}). The capacitors see about {:.0} V",
                t * b.hz,
                if r.tuned_too_high { "not below" } else { "below" },
                b.lowest_harmonic,
                r.capacitor_volts
            ),
        ));
    }
    out
}

pub(in crate::app) fn power_text(s: &PowerState, supply_ka: Option<f64>) -> String {
    let mut out = String::from("Power quality estimates (typical values, not a measurement)\n");
    for (title, lines) in [
        ("Drive harmonics", harmonic_lines(s, supply_ka)),
        (
            "Neutral with third harmonics",
            neutral_lines(s.phase_a, s.third_pct),
        ),
        ("Metering current transformer", ct_lines(&s.ct)),
        (
            "Power factor correction bank",
            bank_lines(&s.bank_input(supply_ka)),
        ),
    ] {
        let _ = writeln!(out, "{title}:");
        for (_, line) in lines {
            let _ = writeln!(out, "  {line}");
        }
    }
    out
}

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, add);
    ui.add_space(4.0);
}

fn show(ui: &mut egui::Ui, lines: Vec<(Verdict, String)>) {
    for (v, t) in lines {
        result_line(ui, v, t);
    }
}

/// Fills the drive current from the drives drawn in the project.
fn from_project(ui: &mut egui::Ui, project: &Project, s: &mut PowerState, voltage: f64) {
    let found = project_drives(project, voltage);
    let button = ui.add_enabled(
        !found.drives.is_empty(),
        egui::Button::new(format!("Use the project's drives ({})", found.drives.len())),
    );
    if button.clicked() {
        s.drive_a = found.input_a;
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
    s: &mut PowerState,
    supply_ka: Option<f64>,
    copy: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        badge(ui, Model::PowerQuality);
        if ui.button("Copy as text").clicked() {
            *copy = Some(power_text(s, supply_ka));
        }
    });

    ui.add_space(6.0);
    ui.strong("Drive harmonics");
    grid(ui, "pq_harmonics", |ui| {
        row(
            ui,
            "Drive current",
            "Fundamental input current of all drives together at their load, added as they are.",
            |ui| drag(ui, &mut s.drive_a, "A", 0.0, 10_000.0, 1.0),
        );
        row(
            ui,
            "Maximum demand current",
            "The largest current the installation draws at the point of common coupling.",
            |ui| drag(ui, &mut s.demand_a, "A", 0.0, 20_000.0, 5.0),
        );
        row(
            ui,
            "Short-circuit current",
            "At the same point. Zero takes the supply's value from Electrical inputs.",
            |ui| drag(ui, &mut s.isc_ka, "kA", 0.0, 200.0, 0.5),
        );
        row(ui, "Front end", "", |ui| {
            novo_theme::kit::dropdown_of(
                ui,
                "pq_front_end",
                &mut s.front_end,
                &FrontEnd::ALL.map(|f| (f, f.label())),
            );
        });
    });
    from_project(ui, project, s, voltage);
    show(ui, harmonic_lines(s, supply_ka));
    egui::Grid::new("pq_ladder")
        .num_columns(3)
        .striped(true)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            ui.strong("Front end");
            ui.strong("Typical THDi");
            ui.strong("TDD here");
            ui.end_row();
            for f in FrontEnd::ALL {
                ui.label(f.label());
                ui.label(ranged(f.typical_thdi_percent(), "%"));
                ui.label(
                    distortion(f, s.drive_a, s.demand_a)
                        .map_or_else(|| "-".into(), |d| ranged(d.tdd_percent, "%")),
                );
                ui.end_row();
            }
        });
    crate::app::window_help::add(
        ui.ctx(),
        "Full-load figures from makers' application guides. Voltage distortion and the limits of IEEE 519 or IEC 61000 are not checked.",
    );

    ui.add_space(10.0);
    ui.strong("Neutral with third harmonics");
    grid(ui, "pq_neutral", |ui| {
        row(
            ui,
            "Phase current",
            "The design current of one phase.",
            |ui| drag(ui, &mut s.phase_a, "A", 0.0, 10_000.0, 1.0),
        );
        row(
            ui,
            "Third harmonic",
            "Its share of the phase current.",
            |ui| drag(ui, &mut s.third_pct, "%", 0.0, 100.0, 0.5),
        );
    });
    show(ui, neutral_lines(s.phase_a, s.third_pct));
    crate::app::window_help::add(
        ui.ctx(),
        "NEN 1010 (IEC 60364-5-52) table 52.E.1: four- and five-core cables, balanced load, the neutral of the same section as the phases.",
    );

    ui.add_space(10.0);
    ui.strong("Metering current transformer");
    grid(ui, "pq_ct", |ui| {
        row(ui, "Primary rating", "", |ui| {
            drag(ui, &mut s.ct.primary_a, "A", 1.0, 10_000.0, 5.0)
        });
        row(
            ui,
            "Secondary",
            "1 A loses far less in a long cable.",
            |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut s.ct.secondary_a, 5.0, "5 A");
                    ui.selectable_value(&mut s.ct.secondary_a, 1.0, "1 A");
                });
            },
        );
        row(ui, "Primary current now", "", |ui| {
            drag(ui, &mut s.ct.load_a, "A", 0.0, 10_000.0, 1.0)
        });
        row(ui, "Distance to the meter", "One way.", |ui| {
            drag(ui, &mut s.ct.run_m, "m", 0.0, 1000.0, 1.0)
        });
        row(ui, "Cable", "Copper cross-section.", |ui| {
            drag(ui, &mut s.ct.cross_section_mm2, "mm²", 0.5, 25.0, 0.5)
        });
        row(ui, "Meter burden", "From the meter's data sheet.", |ui| {
            drag(ui, &mut s.ct.meter_va, "VA", 0.0, 50.0, 0.1)
        });
        row(
            ui,
            "Rated burden",
            "From the transformer's data sheet. Zero means not known.",
            |ui| drag(ui, &mut s.ct.rated_va, "VA", 0.0, 100.0, 0.5),
        );
    });
    show(ui, ct_lines(&s.ct));
    crate::app::window_help::add(
        ui.ctx(),
        "Never open the secondary while current flows, and put no fuse or breaker in it (NEN 1010 557.5). The accuracy class is not checked.",
    );

    ui.add_space(10.0);
    ui.strong("Power factor correction bank");
    grid(ui, "pq_bank", |ui| {
        row(ui, "Kind", "", |ui| {
            novo_theme::kit::dropdown_of(
                ui,
                "pq_bank_kind",
                &mut s.bank.kind,
                &BankKind::ALL.map(|k| (k, k.label())),
            );
        });
        row(ui, "Bank power", "", |ui| {
            drag(ui, &mut s.bank.kvar, "kvar", 0.0, 10_000.0, 5.0)
        });
        row(ui, "Voltage", "Between lines.", |ui| {
            drag(ui, &mut s.bank.volts, "V", 100.0, 1000.0, 5.0)
        });
        row(
            ui,
            "Lowest harmonic present",
            "3 where many single-phase electronic loads share the supply, else 5.",
            |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut s.bank.lowest_harmonic, 3, "3rd");
                    ui.selectable_value(&mut s.bank.lowest_harmonic, 5, "5th");
                });
            },
        );
    });
    show(ui, bank_lines(&s.bank_input(supply_ka)));
    crate::app::window_help::add(
        ui.ctx(),
        "Uses the short-circuit current above. Do not fit capacitors at motors that reverse, inch or brake against the supply.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_inputs_calculate_and_copy_as_text() {
        let s = PowerState::default();
        let text = power_text(&s, Some(10.0));
        for part in ["TDD", "Burden", "Bank current 72", "order"] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }

    #[test]
    fn without_a_short_circuit_current_it_asks_for_one() {
        let text = power_text(&PowerState::default(), None);
        assert!(text.contains("Electrical inputs"), "{text}");
    }
}
