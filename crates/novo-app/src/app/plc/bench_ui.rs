//! The test bench and the sequence view of the PLC program window. The engines are
//! `novo_sim::program::{Suite, SuiteReport}` and the charts a program keeps; this file draws them.
//!
//! The test bench runs the script against the program text in the editor on a copy of its own: it
//! does not touch the running CPU or the drawing, so it works with the program stopped.

use eframe::egui;
use novo_sim::program::{Program, Runtime, SfcChart, Suite, SuiteReport};
use novo_theme::widgets;

const HINT: &str = "PERIOD 10 ms\nTEST \"start seals in\"\n    SET %IX0.0 = TRUE\n    RUN 50 ms\n    EXPECT %QX0.0 = TRUE\nEND_TEST";

/// A script for the Example program of the window (a motor with a seal-in and a 3 s timer).
const EXAMPLE_SCRIPT: &str = "\
PERIOD 10 ms
TEST \"start seals in\"
    SET stop_ok = TRUE
    SET start = TRUE
    RUN 50 ms
    SET start = FALSE
    RUN 50 ms
    EXPECT run = TRUE
END_TEST
TEST \"stop releases it\"
    SET stop_ok = TRUE
    SET start = TRUE
    RUN 50 ms
    SET stop_ok = FALSE
    RUN 50 ms
    EXPECT run = FALSE
END_TEST
TEST \"the timer finishes after 3 s\"
    SET stop_ok = TRUE
    SET start = TRUE
    EXPECT delay.Q = TRUE WITHIN 4 s
END_TEST
";

/// What the test bench remembers between frames.
#[derive(Default)]
pub(super) struct BenchUi {
    script: String,
    /// The last run: the report, or why the script or the program could not run.
    outcome: Option<Result<SuiteReport, String>>,
    /// The "From I/O list" button was pressed; the window fills the script from the drawing.
    from_io: bool,
}

impl BenchUi {
    /// True once after the "From I/O list" button was pressed.
    pub(super) fn take_from_io(&mut self) -> bool {
        std::mem::take(&mut self.from_io)
    }

    /// Put a generated script in place of the user's (they pressed the button).
    pub(super) fn set_script(&mut self, script: String) {
        self.script = script;
        self.outcome = None;
    }

    /// Show why no script could be made.
    pub(super) fn set_note(&mut self, note: String) {
        self.outcome = Some(Err(note));
    }

    /// A new program starts a new bench run; the script is the user's and stays.
    pub(super) fn clear_results(&mut self) {
        self.outcome = None;
    }
}

fn run(program_text: &str, script: &str) -> Result<SuiteReport, String> {
    let program = Program::parse(program_text).map_err(|e| format!("Program not read: {e}"))?;
    let suite = Suite::parse(script).map_err(|e| format!("Script not read: {e}"))?;
    Ok(suite.run(&program))
}

/// The "Test bench" section.
pub(super) fn test_bench(ui: &mut egui::Ui, program_text: &str, st: &mut BenchUi) {
    let summary = match &st.outcome {
        Some(Ok(r)) => format!("{} of {} passed", r.passed(), r.results.len()),
        Some(Err(_)) => "not run".to_owned(),
        None => String::new(),
    };
    let attention = matches!(&st.outcome, Some(Ok(r)) if !r.all_passed());
    widgets::collapsing_section(ui, "plc_bench", "Test bench", &summary, attention, |ui| {
        ui.weak(
            "Scripted cases against the program in the editor: set inputs, run time, expect outputs. Runs on its own copy, not on the running CPU. Times are simulated (estimate).",
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!st.script.trim().is_empty(), egui::Button::new("Run tests"))
                .clicked()
            {
                st.outcome = Some(run(program_text, &st.script));
            }
            if ui
                .button("Example script")
                .on_hover_text("A script for the Example program")
                .clicked()
            {
                st.script = EXAMPLE_SCRIPT.to_owned();
                st.outcome = None;
            }
            if ui
                .button("From I/O list")
                .on_hover_text(
                    "Writes cases for the open cabinet: every output is off at start, every input can be switched without a fault",
                )
                .clicked()
            {
                st.from_io = true;
            }
            if let Some(Ok(report)) = &st.outcome
                && ui
                    .button("Copy report")
                    .on_hover_text("The report as Markdown, for the handover pack")
                    .clicked()
            {
                ui.ctx().copy_text(report.to_markdown());
            }
        });
        match &st.outcome {
            None => {}
            Some(Err(e)) => {
                ui.colored_label(crate::theme::ui_palette().error, e);
            }
            Some(Ok(report)) => results(ui, report),
        }
        ui.add(
            egui::TextEdit::multiline(&mut st.script)
                .code_editor()
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .hint_text(HINT),
        );
    });
}

