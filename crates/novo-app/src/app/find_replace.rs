//! Find and replace: the `edit.find_replace` command. A window with what to look for, where to
//! look, and every hit with its old and new text; Replace writes the ticked ones as one undo
//! step. Pressing a hit shows it on the drawing. The work is `novo_workflow::find_replace`.
//!
//! Where the user finds it: Edit > Find and replace..., Ctrl+F, or Ctrl+K "find".

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::Project;
use novo_theme::widgets;
use novo_workflow::find_replace::{self, Hit, Kind, Query, Spot};

use super::{Level, NovoApp};

/// The Find and replace window while it is open.
#[derive(Default)]
pub(crate) struct FindReplace {
    pub(super) query: Query,
    this_page: bool,
    /// The hits for `(revision, query)`.
    pub(super) shown: Option<(u64, Query, Vec<Hit>)>,
    /// The rows that were unticked.
    pub(super) left_out: BTreeSet<Spot>,
    focused: bool,
}

/// Where a hit is, as the preview says it.
fn place(project: &Project, hit: &Hit) -> String {
    let page = hit.page.and_then(|p| project.page(p));
    page.map_or_else(|| "not drawn".to_owned(), |p| format!("page {}", p.name))
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl NovoApp {
    pub(super) fn open_find_replace(&mut self) {
        let mut win = self.wb.engineering.find_replace.take().unwrap_or_default();
        // Asked for again: the search field takes the keys.
        win.focused = false;
        self.wb.engineering.find_replace = Some(win);
    }

    pub(super) fn apply_find_replace(&mut self, hits: &[Hit]) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Find and replace", |tx| find_replace::apply(tx, hits)) {
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let what = count(n, "place", "places");
                self.message(Level::Info, format!("Replaced in {what}"));
            }
            Err(e) => self.refuse(Level::Error, format!("Find and replace: {e}")),
        }
    }

    pub(super) fn find_replace_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.find_replace.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        win.query.page = self.current_page.filter(|_| win.this_page);
        if win
            .shown
            .as_ref()
            .is_none_or(|(r, q, _)| *r != project.revision() || *q != win.query)
        {
            let hits = find_replace::plan(project, &win.query);
            win.shown = Some((project.revision(), win.query.clone(), hits));
        }
        let mut open = true;
        let mut apply = None;
        let mut go = None;
        super::panel::dialog(ctx, "Find and replace", [620.0, 480.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Finds a text in the drawings and in what is behind them: texts, page titles, \
descriptions, tags, the names of interruption points and potentials, and wire numbers. A name \
that joins things is changed everywhere at once, so nothing comes apart. Press a row to see it \
on the drawing, untick it to leave it as it is.",
                );
                egui::Grid::new("find_replace_fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Find");
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut win.query.find).desired_width(360.0),
                        );
                        // Until it has the keys: the command search that opened this window gives
                        // them back to the drawing as it closes.
                        if field.has_focus() {
                            win.focused = true;
                        } else if !win.focused {
                            field.request_focus();
                        }
                        ui.end_row();
                        ui.label("Replace with");
                        ui.add(
                            egui::TextEdit::singleline(&mut win.query.replace).desired_width(360.0),
                        );
                        ui.end_row();
                    });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut win.query.match_case, "Match case");
                    ui.checkbox(&mut win.query.whole_word, "Whole words")
                        .on_hover_text("K1 finds K1 and not K10");
                    ui.checkbox(&mut win.this_page, "This page only");
                    ui.menu_button("Look in", |ui| {
                        for kind in Kind::ALL {
                            let mut on = win.query.kinds.contains(&kind);
                            if ui.checkbox(&mut on, kind.label()).changed() {
                                if on {
                                    win.query.kinds.insert(kind);
                                } else {
                                    win.query.kinds.remove(&kind);
                                }
                            }
                        }
                    });
                    if win.query.kinds.len() < Kind::ALL.len() {
                        ui.weak(format!(
                            "{} of {} kinds",
                            win.query.kinds.len(),
                            Kind::ALL.len()
                        ));
                    }
                });
                ui.add_space(6.0);
                let hits: &[Hit] = win.shown.as_ref().map_or(&[], |s| &s.2);
                let ticked =
                    |h: &Hit, out: &BTreeSet<Spot>| h.problem.is_none() && !out.contains(&h.spot);
                if win.query.find.is_empty() {
                    ui.weak("Type what to look for");
                } else if hits.is_empty() {
                    ui.weak("Nothing found that would change");
                } else {
                    let bad = hits.iter().filter(|h| h.problem.is_some()).count();
                    let mut line = count(hits.len(), "place", "places");
                    if bad > 0 {
                        line += &format!(", {} cannot be replaced", bad);
                    }
                    ui.weak(line);
                }
                let height = (ui.available_height() - 44.0).max(120.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut kind = None;
                        for hit in hits {
                            if kind != Some(hit.kind) {
                                kind = Some(hit.kind);
                                widgets::section_label(ui, hit.kind.label());
                            }
                            ui.horizontal(|ui| {
                                let mut on = ticked(hit, &win.left_out);
                                let tick = ui.add_enabled(
                                    hit.problem.is_none(),
                                    egui::Checkbox::without_text(&mut on),
                                );
                                if tick.changed() {
                                    if on {
                                        win.left_out.remove(&hit.spot);
                                    } else {
                                        win.left_out.insert(hit.spot.clone());
                                    }
                                }
                                let text = format!("{} \u{2192} {}", hit.old, hit.new);
                                let row = ui
                                    .add(
                                        egui::Label::new(text)
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                    )
                                    .on_hover_text(match &hit.problem {
                                        Some(why) => why.clone(),
                                        None => place(project, hit),
                                    });
                                if row.clicked() {
                                    go = Some(hit.clone());
                                }
                            });
                            ui.indent(&hit.spot, |ui| match &hit.problem {
                                Some(why) => {
                                    ui.colored_label(ui.visuals().warn_fg_color, why);
                                }
                                None => {
                                    ui.weak(place(project, hit));
                                }
                            });
                        }
                    });
                ui.add_space(6.0);
                let chosen: Vec<Hit> = hits
                    .iter()
                    .filter(|h| ticked(h, &win.left_out))
                    .cloned()
                    .collect();
                let label = match chosen.len() {
                    0 => "Replace".to_owned(),
                    n => format!("Replace {n}"),
                };
                let pressed = ui
                    .add_enabled_ui(!chosen.is_empty(), |ui| widgets::primary_button(ui, &label))
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
                if pressed {
                    apply = Some(chosen);
                }
            });
        if let Some(hits) = apply {
            self.apply_find_replace(&hits);
            win.left_out.clear();
        }
        if let Some(hit) = go
            && let Some(page) = hit.page
        {
            self.show_page(page);
            self.wb.jump.item = hit.item.map(|item| (page, item));
        }
        if open {
            self.wb.engineering.find_replace = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_tag_is_found_replaced_and_undone_and_an_unticked_row_stays() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 48.0);
        d.place("coil", 120.0, 48.0);
        d.frame();
        let tags = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            let mut t: Vec<String> = project.devices().map(|d| d.tag.to_string()).collect();
            t.sort();
            t
        };
        assert_eq!(tags(&d), ["-K1", "-K2"]);
        assert!(crate::app::workbench::app_runs("edit.find_replace"));
        d.app.run_command(&ctx, "edit.find_replace", None);
        let win = d.app.wb.engineering.find_replace.as_mut().unwrap();
        win.query.find = "K".into();
        win.query.replace = "KM".into();
        d.frame();
        let win = d.app.wb.engineering.find_replace.as_mut().unwrap();
        let mut hits = win.shown.as_ref().unwrap().2.clone();
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert!(hits.iter().all(|h| h.page.is_some() && h.item.is_some()));
        hits.pop();
        d.app.apply_find_replace(&hits);
        assert_eq!(tags(&d), ["-K2", "-KM1"]);
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(tags(&d), ["-K1", "-K2"]);
    }
}
