//! Texts on wires: the `project.wire_texts` command. A small window that says what the drawing
//! writes on its wires besides their number, and whether a wire is drawn in its own colour. A
//! choice is kept in the project and shows at once, on the page and in the PDF.
//!
//! Where the user finds it: File > Project settings > Texts on wires, or Ctrl+K "texts on wires".

use eframe::egui;
use novo_canvas::model::WireTexts;
use novo_core::Value;

use super::{Level, NovoApp};

/// How many wires of the project have a cross-section and how many a colour.
fn known(project: &novo_core::Project) -> (usize, usize, usize) {
    let (mut all, mut section, mut color) = (0, 0, 0);
    for w in project.wires() {
        all += 1;
        section += usize::from(w.cross_section_mm2.is_some());
        color += usize::from(w.color.is_some());
    }
    (all, section, color)
}

impl NovoApp {
    pub(super) fn set_wire_texts(&mut self, texts: WireTexts) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Texts on wires", |tx| {
            for (key, on) in texts.properties() {
                let value = on.then_some(Value::Bool(true));
                novo_checks::standards::set_info_property(tx, key, value)?;
            }
            Ok(())
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Texts on wires: {e}")),
        }
    }

    pub(super) fn wire_texts_window(&mut self, ctx: &egui::Context) {
        if !self.wb.project.wire_texts {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            self.wb.project.wire_texts = false;
            return;
        };
        let now = WireTexts::of_project(project);
        let (all, section, color) = known(project);
        let mut next = now;
        let mut open = true;
        let mut unset = false;
        super::panel::dialog(ctx, "Texts on wires", [380.0, 260.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "What stands on a wire besides its number, on screen and in the PDF. On a run \
too short for the whole text the number stands alone. A PDF in black on white keeps black wires.",
                );
                let count = |n: usize| format!("{n} of {all} wires have one");
                ui.checkbox(&mut next.section, "Cross-section (mm\u{b2})")
                    .on_hover_text(count(section));
                ui.checkbox(&mut next.color, "Colour code")
                    .on_hover_text(count(color));
                ui.checkbox(&mut next.ink, "Draw wires in their own colour")
                    .on_hover_text("A black wire and a wire without a colour keep the normal ink");
                ui.add_space(6.0);
                let example = match (next.section, next.color) {
                    (true, true) => "12  1.5 BK",
                    (true, false) => "12  1.5",
                    (false, true) => "12  BK",
                    (false, false) => "12",
                };
                ui.weak(format!("On a wire: {example}"));
                let missing = all - section.min(all) + (all - color.min(all));
                if missing > 0 && (next.section || next.color || next.ink) {
                    ui.add_space(6.0);
                    ui.label("Some wires have no cross-section or colour yet.");
                    unset = novo_theme::widgets::ghost_button(ui, "Fill them in...").clicked();
                }
            });
        if next != now {
            self.set_wire_texts(next);
        }
        if unset {
            self.wb.queued.push("wires.autopilot");
        }
        self.wb.project.wire_texts = open;
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_canvas::model::WireTexts;

    #[test]
    fn the_choice_is_kept_in_the_project_and_goes_back_with_undo() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(crate::app::workbench::app_runs("project.wire_texts"));
        d.app.run_command(&ctx, "project.wire_texts", None);
        d.frame();
        assert!(d.app.wb.project.wire_texts, "the window is open");
        let all = WireTexts {
            section: true,
            color: true,
            ink: true,
        };
        d.app.set_wire_texts(all);
        d.frame();
        assert_eq!(WireTexts::of_project(d.doc().project()), all);
        d.app.run_command(&ctx, "edit.undo", None);
        d.frame();
        assert_eq!(
            WireTexts::of_project(d.doc().project()),
            WireTexts::default()
        );
    }
}
