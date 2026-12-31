//! Pages by revision: the `revision.matrix` command. A row per page and a column per issued
//! revision, with a mark where the page changed, and a last column for what changed since. The table
//! goes out as a PDF or a workbook, or on a page of the drawings. The work is
//! `novo_revisions::matrix`.
//!
//! Where the user finds it: File > Revisions > Compare revisions > Pages by revision..., or Ctrl+K
//! "pages by revision".

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_core::PageId;
use novo_revisions::{Mark, Matrix, matrix};
use novo_symbols::page_shape::{PageShape, ShapeKind};
use novo_symbols::page_table::{Cells, MOST_ROWS};
use novo_theme::widgets;

use super::pdf::{replaceable_path, write_replacing};
use super::{Level, NovoApp};

/// The revisions that fit beside each other on a sheet; the window shows all of them.
const ON_PAPER: usize = 12;

/// The window while it is open: the table, for this revision of the project.
#[derive(Default)]
pub(crate) struct MatrixWindow {
    pub(super) shown: Option<(u64, Matrix)>,
    /// Leave out pages that no revision after their first has changed.
    only_changed: bool,
}

/// Whether a page changed after it was first issued.
fn changed_later(marks: &[Mark]) -> bool {
    marks.contains(&Mark::Changed)
}

impl NovoApp {
    pub(super) fn open_revision_matrix(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        if project.latest_revision().is_none() {
            self.message(
                Level::Info,
                "No revision yet: Issue revision first, then the table shows what each one changed",
            );
            return;
        }
        self.wb.revisions.matrix = Some(MatrixWindow::default());
    }

    pub(super) fn revision_table(&self) -> Option<Matrix> {
        let project = self.backend.document()?.project();
        Some(matrix(project, |id| self.backend.revision_snapshot(id)))
    }

