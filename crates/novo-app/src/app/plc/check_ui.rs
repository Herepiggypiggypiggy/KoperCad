//! The "Program check" section of the PLC program window. The engine is
//! `novo_sim::program::check`; it reads the program in the editor, so it works with the CPU
//! stopped and never touches the running program.

use eframe::egui;
use novo_sim::program::Program;
use novo_sim::program::check::{Finding, Level, check_with, to_text};
use novo_theme::widgets;

/// The result for the text last checked.
#[derive(Default)]
pub(super) struct CheckUi {
    text: String,
    outside: Vec<String>,
    outcome: Option<Result<Vec<Finding>, String>>,
}

impl CheckUi {
    fn refresh(&mut self, text: &str, outside: &[String]) {
        if self.outcome.is_some() && self.text == text && self.outside == outside {
            return;
        }
        self.text = text.to_owned();
        self.outside = outside.to_vec();
        self.outcome = Some(match Program::parse(text) {
            Ok(p) => Ok(check_with(&p, outside)),
            Err(e) => Err(format!("Program not read: {e}")),
        });
    }
}

/// Draws the section; returns the line of a finding the user asked to see.
pub(super) fn section(
    ui: &mut egui::Ui,
    program_text: &str,
    panel_writes: &[String],
    st: &mut CheckUi,
) -> Option<u32> {
    let mut goto = None;
    st.refresh(program_text, panel_writes);
    let (summary, attention) = match &st.outcome {
        Some(Ok(f)) if f.is_empty() => ("no findings".to_owned(), false),
        Some(Ok(f)) => {
            let w = f.iter().filter(|x| x.level >= Level::Warning).count();
            (format!("{} finding(s), {} to look at", f.len(), w), w > 0)
        }
        _ => (String::new(), false),
    };
    widgets::collapsing_section(
        ui,
        "plc_check",
        "Program check",
        &summary,
        attention,
        |ui| {
            ui.weak(
            "Reads the program text for what a reviewer would flag: unused variables, values never read or never written, an output driven from two places, two variables on one address, blocks never called, loops with no way out. A clean check means only that these mistakes are not there.",
        );
            let p = crate::theme::ui_palette();
            match &st.outcome {
                Some(Err(e)) => {
                    ui.colored_label(p.error, e);
                }
                Some(Ok(f)) if f.is_empty() => {
                    ui.label("No findings.");
                }
                Some(Ok(findings)) => {
                    for f in findings {
                        let color = match f.level {
                            Level::Error => p.error,
                            Level::Warning => p.warning,
                            Level::Info => p.text_primary,
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(color, f.level.label());
                            if f.line > 0 {
                                ui.weak(format!("line {}", f.line));
                                if ui.small_button("Go to").clicked() {
                                    goto = Some(f.line);
                                }
                            }
                            ui.label(&f.message);
                        });
                    }
                    if ui.button("Copy report").clicked() {
                        ui.ctx().copy_text(to_text(findings));
                    }
                }
                None => {}
            }
        },
    );
    goto
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_examples_have_no_errors_and_a_broken_text_says_so() {
        use super::super::run::{EXAMPLE, EXAMPLE_LANGUAGE, EXAMPLE_SEQUENCE};
        for text in [EXAMPLE, EXAMPLE_LANGUAGE, EXAMPLE_SEQUENCE] {
            let mut st = CheckUi::default();
            st.refresh(text, &[]);
            let Some(Ok(f)) = &st.outcome else {
                panic!("example did not parse")
            };
            assert!(f.iter().all(|x| x.level < Level::Error), "{}", to_text(f));
        }
        let mut st = CheckUi::default();
        st.refresh("PROGRAM P VAR x : INT; END_VAR x := ;", &[]);
        assert!(matches!(st.outcome, Some(Err(_))));
    }
}
