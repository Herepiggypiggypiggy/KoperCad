//! Copies in a row: the `edit.copies` command. A window with how many copies of the selected
//! circuit, which way and how far apart, and the page drawn with them. Every copy gets the next
//! free tags, like Ctrl+D. The work is `novo_workflow::copies`.
//!
//! Where the user finds it: right-click the selection > Arrange > Copies in a row, or Ctrl+K "copies".

use eframe::egui;
use novo_core::{AnyId, PageId, Point};
use novo_theme::widgets;
use novo_workflow::copies::{self, MOST, Row, Tried};

use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// Room between two copies when the person did not say how far, in mm.
const GAP_MM: f64 = 10.0;

/// The window while it is open.
pub(crate) struct CopiesWindow {
    page: PageId,
    items: Vec<AnyId>,
    /// Width and height of what is copied, in mm.
    size: (f64, f64),
    pub(super) count: usize,
    /// 0 to the right, 1 down.
    way: usize,
    pub(super) step_mm: f64,
    /// How far each copy also stands to the other side.
    pub(super) aside_mm: f64,
    /// The row as it was tried, for this revision.
    pub(super) tried: Option<(u64, Row, Tried)>,
    picture: PagePicture,
}

/// The size with room beside it, on the grid.
fn natural_step(size: f64, grid: f64) -> f64 {
    let grid = if grid > 0.0 { grid } else { 2.5 };
    ((size + GAP_MM) / grid).ceil() * grid
}

fn names(n: usize) -> String {
    match n {
        1 => "1 copy".to_owned(),
        n => format!("{n} copies"),
    }
}

impl CopiesWindow {
    fn row(&self, grid: f64) -> Row {
        Row {
            count: self.count,
            step: if self.way == 0 {
                Point::new(self.step_mm, self.aside_mm)
            } else {
                Point::new(self.aside_mm, self.step_mm)
            },
            grid,
        }
    }
}

impl NovoApp {
    pub(super) fn open_copies(&mut self) {
        let items = self.selection();
        let size = self.canvas.schematic_ref().and_then(|v| v.selection_size());
        let (Some(page), Some(size), false) = (self.current_page, size, items.is_empty()) else {
            self.message(Level::Info, "Select the circuit to copy first");
            return;
        };
        let mut win = CopiesWindow {
            page,
            items,
            size,
            count: 2,
            way: 0,
            step_mm: 0.0,
            aside_mm: 0.0,
            tried: None,
            picture: PagePicture::new(),
        };
        self.free_copy_step(&mut win);
        self.wb.engineering.copies = Some(win);
    }

    /// The step to begin with, the way the window says: room beside the circuit, and past what
    /// stands there.
    fn free_copy_step(&self, win: &mut CopiesWindow) {
        let grid = self.snap_step();
        let size = if win.way == 0 { win.size.0 } else { win.size.1 };
        (win.step_mm, win.aside_mm) = (natural_step(size, grid), 0.0);
        if let Some(doc) = self.backend.document() {
            let (project, row) = (doc.project(), win.row(grid));
            let catalog = self.editor_catalog();
            let step = copies::free_step(project, catalog, &win.items, win.page, row);
            win.step_mm = if win.way == 0 { step.x } else { step.y };
        }
    }

    fn snap_step(&self) -> f64 {
        self.canvas.schematic_ref().map_or(0.0, |v| v.editor.grid)
    }