fn results(ui: &mut egui::Ui, report: &SuiteReport) {
    let p = crate::theme::ui_palette();
    for r in &report.results {
        ui.horizontal_wrapped(|ui| match &r.failure {
            None => {
                ui.colored_label(p.success, "✔ pass");
                ui.label(&r.name);
            }
            Some(f) => {
                ui.colored_label(p.error, "✘ FAIL");
                ui.label(&r.name);
                ui.colored_label(p.error, format!("line {}: {}", f.line, f.message));
            }
        });
    }
    let c = &report.coverage_report;
    ui.label(format!("Coverage: {}", c.summary()));
    if !c.missed_lines.is_empty() {
        let lines: Vec<String> = c.missed_lines.iter().map(u32::to_string).collect();
        ui.weak(format!("Lines never run: {}", lines.join(", ")));
    }
}

/// The "Sequence" section: every chart of the program with its active steps lit.
pub(super) fn sequence(ui: &mut egui::Ui, runtime: &Runtime) {
    let charts = runtime.program().charts.clone();
    if charts.is_empty() {
        return;
    }
    widgets::collapsing_section(
        ui,
        "plc_sequence",
        "Sequence",
        &format!("{}", charts.len()),
        true,
        |ui| {
            for chart in &charts {
                chart_view(ui, runtime, chart);
            }
        },
    );
}

fn chart_view(ui: &mut egui::Ui, runtime: &Runtime, chart: &SfcChart) {
    let p = crate::theme::ui_palette();
    ui.strong(&chart.title);
    for (i, step) in chart.steps.iter().enumerate() {
        let active = runtime
            .value_of(&format!("{}_X", step.name))
            .is_some_and(|v| v.as_bool());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(120.0, 20.0), egui::Sense::hover());
            let fill = if active { p.accent } else { p.raised };
            ui.painter().rect_filled(rect, 2.0, fill);
            ui.painter().rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(1.0, p.border_strong),
                egui::StrokeKind::Inside,
            );
            if step.initial {
                // The double frame of the initial step.
                ui.painter().rect_stroke(
                    rect.shrink(3.0),
                    1.0,
                    egui::Stroke::new(1.0, p.border_strong),
                    egui::StrokeKind::Inside,
                );
            }
            let text = if active { p.on_accent } else { p.text_primary };
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                &step.name,
                egui::FontId::proportional(13.0),
                text,
            );
            if active && let Some(t) = runtime.number(&format!("{}_T.ET", step.name)) {
                ui.weak(format!("{t:.1} s"));
            }
        });
        for t in chart
            .transitions
            .iter()
            .filter(|t| t.from.first() == Some(&i))
        {
            let names = |v: &[usize]| {
                v.iter()
                    .map(|&s| chart.steps[s].name.as_str())
                    .collect::<Vec<_>>()
                    .join(" + ")
            };
            let joined = if t.from.len() > 1 {
                format!("with {} ", names(&t.from[1..]))
            } else {
                String::new()
            };
            ui.weak(format!(
                "    {joined}when {}  →  {}",
                t.condition,
                names(&t.to)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE_PROGRAM: &str = "PROGRAM Motor\nVAR\n start AT %IX0.0 : BOOL;\n stop_ok AT %IX0.1 : BOOL;\n run AT %QX0.0 : BOOL;\n delay : TON;\nEND_VAR\nRUNG \"s\"\n { [start] | [run] } -- [stop_ok] -- (run);\ndelay(IN := run, PT := T#3s);\n";

    #[test]
    fn the_example_script_passes_on_the_example_program() {
        let report = run(EXAMPLE_PROGRAM, EXAMPLE_SCRIPT).unwrap();
        assert!(report.all_passed(), "{}", report.to_text());
        assert_eq!(report.results.len(), 3);
    }

    #[test]
    fn a_broken_program_or_script_says_which_one() {
        assert!(
            run("PROGRAM X\nfoo bar", EXAMPLE_SCRIPT)
                .unwrap_err()
                .starts_with("Program not read")
        );
        assert!(
            run(EXAMPLE_PROGRAM, "RUN 5 ms")
                .unwrap_err()
                .starts_with("Script not read")
        );
    }

    #[test]
    fn the_bundled_sequence_program_has_one_chart() {
        let p = Program::parse(super::super::run::EXAMPLE_SEQUENCE).unwrap();
        assert_eq!(p.charts.len(), 1);
        assert_eq!(p.charts[0].steps.len(), 3);
    }

    #[test]
    fn the_language_example_fills_the_tank_and_loops_in_il() {
        use novo_sim::program::{Controller, IoImage, IoValue, ScanConfig};
        let program = Program::parse(super::super::run::EXAMPLE_LANGUAGE).unwrap();
        let mut ctrl = Controller::running(program, ScanConfig::cyclic_ms(10));
        let mut io = IoImage::new();
        io.insert("%IX0.0".into(), IoValue::Bool(true));
        for _ in 0..4 {
            ctrl.scan(&io);
        }
        let rt = ctrl.runtime();
        assert_eq!(rt.value_of("sum").map(|v| v.as_int()), Some(15));
        assert_eq!(rt.value_of("tank.level").map(|v| v.as_int()), Some(15));
        for _ in 0..12 {
            ctrl.scan(&io);
        }
        let rt = ctrl.runtime();
        assert_eq!(rt.value_of("tank.level").map(|v| v.as_int()), Some(50));
        assert_eq!(rt.value_of("mode").map(|v| v.as_int()), Some(2), "done");
    }
}
