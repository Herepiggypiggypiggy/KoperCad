//! Location frames: the `edit.location_frame` command. A dashed frame on the page with a place as
//! its caption (`+FLD`, `=A2+PUMP`) says where the devices inside it are. The window draws one round
//! the selected symbols and gives the devices of a frame its place in their tags. The rules are
//! those of `novo_editor::location_frame`; Drawing check lists what still says another place.
//!
//! Where the user finds it: right-click a symbol > Location frame, or Ctrl+K "location frame".

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{AnyId, DeviceTag, PageId, Project, SymbolId, TextId};
use novo_editor::location_frame::{Misplaced, devices_in, frame_round, frames, misplaced};
use novo_editor::location_frame::{place_of, put_in_place};
use novo_theme::widgets;

use super::{Level, NovoApp};

/// The places the project has: of its pages and of its devices.
fn places(project: &Project) -> Vec<String> {
    let devices = project.devices().map(|d| d.tag.parent());
    let all: BTreeSet<String> = (project.pages().map(|p| p.structure.clone()))
        .chain(devices)
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect();
    all.into_iter().collect()
}

impl NovoApp {
    pub(super) fn toggle_location_frame(&mut self) {
        let window = &mut self.wb.engineering.location_frame;
        *window = window.is_none().then(String::new);
    }

    /// Draws the frame and moves the devices in it, as one undo step.
    pub(super) fn draw_location_frame(
        &mut self,
        page: PageId,
        symbols: &[SymbolId],
        place: &DeviceTag,
    ) {
        let Some(catalog) = self.canvas.schematic_ref().map(|v| &v.editor.catalog) else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Location frame", |tx| {
            let frame = frame_round(tx, catalog, page, symbols, place)?;
            let mut wrong = misplaced(tx.project(), catalog, page);
            wrong.retain(|w| Some(w.frame) == frame);
            Ok(put_in_place(tx, &wrong)?.len())
        });
        self.said_location(done);
    }

    fn place_devices(&mut self, wrong: &[Misplaced]) {
        if let Some(doc) = self.backend.document_mut() {
            let done = doc.transact("Location of devices", |tx| {
                Ok(put_in_place(tx, wrong)?.len())
            });
            self.said_location(done);
        }
    }

    fn said_location(&mut self, done: novo_core::Result<(usize, novo_core::ChangeSet)>) {
        match done {
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let devices = if n == 1 { "device has" } else { "devices have" };
                self.message(Level::Info, format!("{n} {devices} a new location"));
            }
            Err(e) => self.refuse(Level::Error, format!("Location frame: {e}")),
        }
    }

    pub(super) fn location_frame_window(&mut self, ctx: &egui::Context) {
        let Some(mut typed) = self.wb.engineering.location_frame.take() else {
            return;
        };
        let (Some(page), Some(doc)) = (self.current_page, self.backend.document()) else {
            return;
        };
        let project = doc.project();
        let symbols: Vec<SymbolId> = (self.selection().into_iter())
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .collect();
        let catalog = self.editor_catalog();
        let there = frames(project, page);
        let inside = devices_in(project, catalog, page);
        let wrong = misplaced(project, catalog, page);
        let place = place_of(&typed);
        let mut open = true;
        let mut draw = false;
        let mut show: Option<TextId> = None;
        let mut put: Option<Vec<Misplaced>> = None;
        super::panel::dialog(ctx, "Location frames", [360.0, 300.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "A frame with a location or a function as its caption, such as +FLD or =A2, says \
where the devices inside it are. Their tags take that place. A device goes where its main symbol \
stands; a terminal strip only when all its terminals on the drawings are in the frame.",
                );
                widgets::section_label(ui, "Round the selected symbols");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut typed)
                            .hint_text("+FLD")
                            .desired_width(130.0),
                    );
                    ui.menu_button("Pick", |ui| {
                        for name in places(project) {
                            if ui.button(&name).clicked() {
                                typed = name;
                                ui.close();
                            }
                        }
                    });
                    let ready = place.is_some() && !symbols.is_empty();
                    draw = ui
                        .add_enabled_ui(ready, |ui| widgets::primary_button(ui, "Draw frame"))
                        .inner
                        .clicked();
                });
                if symbols.is_empty() {
                    ui.weak("Select the symbols that stand there first");
                } else if place.is_none() && !typed.trim().is_empty() {
                    ui.weak("A place starts with + (location) or = (function)");
                }
                ui.add_space(6.0);
                widgets::section_label(ui, "On this page");
                if there.is_empty() {
                    ui.weak("No frame names a place yet");
                }
                for frame in &there {
                    let all = inside.iter().filter(|(_, _, f)| f.id == frame.id).count();
                    let mine: Vec<Misplaced> =
                        wrong.iter().filter(|w| w.frame == frame.id).cloned().collect();
                    ui.horizontal(|ui| {
                        let devices = if all == 1 { "device" } else { "devices" };
                        let name = format!("{}: {all} {devices}", frame.place);
                        if ui.link(name).on_hover_text("Show the frame").clicked() {
                            show = Some(frame.id);
                        }
                        if mine.is_empty() {
                            return;
                        }
                        let tags: Vec<String> = mine
                            .iter()
                            .filter_map(|w| Some(project.device(w.device)?.tag.to_string()))
                            .collect();
                        let words = format!("Put {} there", mine.len());
                        if ui.button(words).on_hover_text(tags.join("\n")).clicked() {
                            put = Some(mine);
                        }
                    });
                }
            });
        if draw && let Some(place) = &place {
            self.draw_location_frame(page, &symbols, place);
        }
        if let Some(wrong) = put {
            self.place_devices(&wrong);
        }
        if let (Some(id), Some(view)) = (show, self.canvas.schematic()) {
            view.select_ids(&[id.into()]);
        }
        if open {
            self.wb.engineering.location_frame = Some(typed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_frame_round_the_selection_moves_its_devices_in_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let coil = d.place("coil", 60.0, 60.0);
        d.place("coil", 160.0, 60.0);
        assert!(crate::app::workbench::app_runs("edit.location_frame"));
        d.app.run_command(&ctx, "edit.location_frame", None);
        d.frame();
        assert!(
            d.app.wb.engineering.location_frame.is_some(),
            "the window is open"
        );
        let page = d.app.current_page.unwrap();
        let tags = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            let mut tags: Vec<_> = project.devices().map(|d| d.tag.to_string()).collect();
            tags.sort();
            tags
        };
        let was = tags(&d);
        let place = place_of("+FLD").unwrap();
        d.app.draw_location_frame(page, &[coil], &place);
        d.frame();
        let now = tags(&d);
        assert_eq!(
            now.iter().filter(|t| t.contains("+FLD")).count(),
            1,
            "{now:?}"
        );
        assert!(
            places(d.app.backend.document().unwrap().project())
                .iter()
                .any(|p| p == "+FLD")
        );
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(tags(&d), was);
    }
}
