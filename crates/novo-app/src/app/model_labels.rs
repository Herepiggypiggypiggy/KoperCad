//! Honest labels on numbers that are a model, an estimate or a placeholder.
//!
//! One list says what each such number is, the short label it carries
//! wherever it is shown (window, report, PDF, export) and the full sentence.
//! The windows call [`badge`] and [`note`] so they look the same everywhere,
//! and Help > "About the numbers" shows the whole list. The release plan
//! (`release/v0.1-plan.md`, section 8) is the source of the rows.
//!
//! Where the user finds it: Help > About the numbers, and the label next to
//! each number it covers.

use eframe::egui;

/// A kind of number that is not exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    /// Cable and wire ampacity, rated currents of wires.
    Ampacity,
    /// PFHd, performance level, SIL.
    Pfhd,
    /// Heat, airflow and device temperatures.
    Heat,
    /// Motor start speed and current curve.
    MotorStart,
    /// Motor torque, current and speed on a variable-frequency drive.
    MotorFrequency,
    /// Wire lengths before routing.
    WireLength,
    /// Lengths of wires that end on the door or another surface.
    DoorWire,
    /// Verdicts of the standards checks.
    Standards,
    /// Busbar short-circuit force and deflection of rails and plates.
    Structural,
    /// Bar and cable impedance, skin and proximity effect, current sharing.
    Busbar,
    /// Drive harmonics, current transformer burden and capacitor banks.
    PowerQuality,
    /// Energy per year, standby, reactive power and drive savings.
    Energy,
}

/// One row of the "About the numbers" page.
pub(crate) struct Row {
    pub model: Model,
    /// What the number is.
    pub number: &'static str,
    /// Short label shown next to the number.
    pub label: &'static str,
    /// The full sentence: what is modelled, what is not.
    pub text: &'static str,
    /// Where the label appears.
    pub shown: &'static str,
}