    /// Writes the table beside the project.
    fn export_matrix(&mut self, table: &Matrix, workbook: bool) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let kind = if workbook { "xlsx" } else { "pdf" };
        let path = replaceable_path(&dir.join(format!("{stem} pages by revision.{kind}")));
        self.export_matrix_to(table, &path)
    }

    /// Writes the table to `path`: a workbook for `.xlsx`, else a PDF.
    pub(super) fn export_matrix_to(&mut self, table: &Matrix, path: &Path) -> Option<PathBuf> {
        let project = self.backend.document()?.project();
        let title = format!("{}: pages by revision", project.info().name);
        let workbook = path.extension().is_some_and(|e| e == "xlsx");
        let most = if workbook { usize::MAX } else { ON_PAPER };
        let report = table.report(project, &title, most);
        let bytes = if workbook {
            novo_reports::xlsx_bytes(&[&report]).map_err(|e| e.to_string())
        } else {
            let options = novo_pdf::ReportPdfOptions {
                title: title.clone(),
                footer_right: "x: changed in this revision".into(),
                language: self.report_translator(),
                ..Default::default()
            };
            Ok(novo_pdf::export_report_pdf(&[&report], &options))
        };
        match bytes.and_then(|b| write_replacing(path, &b).map_err(|e| e.to_string())) {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.refuse(Level::Error, format!("Pages by revision: {e}"));
                None
            }
        }
    }

    pub(super) fn revision_matrix_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.revisions.matrix.take() else {
            return;
        };
        let Some(now) = self.backend.document().map(|d| d.project().revision()) else {
            return;
        };
        if win.shown.as_ref().is_none_or(|(of, _)| *of != now) {
            win.shown = self.revision_table().map(|t| (now, t));
        }
        let (Some((_, table)), Some(project)) =
            (&win.shown, self.backend.document().map(|d| d.project()))
        else {
            return;
        };
        let rows = table.rows(project, usize::MAX);
        let mut open = true;
        let mut jump: Option<PageId> = None;
        let mut export: Option<bool> = None;
        let mut place = false;
        let only_changed = &mut win.only_changed;
        super::panel::dialog(ctx, "Pages by revision", [560.0, 460.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Which page changed in which revision. \"new\" is the revision a page came in, \
x one that changed it, and the last column what changed since the last revision. List pages made \
by the program (parts, terminals, wires) are not judged: print those again.",
                );
                ui.checkbox(only_changed, "Only pages that changed after they were new");
                ui.add_space(4.0);
                let height = (ui.available_height() - 40.0).max(160.0);
                egui::ScrollArea::both()
                    .id_salt("revision_matrix")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("revision_matrix_rows")
                            .striped(true)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for head in rows.first().into_iter().flatten() {
                                    ui.strong(head);
                                }
                                ui.end_row();
                                for ((page, marks), row) in table.pages.iter().zip(&rows[1..]) {
                                    if *only_changed && !changed_later(marks) {
                                        continue;
                                    }
                                    for (i, cell) in row.iter().enumerate() {
                                        if i == 0 {
                                            let link = ui.link(cell).on_hover_text("Show the page");
                                            if link.clicked() {
                                                jump = Some(*page);
                                            }
                                        } else {
                                            ui.label(cell);
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Save as PDF").clicked() {
                        export = Some(false);
                    }
                    if ui.button("Save as workbook").clicked() {
                        export = Some(true);
                    }
                    place = ui
                        .add_enabled_ui(rows.len() <= MOST_ROWS, |ui| {
                            widgets::ghost_button(ui, "Put on the page")
                        })
                        .inner
                        .on_hover_text(
                            "As a table on the page on screen: click where its corner goes",
                        )
                        .on_disabled_hover_text("Too many pages for one table: save it as a PDF")
                        .clicked();
                });
            });
        if place {
            let words = Cells::from_rows(table.rows(project, ON_PAPER)).to_text();
            let mut look = PageShape::new(ShapeKind::Table, [0.0, 0.0]);
            look.header = true;
            if let Some(view) = self.canvas.schematic() {
                view.canvas.selection.clear();
                view.editor.begin_table(look, words, 2.5);
                self.message(Level::Info, "Click where the top left corner goes");
            }
            // The page has to be in reach for the click.
            return;
        }
        if let Some(workbook) = export {
            let table = table.clone();
            self.export_matrix(&table, workbook);
        }
        if let Some(page) = jump {
            self.show_page(page);
        }
        if open {
            self.wb.revisions.matrix = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::Point;

    #[test]
    fn the_table_shows_what_each_revision_changed_and_goes_on_a_page() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("revision.matrix"));
        d.app.run_command(&ctx, "revision.matrix", None);
        assert!(d.app.wb.revisions.matrix.is_none(), "nothing to show yet");
        d.place("coil", 60.0, 60.0);
        d.frame();
        d.app.open_issue_revision(Some("First issue"));
        let draft = d.app.wb.revisions.issue.take().unwrap();
        d.app.submit_issue(draft);
        d.frame();
        // Issuing locks the page.
        d.app.run_command(&ctx, "revision.unlock_page", None);
        d.frame();
        d.place("coil", 100.0, 60.0);
        d.frame();
        d.app.run_command(&ctx, "revision.matrix", None);
        d.frame();
        let win = d.app.wb.revisions.matrix.as_ref().unwrap();
        let table = win.shown.as_ref().unwrap().1.clone();
        let project = d.app.backend.document().unwrap().project();
        let rows = table.rows(project, 12);
        assert_eq!(rows[0].len(), 4, "{rows:?}");
        assert_eq!(rows[1][2..], ["new", "x"], "{rows:?}");
        for name in ["t.pdf", "t.xlsx"] {
            let path = dir.path().join(name);
            assert!(d.app.export_matrix_to(&table, &path).is_some());
            assert!(std::fs::metadata(&path).unwrap().len() > 500);
        }
        let view = d.app.canvas.schematic().unwrap();
        let words = novo_symbols::page_table::Cells::from_rows(rows).to_text();
        let look = novo_symbols::page_shape::PageShape::new(
            novo_symbols::page_shape::ShapeKind::Table,
            [0.0, 0.0],
        );
        view.editor.begin_table(look, words, 2.5);
        d.click(Point::new(80.0, 120.0));
        d.frame();
        assert_eq!(
            d.app.backend.document().unwrap().project().texts().count(),
            1
        );
    }
}
