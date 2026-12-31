//! Make room: the `edit.make_room` command. Pushes everything beside the selection on, so another
//! circuit fits in, or closes a gap. Wires and frames that cross the line get longer. The page is
//! shown as it will be before anything changes. The work is `novo_editor::make_room`.
//!
//! Where the user finds it: right-click the selection > Arrange > Make room, or Ctrl+K "make room".

use eframe::egui;
use novo_core::{AnyId, PageId};
use novo_editor::make_room::{Room, Tried, make_room, sides_of, try_room};
use novo_theme::widgets;

use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// Room for one more circuit, in mm.
const USUAL_MM: f64 = 40.0;
const SIDES: [&str; 4] = ["Right of it", "Left of it", "Below it", "Above it"];

/// The window while it is open.
pub(crate) struct MakeRoomWindow {
    page: PageId,
    /// Where the selection begins and ends, across and down.
    across: (f64, f64),
    down: (f64, f64),
    /// Which of [`SIDES`].
    pub(super) side: usize,
    pub(super) by_mm: f64,
    /// 0 makes room, 1 closes a gap.
    pub(super) way: usize,
    /// The page as it was tried, for this revision.
    pub(super) tried: Option<(u64, Room, Tried)>,
    picture: PagePicture,
}

impl MakeRoomWindow {
    pub(super) fn room(&self) -> Room {
        // A hair before the selection: it moves with the rest.
        const BEFORE: f64 = 0.01;
        let from = match self.side {
            0 => self.across.1,
            1 => self.across.0 - BEFORE,
            2 => self.down.1,
            _ => self.down.0 - BEFORE,
        };
        Room {
            right: self.side < 2,
            from,
            by: if self.way == 0 {
                self.by_mm
            } else {
                -self.by_mm
            },
        }
    }
}

impl NovoApp {
    pub(super) fn open_make_room(&mut self) {
        let items: Vec<AnyId> = self.selection();
        let sides = |right| {
            let project = self.backend.document()?.project();
            sides_of(project, self.editor_catalog(), &items, right)
        };
        let (Some(page), Some(across), Some(down)) = (self.current_page, sides(true), sides(false))
        else {
            self.message(Level::Info, "Select what to make room beside first");
            return;
        };
        self.wb.engineering.make_room = Some(MakeRoomWindow {
            page,
            across,
            down,
            side: 0,
            by_mm: USUAL_MM,
            way: 0,
            tried: None,
            picture: PagePicture::new(),
        });
    }

    pub(super) fn do_make_room(&mut self, page: PageId, room: Room) {
        let Some(catalog) = self.canvas.schematic_ref().map(|v| &v.editor.catalog) else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let (name, done) = if room.by < 0.0 {
            ("Close a gap", "Closed")
        } else {
            ("Make room", "Made room for")
        };
        match doc.transact(name, |tx| make_room(tx, catalog, page, room)) {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(Level::Info, format!("{done} {} mm", room.by.abs()));
            }
            Err(e) => self.refuse(Level::Error, format!("{name}: {e}")),
        }
    }

    pub(super) fn make_room_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.make_room.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        // Another page was opened: what was selected is not in view any more.
        if self.current_page != Some(win.page) || project.page(win.page).is_none() {
            return;
        }
        // The project changed under the window: the place that was measured may be gone.
        if (win.tried.as_ref()).is_some_and(|(r, _, _)| *r != project.revision()) {
            return;
        }
        let room = win.room();
        if (win.tried.as_ref()).is_none_or(|(_, of, _)| *of != room) {
            let first = win.tried.is_none();
            let tried = try_room(project, self.editor_catalog(), win.page, room);
            win.picture.set(
                scene_of(&tried.after, win.page, self.library()).into_scene(),
                first,
            );
            win.picture.mark(tried.changed.iter().copied(), "");
            win.tried = Some((project.revision(), room, tried));
        }
        let Some((_, _, tried)) = &win.tried else {
            return;
        };
        let mut open = true;
        let mut make = false;
        super::panel::dialog(ctx, "Make room", [760.0, 560.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Pushes everything on one side of the selection on, so there is room for \
another circuit, or pulls it closer to close a gap. Wires that cross get longer and keep their \
corners, and frames grow with what they stand around. Tags, numbers and connections stay.",
                );
                ui.horizontal_wrapped(|ui| {
                    widgets::segmented(ui, &mut win.way, &["Make room", "Close a gap"]);
                    ui.add_space(8.0);
                    widgets::segmented(ui, &mut win.side, &SIDES);
                    ui.add_space(8.0);
                    ui.label("By");
                    ui.add(
                        novo_theme::kit::NumberField::new(&mut win.by_mm)
                            .range(1.0..=1000.0)
                            .step(0.5)
                            .unit("mm")
                            .width(80.0),
                    );
                });
                ui.add_space(4.0);
                match &tried.stopped {
                    Some(why) => ui.label(format!("{why}.")),
                    None => ui.weak("Marked: what moves or changes length"),
                };
                ui.add_space(4.0);
                let height = (ui.available_height() - 44.0).max(260.0);
                win.picture.show(ui, height);
                ui.add_space(6.0);
                make = ui
                    .add_enabled_ui(tried.stopped.is_none(), |ui| {
                        let label = if win.way == 0 {
                            "Make the room"
                        } else {
                            "Close the gap"
                        };
                        widgets::primary_button(ui, label)
                    })
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if make {
            self.do_make_room(win.page, room);
            return;
        }
        if open {
            self.wb.engineering.make_room = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn room_beside_the_selection_moves_the_rest_in_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let first = d.place("coil", 60.0, 60.0);
        let second = d.place("coil", 100.0, 60.0);
        d.frame();
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[first.into()]);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.make_room"));
        d.app.run_command(&ctx, "edit.make_room", None);
        d.frame();
        let win = d.app.wb.engineering.make_room.as_ref().unwrap();
        assert_eq!(win.tried.as_ref().unwrap().2.stopped, None);
        let (page, room) = (win.page, win.room());
        let x = |d: &Drive, s| {
            let project = d.app.backend.document().unwrap().project();
            project.symbol(s).unwrap().placement.origin.x
        };
        d.app.do_make_room(page, room);
        d.frame();
        assert_eq!((x(&d, first), x(&d, second)), (60.0, 140.0));
        assert!(
            d.app.wb.engineering.make_room.is_none(),
            "what it measured has moved"
        );
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!((x(&d, first), x(&d, second)), (60.0, 100.0));
        // The gap left of the second one, up to the first, closes to a few millimetres.
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[second.into()]);
        d.frame();
        d.app.open_make_room();
        let win = d.app.wb.engineering.make_room.as_mut().unwrap();
        (win.side, win.way, win.by_mm) = (1, 1, 500.0);
        d.frame();
        d.frame();
        let win = d.app.wb.engineering.make_room.as_ref().unwrap();
        let why = win.tried.as_ref().unwrap().2.stopped.as_ref().unwrap();
        assert!(why.contains("at most"), "{why}");
    }
}