/// Every number the product labels, in the order of the page.
pub(crate) const ROWS: [Row; 12] = [
    Row {
        model: Model::Ampacity,
        number: "Cable and wire ampacity, voltage drop tables",
        label: "planning value",
        text: "Ampacity and derating tables are planning values from published knowledge, not checked against the licensed standard text. Confirm the clause in your copy before relying on a number.",
        shown: "Issues (thin wire, cable rating), Calculations, Standards check and its report",
    },
    Row {
        model: Model::Pfhd,
        number: "PFHd, performance level",
        label: "model, not exact",
        text: "PFHd for categories 2 to 4 is a closed-form estimate, not ISO 13849-1 Table K.1, except where the inputs are a Table K.1 row held here (47 or 100 years, DCavg 60, 90 or 99 percent). Check functions that matter with SISTEMA or the standard.",
        shown: "Safety calculation, Safety functions, safety report PDF",
    },
    Row {
        model: Model::Heat,
        number: "Heat, airflow, device temperatures",
        label: "model, not validated",
        text: "A physical model with a stated accuracy. The enclosure result is not yet validated against IEC 60890 or a measurement. With a fan the heat balance is only good to about 3 % on one window. The heat-up time with wall and plate mass is a lumped model (one air temperature, devices as one lump); the animation frames have no wall mass.",
        shown: "Cabinet Heat view, 3D heat, heat legend and probe, Heat-up strip (wall and plate mass line)",
    },
    Row {
        model: Model::MotorStart,
        number: "Motor start speed and current",
        label: "estimated",
        text: "Estimated from the nameplate with a standard induction-motor model. The first-cycle inrush peak and the spike when a star-delta starter re-closes are not shown.",
        shown: "Simulate motor start window",
    },
    Row {
        model: Model::MotorFrequency,
        number: "Motor torque, current and speed at variable frequency",
        label: "model, fitted to nameplate",
        text: "An equivalent circuit fitted to the nameplate, run at other frequencies with reactances scaled by frequency and the voltage from the V/f law. The breakdown torque is exact for that circuit; the circuit is not a measured motor. No flux transients, no harmonics from the drive, no saturation unless entered.",
        shown: "Simulate > Motor at variable frequency",
    },
    Row {
        model: Model::WireLength,
        number: "Wire lengths before routing",
        label: "~ estimate",
        text: "Until devices are placed and wires routed, a length is the distance on the schematic plus the service loops. Measure on the plate.",
        shown: "Wire list, cut list, bench output (marked ~)",
    },
    Row {
        model: Model::DoorWire,
        number: "Lengths of wires to the door",
        label: "~ door, no gap",
        text: "The length on the door leaves out the distance between plate and door and the hinge loop. Add them when you cut the wire.",
        shown: "Wire list, cut list, bench output (marked ~)",
    },
    Row {
        model: Model::Standards,
        number: "Standards checks (IEC 60204-1, NFPA 79, UL 508A)",
        label: "subset, not a certification",
        text: "Rule checks on the model that cover a subset of the standard. A pass is not a certification; the engineer certifies.",
        shown: "Standards check, its report and PDF footer",
    },
    Row {
        model: Model::Structural,
        number: "Busbar short-circuit force, rail and plate deflection",
        label: "model, closed form",
        text: "Textbook formulas: force between parallel conductors, elastic beam and plate bending. The busbar check is quasi-static (the swinging factor of IEC 60865-1 is an input, not computed), has one bar per phase and treats the bars as thin wires. Material strengths are typical values; use the maker's certificate. A design aid, never a short-circuit withstand certificate.",
        shown: "Check > Calculations > Mechanical",
    },
    Row {
        model: Model::Busbar,
        number: "Bar and cable resistance, reactance and current sharing",
        label: "model, quasi-static",
        text: "Partial-element filament model of straight parallel conductors; exact against the textbook closed forms it is tested on (inductance of bars, DC resistance, skin effect of a round wire, two-branch sharing). Not modelled: steel plate or enclosure near the bars, bends, taps, bolted joints and contact resistance, stranding, capacitance. A planning number, never a measurement.",
        shown: "Check > Calculations > Busbar impedance",
    },
    Row {
        model: Model::PowerQuality,
        number: "Drive harmonics, current transformer burden, capacitor bank resonance",
        label: "estimate, typical values",
        text: "Cable burden, bank current, resonance order and detuning order are plain physics. Drive distortion and breaker factors are typical values from makers' application guides, at full load, and drive currents are added as they are. Voltage distortion, harmonic limits, accuracy classes and capacitor standards are not checked. A measurement and the maker's data decide.",
        shown: "Check > Calculations > Power quality",
    },
    Row {
        model: Model::Energy,
        number: "Energy per year, standby, reactive power, drive savings",
        label: "model, typical values marked ~",
        text: "Input power is shaft power over efficiency; energy is power times the hours you state. Part-load losses use one rule of thumb (30 % of the plate losses fixed, 70 % growing with the square of the load), a pump on a throttle follows a fixed pump curve and a pump on a drive follows the cube law with the static head you give, with constant pump efficiency. An efficiency or power factor the drawing does not state is a typical value for the size and is marked ~. A planning estimate, never a measurement or a guarantee of savings.",
        shown: "Check > Calculations > Energy",
    },
];

impl Model {
    fn row(self) -> &'static Row {
        ROWS.iter()
            .find(|r| r.model == self)
            .expect("every kind has a row")
    }

    /// The short label, for a badge or a column.
    pub(crate) fn label(self) -> &'static str {
        self.row().label
    }

    /// The full sentence.
    pub(crate) fn text(self) -> &'static str {
        self.row().text
    }
}

/// A small marker with the short label, the full sentence on hover. Put it
/// next to the number it covers.
pub(crate) fn badge(ui: &mut egui::Ui, model: Model) -> egui::Response {
    let p = crate::theme::ui_palette();
    ui.label(
        egui::RichText::new(format!("({})", model.label()))
            .small()
            .color(p.warning),
    )
    .on_hover_text(model.text())
}

/// The full sentence as a quiet wrapping line under a block of numbers.
pub(crate) fn note(ui: &mut egui::Ui, model: Model) {
    super::dialog_ui::explained(ui, "Model, not a measurement", model.text());
}

/// The page as plain text, for "Copy" and for tests.
pub(crate) fn page_text() -> String {
    let mut out = String::from("About the numbers\n");
    for r in &ROWS {
        out.push_str(&format!(
            "\n{} [{}]\n{}\nShown in: {}\n",
            r.number, r.label, r.text, r.shown
        ));
    }
    out
}

