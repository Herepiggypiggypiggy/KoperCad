//! `edit.duplicate_series`: several copies of the selection at an even step, each with its
//! own next free tags, as one undo step.

use eframe::egui;
use novo_core::Point;

use super::{Level, NovoApp};

/// The most copies one series makes.
const MOST: u32 = 50;

#[derive(Debug)]
pub(in crate::app) struct Series {
    pub(in crate::app) copies: u32,
    /// The step between copies in millimetres, across and down.
    pub(in crate::app) across: f64,
    pub(in crate::app) down: f64,
}

impl NovoApp {
    pub(super) fn open_series(&mut self) {
        let selection = self.selection();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let xs: Vec<f64> = selection
            .iter()
            .filter_map(|id| match id {
                novo_core::AnyId::Symbol(s) => project.symbol(*s).map(|s| s.placement.origin.x),
                _ => None,
            })
            .collect();
        if xs.is_empty() {
            self.message(Level::Info, "Select the circuit to repeat first");
            return;
        }
        let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        // Next to the selection: its width and a gap of 20 mm.
        self.wb.series = Some(Series {
            copies: 3,
            across: hi - lo + 20.0,
            down: 0.0,
        });
    }

    pub(super) fn series_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.wb.series.take() else {
            return;
        };
        let mut make = false;
        let modal = crate::app::panel::modal(
            ctx,
            "duplicate_series",
            "Duplicate as a series",
            [340.0, 0.0],
            |ui| {
                egui::Grid::new("series_grid")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Copies");
                        ui.add(egui::DragValue::new(&mut state.copies).range(1..=MOST));
                        ui.end_row();
                        ui.label("Step across");
                        ui.add(
                            egui::DragValue::new(&mut state.across)
                                .suffix(" mm")
                                .speed(1.0),
                        );
                        ui.end_row();
                        ui.label("Step down");
                        ui.add(
                            egui::DragValue::new(&mut state.down)
                                .suffix(" mm")
                                .speed(1.0),
                        );
                        ui.end_row();
                    });
                ui.weak("Each copy gets the next free device tags.");
                ui.add_space(8.0);
                make = ui.button("Make the copies").clicked();
            },
        );
        if make {
            self.make_series(&state);
            return;
        }
        if !modal.should_close() {
            self.wb.series = Some(state);
        }
    }

    pub(in crate::app) fn make_series(&mut self, state: &Series) {
        let Some(page) = self.current_page else {
            return;
        };
        let selection = self.selection();
        let step = Point::new(state.across, state.down);
        if step == Point::ZERO {
            self.message(
                Level::Info,
                "Give the copies a step, or they sit on top of each other",
            );
            return;
        }
        let count = state.copies.clamp(1, MOST);
        let done = self.with_editor(|_, doc| {
            doc.transact("Duplicate as a series", |tx| {
                novo_workflow::duplicate::series(tx, &selection, page, step, count)
            })
        });
        match done {
            Some(Ok((copies, changes))) => {
                self.changed_outside_canvas(&changes);
                let ids: Vec<_> = copies.iter().flat_map(|c| c.new_ids()).collect();
                if let Some(view) = self.canvas.schematic() {
                    view.select_ids(&ids);
                    view.canvas
                        .reveal(ids.iter().map(|&id| novo_canvas::model::item_id(id)));
                }
                self.message(Level::Info, format!("Made {count} copies"));
            }
            Some(Err(e)) => self.message(Level::Warning, format!("No copies made: {e}")),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::gate1_tests::Drive;
    use crate::actions::Action;
    use novo_core::AnyId;

    #[test]
    fn a_series_places_copies_at_an_even_step_with_new_tags() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let breaker = d.place("mcb3", 40.0, 48.0);
        d.frame();
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[AnyId::Symbol(breaker)]);
        d.app.run_command(&ctx, "edit.duplicate_series", None);
        let state = d.app.wb.series.take().expect("open");
        d.app.make_series(&state);
        d.frame();
        let project = d.doc().project();
        assert_eq!(project.symbols().count(), 4);
        let mut xs: Vec<f64> = project.symbols().map(|s| s.placement.origin.x).collect();
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs[1] - xs[0], xs[3] - xs[2]);
        let tags: std::collections::BTreeSet<String> =
            project.devices().map(|dev| dev.tag.to_string()).collect();
        assert_eq!(tags.len(), 4, "{tags:?}");
    }
}

impl NovoApp {
    /// Selects every symbol on the shown page that is drawn with a symbol of the selection.
    pub(super) fn select_similar(&mut self) {
        let selection = self.selection();
        let (Some(page), Some(doc)) = (self.current_page, self.backend.document()) else {
            return;
        };
        let project = doc.project();
        let kinds: std::collections::BTreeSet<_> = selection
            .iter()
            .filter_map(|id| match id {
                novo_core::AnyId::Symbol(s) => project.symbol(*s).map(|s| s.symbol.clone()),
                _ => None,
            })
            .collect();
        if kinds.is_empty() {
            self.message(Level::Info, "Select a symbol first");
            return;
        }
        let ids: Vec<novo_core::AnyId> = project
            .symbols()
            .filter(|s| s.page == page && kinds.contains(&s.symbol))
            .map(|s| novo_core::AnyId::Symbol(s.id))
            .collect();
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(&ids);
        }
        self.message(Level::Info, format!("Selected {} on this page", ids.len()));
    }

    pub(super) fn zoom_to_selection(&mut self) {
        let selection = self.selection();
        if let Some(view) = self.canvas.schematic() {
            view.canvas
                .zoom_to(selection.iter().map(|&id| novo_canvas::model::item_id(id)));
        }
    }
}
