//! Repeat on other pages: the `draw.repeat` command. A window with the pages of the project; the
//! selected words, frame, table or picture come on the ticked ones at the same place, and go
//! from the others. Changed the original? Press the button again and the copies follow.
//!
//! Where the user finds it: right-click a text > Repeat on other pages..., or Ctrl+K "repeat on
//! pages".

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{PageId, TextId};
use novo_editor::repeat;
use novo_theme::widgets;

use super::{Level, NovoApp};

/// The window while it is open.
pub(crate) struct RepeatWindow {
    /// What the ticks are for.
    pub(super) of: Vec<TextId>,
    pub(super) pages: BTreeSet<PageId>,
}

impl NovoApp {
    pub(super) fn open_repeat(&mut self) {
        self.wb.engineering.repeat = Some(RepeatWindow {
            of: Vec::new(),
            pages: BTreeSet::new(),
        });
    }

    pub(super) fn repeat_on(&mut self, of: &[TextId], pages: &BTreeSet<PageId>) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Repeat on pages", |tx| repeat::repeat(tx, of, pages)) {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    match pages.len() {
                        0 => "Taken off the other pages".to_owned(),
                        1 => "On 1 other page".to_owned(),
                        n => format!("On {n} other pages"),
                    },
                );
            }
            Err(e) => self.refuse(Level::Error, format!("Repeat on pages: {e}")),
        }
    }

    pub(super) fn repeat_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.repeat.take() else {
            return;
        };
        let selection = self.selection();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let of = repeat::repeatable(project, &selection);
        // Another text: the ticks start at where that one is now.
        if of != win.of {
            win.pages = of
                .iter()
                .flat_map(|t| repeat::copies_of(project, *t))
                .filter_map(|t| project.text(t).map(|t| t.page))
                .collect();
            win.of = of;
        }
        let pages: Vec<(PageId, String)> = repeat::pages_for(project, &win.of)
            .into_iter()
            .filter_map(|id| project.page(id))
            .map(|p| (p.id, format!("{}  {}", p.name, p.title)))
            .collect();
        let copies = win
            .of
            .iter()
            .map(|t| repeat::copies_of(project, *t).len())
            .sum::<usize>();
        let mut open = true;
        let mut apply = false;
        super::panel::dialog(ctx, "Repeat on other pages", [320.0, 420.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Puts the selected words, frame, table or picture on other pages at the same \
place: a general note, a logo, a legend. After a change to the original, press the button again \
and the copies follow. A field such as {page} shows the page it is on.",
                );
                if win.of.is_empty() {
                    ui.weak("Select a text, frame, table or picture on the page");
                    return;
                }
                if pages.is_empty() {
                    ui.weak("This project has no other page to put it on");
                    return;
                }
                ui.horizontal(|ui| {
                    if ui.button("All pages").clicked() {
                        win.pages = pages.iter().map(|(id, _)| *id).collect();
                    }
                    if ui.button("None").clicked() {
                        win.pages.clear();
                    }
                });
                let height = (ui.available_height() - 40.0).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (id, name) in &pages {
                            let mut on = win.pages.contains(id);
                            if ui.checkbox(&mut on, name.trim_end()).changed() {
                                if on {
                                    win.pages.insert(*id);
                                } else {
                                    win.pages.remove(id);
                                }
                            }
                        }
                    });
                ui.add_space(6.0);
                let n = pages
                    .iter()
                    .filter(|(id, _)| win.pages.contains(id))
                    .count();
                let words = match (n, copies) {
                    (0, _) => "Take off the pages".to_owned(),
                    (1, _) => "Put on 1 page".to_owned(),
                    (n, _) => format!("Put on {n} pages"),
                };
                apply = ui
                    .add_enabled_ui(n + copies > 0, |ui| widgets::primary_button(ui, &words))
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if apply {
            let on = pages.iter().map(|(id, _)| *id);
            let chosen = on.filter(|id| win.pages.contains(id)).collect();
            self.repeat_on(&win.of, &chosen);
        }
        if open {
            self.wb.engineering.repeat = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::{TextContent, TextPlacement};

    #[test]
    fn the_window_starts_at_the_pages_that_have_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let page = d.app.current_page.unwrap();
        let doc = d.app.backend.document_mut().unwrap();
        let (note, changes) = doc
            .transact("note", |tx| {
                let text = "General note".into();
                let content = TextContent::Literal { text };
                tx.add_text(page, content, TextPlacement::default(), None)
            })
            .unwrap();
        let other = repeat::pages_for(doc.project(), &[note])[0];
        d.app.changed_outside_canvas(&changes);
        d.app.repeat_on(&[note], &[other].into());
        d.frame();
        d.app.canvas.schematic().unwrap().select_ids(&[note.into()]);
        assert!(crate::app::workbench::app_runs("draw.repeat"));
        d.app.run_command(&ctx, "draw.repeat", None);
        d.frame();
        let win = d.app.wb.engineering.repeat.as_ref().unwrap();
        assert_eq!(win.of, [note]);
        assert_eq!(win.pages, [other].into());
        d.app.run(&ctx, Action::Undo);
        let project = d.app.backend.document().unwrap().project();
        assert!(repeat::copies_of(project, note).is_empty());
    }
}