    pub(super) fn make_copies(&mut self, page: PageId, items: &[AnyId], row: Row) {
        let Some(catalog) = self.canvas.schematic_ref().map(|v| &v.editor.catalog) else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Copies in a row", |tx| {
            copies::make_row(tx, catalog, items, page, row)
        }) {
            Ok((new, changes)) => {
                self.changed_outside_canvas(&changes);
                if let Some(view) = self.canvas.schematic() {
                    view.select_ids(&new);
                }
                self.message(Level::Info, format!("Made {}", names(row.count)));
            }
            Err(e) => {
                let said = e.to_string();
                let why = said.strip_prefix("invalid project data: ").unwrap_or(&said);
                self.refuse(Level::Error, format!("Copies in a row: {why}"));
            }
        }
    }

    pub(super) fn copies_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.copies.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        // Another page was opened: what was selected is not in view any more.
        if self.current_page != Some(win.page) || project.page(win.page).is_none() {
            return;
        }
        let grid = self.snap_step();
        let row = win.row(grid);
        if win
            .tried
            .as_ref()
            .is_none_or(|(r, of, _)| *r != project.revision() || *of != row)
        {
            let first = win.tried.is_none();
            let tried = copies::try_row(project, self.editor_catalog(), &win.items, win.page, row);
            win.picture.set(
                scene_of(&tried.after, win.page, self.library()).into_scene(),
                first,
            );
            win.picture.mark(tried.new.iter().copied(), "new");
            win.tried = Some((project.revision(), row, tried));
        }
        let Some((_, _, tried)) = &win.tried else {
            return;
        };
        let was = win.way;
        let mut open = true;
        let mut make = false;
        super::panel::dialog(ctx, "Copies in a row", [760.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Copies the selected circuit several times, each one step further. Every \
copy gets the next free tags, and contacts copied with their coil keep to the copy. Copies stay \
inside the frame and off other symbols and wires.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("Copies");
                    let mut count = win.count as f64;
                    let field = novo_theme::kit::NumberField::new(&mut count)
                        .range(1.0..=MOST as f64)
                        .step(0.05)
                        .decimals(0)
                        .width(44.0);
                    if ui.add(field).changed() {
                        win.count = count as usize;
                    }
                    ui.add_space(8.0);
                    widgets::segmented(ui, &mut win.way, &["To the right", "Down"]);
                    ui.add_space(8.0);
                    ui.label("Step");
                    ui.add(
                        novo_theme::kit::NumberField::new(&mut win.step_mm)
                            .range(1.0..=1000.0)
                            .step(0.5)
                            .unit("mm")
                            .width(80.0),
                    )
                    .on_hover_text("From one copy to the next");
                    ui.label(if win.way == 0 {
                        "and down"
                    } else {
                        "and right"
                    });
                    ui.add(
                        novo_theme::kit::NumberField::new(&mut win.aside_mm)
                            .range(-500.0..=500.0)
                            .step(0.5)
                            .unit("mm")
                            .width(80.0),
                    )
                    .on_hover_text(
                        "Moves each copy that much further to the side, for a slanted row",
                    );
                });
                ui.add_space(4.0);
                match &tried.stopped {
                    Some(why) => {
                        let fit = match tried.fits {
                            0 => "No copy fits here".to_owned(),
                            1 => "1 copy fits here".to_owned(),
                            n => format!("{n} copies fit here"),
                        };
                        ui.label(format!("{fit}. The next one: {why}."));
                    }
                    None => {
                        ui.weak(format!("{} will be made", names(tried.fits)));
                    }
                }
                ui.add_space(4.0);
                let height = (ui.available_height() - 44.0).max(260.0);
                win.picture.show(ui, height);
                ui.add_space(6.0);
                make = ui
                    .add_enabled_ui(tried.fits > 0, |ui| {
                        let label = match tried.fits {
                            0 => "Make copies".to_owned(),
                            n => format!("Make {}", names(n)),
                        };
                        widgets::primary_button(ui, &label)
                    })
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if make {
            let row = Row {
                count: tried.fits,
                ..row
            };
            let items = std::mem::take(&mut win.items);
            self.make_copies(win.page, &items, row);
            return;
        }
        if win.way != was {
            self.free_copy_step(&mut win);
        }
        if open {
            self.wb.engineering.copies = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_row_of_copies_stops_at_what_is_in_the_way_and_is_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let first = d.place("coil", 60.0, 60.0);
        d.place("coil", 160.0, 60.0);
        d.frame();
        let view = d.app.canvas.schematic().unwrap();
        view.select_ids(&[first.into()]);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.copies"));
        d.app.run_command(&ctx, "edit.copies", None);
        {
            let win = d.app.wb.engineering.copies.as_mut().unwrap();
            win.count = 6;
            win.step_mm = 25.0;
        }
        d.frame();
        d.frame();
        let win = d.app.wb.engineering.copies.as_ref().unwrap();
        let (_, row, tried) = win.tried.as_ref().unwrap();
        // 85, 110 and 135 are free; the second coil stands at 160.
        assert_eq!(tried.fits, 3, "{:?}", tried.stopped);
        assert!(tried.stopped.as_ref().unwrap().contains("K2"));
        let row = super::Row { count: 3, ..*row };
        let tags = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            let mut tags: Vec<_> = project.devices().map(|d| d.tag.to_string()).collect();
            tags.sort();
            tags
        };
        let was = tags(&d);
        let page = d.app.current_page.unwrap();
        d.app.make_copies(page, &[first.into()], row);
        let now = tags(&d);
        assert_eq!(now.len(), was.len() + 3, "{now:?}");
        assert!(now.iter().any(|t| t.ends_with("K5")), "{now:?}");
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(tags(&d), was);
    }

    #[test]
    fn a_copy_goes_past_a_wire_that_stands_beside_the_circuit() {
        use novo_core::Endpoint;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let coil = d.place("coil", 60.0, 100.0);
        let (top, foot) = (d.place("coil", 80.0, 40.0), d.place("coil", 80.0, 160.0));
        let page = d.app.current_page.unwrap();
        let doc = d.app.backend.document_mut().unwrap();
        let (_, changes) = doc
            .transact("wire", |tx| {
                for w in tx.project().wires().map(|w| w.id).collect::<Vec<_>>() {
                    tx.remove(w)?;
                }
                tx.connect_on(page, Endpoint::pin(top, 1), Endpoint::pin(foot, 0))
            })
            .unwrap();
        d.app.changed_outside_canvas(&changes);
        d.app.canvas.schematic().unwrap().select_ids(&[coil.into()]);
        d.frame();
        d.app.open_copies();
        d.app.wb.engineering.copies.as_mut().unwrap().count = 1;
        d.frame();
        let win = d.app.wb.engineering.copies.as_mut().unwrap();
        assert_eq!(win.tried.as_ref().unwrap().2.fits, 1);
        assert!(win.step_mm > 24.0, "past the wire: {} mm", win.step_mm);
        win.step_mm = 20.0;
        d.frame();
        d.frame();
        let win = d.app.wb.engineering.copies.as_ref().unwrap();
        let why = win.tried.as_ref().unwrap().2.stopped.as_ref().unwrap();
        assert!(why.to_lowercase().contains("wire"), "{why}");
    }
}
