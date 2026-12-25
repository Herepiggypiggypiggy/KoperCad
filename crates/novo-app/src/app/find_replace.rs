//! Find and replace over the project's texts: page names and titles, device descriptions and the
//! free texts on pages. The window lists every change before anything is written.

use std::collections::HashSet;

use eframe::egui;
use novo_core::AnyId;
use novo_workflow::replace::{self, Field, Hit};

use super::{Level, NovoApp};

/// The window while it is open.
#[derive(Default)]
pub(crate) struct FindReplace {
    pub(crate) find: String,
    pub(crate) with: String,
    pub(crate) match_case: bool,
    /// Rows the person unticked.
    skipped: HashSet<(Field, AnyId)>,
    /// The plan for `(revision, find, with, match case)`.
    shown: Option<(u64, String, String, bool, Vec<Hit>)>,
    focused: bool,
}

impl NovoApp {
    pub(super) fn open_find_replace(&mut self, argument: Option<&str>) {
        if self.backend.document().is_none() {
            return;
        }
        self.wb.engineering.find_replace = Some(FindReplace {
            find: argument.unwrap_or_default().trim().to_owned(),
            ..FindReplace::default()
        });
    }

    /// Writes the ticked changes as one undo step.
    fn apply_find_replace(&mut self, hits: &[Hit]) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Find and replace", |tx| replace::apply(tx, hits)) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(Level::Info, format!("Replaced in {} places", hits.len()));
            }
            Err(e) => self.message(Level::Error, format!("Find and replace: {e}")),
        }
    }

    pub(super) fn find_replace_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.find_replace.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let revision = project.revision();
        if win.shown.as_ref().is_none_or(|(r, f, w, c, _)| {
            (*r, f, w, *c) != (revision, &win.find, &win.with, win.match_case)
        }) {
            let plan = replace::plan(project, &win.find, &win.with, win.match_case);
            win.shown = Some((
                revision,
                win.find.clone(),
                win.with.clone(),
                win.match_case,
                plan,
            ));
        }
        let mut apply: Option<Vec<Hit>> = None;
        let mut open_page = None;
        let mut open = true;
        let window = super::panel::dialog(ctx, "Find and replace", [520.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Page names and titles, device descriptions and texts on pages. Device tags, \
wire numbers and terminal names have their own renumbering tools.",
                );
                egui::Grid::new("find_replace_fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Find");
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut win.find)
                                .id(egui::Id::new("find_replace_find"))
                                .desired_width(360.0),
                        );
                        if !win.focused {
                            field.request_focus();
                            win.focused = true;
                        }
                        ui.end_row();
                        ui.label("Replace with");
                        ui.add(
                            egui::TextEdit::singleline(&mut win.with)
                                .id(egui::Id::new("find_replace_with"))
                                .desired_width(360.0),
                        );
                        ui.end_row();
                    });
                ui.checkbox(&mut win.match_case, "Match upper and lower case");
                ui.add_space(6.0);
                let hits: &[Hit] = win.shown.as_ref().map_or(&[], |s| &s.4);
                if win.find.is_empty() {
                    ui.weak("Type what to look for");
                } else if hits.is_empty() {
                    ui.weak("Nothing to change");
                } else {
                    ui.weak(match hits.len() {
                        1 => "1 place changes".to_owned(),
                        n => format!("{n} places change"),
                    });
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for hit in hits {
                                let key = (hit.field, hit.id);
                                ui.horizontal(|ui| {
                                    let mut on = !win.skipped.contains(&key);
                                    if ui.checkbox(&mut on, "").changed() {
                                        if on {
                                            win.skipped.remove(&key);
                                        } else {
                                            win.skipped.insert(key);
                                        }
                                    }
                                    let line = format!(
                                        "{} {}: {} \u{2192} {}",
                                        hit.field.label(),
                                        hit.what,
                                        hit.before,
                                        hit.after
                                    );
                                    match hit.page {
                                        Some(page) => {
                                            let r = ui
                                                .add(
                                                    egui::Label::new(line)
                                                        .sense(egui::Sense::click()),
                                                )
                                                .on_hover_text("Open this page");
                                            if r.clicked() {
                                                open_page = Some(page);
                                            }
                                        }
                                        None => {
                                            ui.label(line);
                                        }
                                    }
                                });
                            }
                        });
                }
                ui.add_space(6.0);
                let chosen: Vec<Hit> = hits
                    .iter()
                    .filter(|h| !win.skipped.contains(&(h.field, h.id)))
                    .cloned()
                    .collect();
                let label = format!("Replace {}", chosen.len());
                let button = ui
                    .add_enabled_ui(!chosen.is_empty(), |ui| {
                        novo_theme::widgets::primary_button(ui, &label)
                    })
                    .inner
                    .on_hover_text("One undo step");
                if button.clicked() {
                    apply = Some(chosen);
                }
            });
        let _ = window;
        if let Some(page) = open_page {
            self.show_page(page);
        }
        if let Some(hits) = apply {
            self.apply_find_replace(&hits);
        }
        if open {
            self.wb.engineering.find_replace = Some(win);
        }
    }
}