impl super::NovoApp {
    /// Help > About the numbers.
    pub(super) fn numbers_window(&mut self, ctx: &egui::Context) {
        if !self.show_numbers {
            return;
        }
        let p = crate::theme::ui_palette();
        let width = novo_theme::dialog_width::MEDIUM;
        let modal = super::panel::modal_fill(
            ctx,
            "about_numbers",
            "About the numbers",
            [width, 480.0],
            |ui| {
                super::dialog_ui::hint(
                    ui,
                    "Some numbers are a model, an estimate or a placeholder. Each carries a label where it is shown; this is the list.",
                );
                // The list is longer than the window: keep the scroll bar on screen so
                // a cut-off sentence reads as "more below", not as the end.
                ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 72.0).max(60.0))
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                    for r in &ROWS {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(r.number);
                            ui.label(
                                egui::RichText::new(format!("({})", r.label)).color(p.warning),
                            );
                        });
                        ui.label(r.text);
                        ui.weak(format!("Shown in: {}", r.shown));
                    }
                    ui.add_space(8.0);
                    ui.weak(format!(
                        "{} planning values and models behind the standards rules are listed in the compliance report under \"Basis of the numbers\".",
                        novo_checks::standards::provenance::BASIS.len()
                    ));
                });
                ui.add_space(8.0);
                if ui.button("Copy as text").clicked() {
                    ctx.copy_text(page_text());
                }
                super::dialog_ui::done(ui)
            },
        );
        if modal.inner || modal.should_close() {
            self.show_numbers = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_one_row_with_a_label_and_a_place() {
        for m in [
            Model::Ampacity,
            Model::Pfhd,
            Model::Heat,
            Model::MotorStart,
            Model::MotorFrequency,
            Model::WireLength,
            Model::DoorWire,
            Model::Standards,
            Model::Structural,
            Model::Busbar,
            Model::Energy,
            Model::PowerQuality,
        ] {
            assert_eq!(ROWS.iter().filter(|r| r.model == m).count(), 1, "{m:?}");
            assert!(!m.label().is_empty() && !m.text().is_empty());
        }
        assert!(ROWS.iter().all(|r| !r.shown.is_empty()));
    }

    #[test]
    fn the_command_is_in_help_and_runs() {
        assert!(super::super::workbench::app_runs("help.numbers"));
        assert!(
            novo_workflow::commands::COMMANDS
                .iter()
                .any(|c| c.id == "help.numbers")
        );
    }

    #[test]
    fn the_labels_match_the_engines_wording() {
        assert!(Model::Ampacity.text().contains("planning value"));
        assert!(Model::Pfhd.label().contains("model, not exact"));
        assert!(Model::Pfhd.text().contains("Table K.1"));
        assert!(Model::Heat.label().contains("not validated"));
    }

    /// A window that prints one of these numbers must use the shared label
    /// (or the engine's own disclaimer) in the same file.
    #[test]
    fn a_file_that_shows_a_model_number_carries_its_label() {
        let files: [(&str, &str, &[&str], &[&str]); 5] = [
            (
                "safety.rs",
                include_str!("safety/mod.rs"),
                &["PFHd {"],
                &["DISCLAIMER", "model_labels::"],
            ),
            (
                "safety_functions.rs",
                include_str!("safety/functions.rs"),
                &["PFHd {"],
                &["DISCLAIMER", "model_labels::"],
            ),
            (
                "sim/mod.rs",
                include_str!("sim/mod.rs"),
                &["peak_line_current"],
                &["model_labels::"],
            ),
            (
                "calculations.rs",
                include_str!("calculations/mod.rs"),
                &["rating"],
                &["PLANNING_NOTE", "model_labels::"],
            ),
            (
                "standards.rs",
                include_str!("standards/mod.rs"),
                &["Verdicts"],
                &["subset"],
            ),
        ];
        for (name, source, shows, needs) in files {
            if shows.iter().any(|s| source.contains(s)) {
                assert!(
                    needs.iter().any(|n| source.contains(n)),
                    "{name} shows a model number without its label ({needs:?})"
                );
            }
        }
    }
}
