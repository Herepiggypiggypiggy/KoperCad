//! `edit.find_replace` (Edit > Find and replace): the dialog over
//! [`novo_editor::find_replace`], with every change listed before it is made.

use eframe::egui;
use novo_editor::find_replace::{Match, Query};

use super::{Level, NovoApp};

#[derive(Debug, Default)]
pub(in crate::app) struct FindReplace {
    pub(in crate::app) query: Query,
    focused: bool,
}

impl NovoApp {
    pub(super) fn open_find_replace(&mut self) {
        if self.backend.document().is_none() {
            self.message(Level::Info, "Open a project first");
            return;
        }
        self.wb.find_replace.get_or_insert_default().focused = false;
    }

    pub(super) fn find_replace_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.find_replace.take() else {
            return;
        };
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let found = novo_editor::find_replace::matches(project, &state.query);
        let pages: Vec<String> = found
            .iter()
            .map(|m| {
                m.page
                    .and_then(|p| project.page(p))
                    .map_or_else(String::new, |p| format!("page {}", p.name))
            })
            .collect();
        let (mut replace, mut show) = (false, None);
        let modal = crate::app::panel::modal_fill(
            ctx,
            "find_replace",
            "Find and replace",
            [520.0, 420.0],
            |ui| {
                let q = &mut state.query;
                ui.label("Find");
                let find =
                    ui.add(egui::TextEdit::singleline(&mut q.find).desired_width(f32::INFINITY));
                // A window's first frame drops a focus request: ask until the field has it.
                if !state.focused {
                    if find.has_focus() {
                        state.focused = true;
                    } else {
                        find.request_focus();
                        ui.ctx().request_repaint();
                    }
                }
                ui.label("Replace with");
                ui.add(egui::TextEdit::singleline(&mut q.replace).desired_width(f32::INFINITY));
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut q.match_case, "Match case");
                    ui.checkbox(&mut q.whole_word, "Whole words");
                    ui.checkbox(&mut q.wire_numbers, "Wire numbers too");
                });
                ui.weak(
                    "Texts, page titles and descriptions. Device tags are changed by renaming.",
                );
                ui.separator();
                crate::app::panel::fill_above(ui, 36.0, |ui| {
                    if found.is_empty() && !q.find.is_empty() {
                        ui.weak("Nothing to change");
                    }
                    for (m, page) in found.iter().zip(&pages) {
                        if row(ui, m, page) {
                            show = m.page;
                        }
                    }
                });
                let label = format!("Replace all ({})", found.len());
                replace = ui
                    .add_enabled(!found.is_empty(), egui::Button::new(label))
                    .clicked();
            },
        );
        if let Some(page) = show {
            self.show_page(page);
        }
        if replace {
            let done = self.with_editor(|_, doc| novo_editor::find_replace::apply(doc, &found));
            match done {
                Some(Ok((n, changes))) => {
                    self.changed_outside_canvas(&changes);
                    self.message(Level::Info, format!("Replaced in {n} places"));
                }
                Some(Err(e)) => self.message(Level::Warning, format!("Nothing replaced: {e}")),
                None => {}
            }
        }
        if !modal.should_close() {
            self.wb.find_replace = Some(state);
        }
    }
}

/// One change, before and after; true when clicked, to show its page.
fn row(ui: &mut egui::Ui, m: &Match, page: &str) -> bool {
    let line = format!("{}  {page}\n{} → {}", m.what, m.before, m.after);
    ui.add(
        egui::Button::new(line)
            .wrap_mode(egui::TextWrapMode::Wrap)
            .frame(false),
    )
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::super::gate1_tests::Drive;
    use crate::actions::Action;

    #[test]
    fn the_command_opens_the_dialog_and_it_draws_what_would_change() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.run_command(&ctx, "edit.find_replace", None);
        let state = d.app.wb.find_replace.as_mut().expect("open");
        state.query.find = "page".into();
        for _ in 0..3 {
            d.frame();
        }
        assert!(d.app.wb.find_replace.is_some(), "it stays open");
        assert!(d.app.modal_open(), "keys do not reach the drawing");
    }
}
