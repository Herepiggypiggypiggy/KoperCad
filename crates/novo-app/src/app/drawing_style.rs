//! Drawing style: the `project.drawing_style` command. The sizes of tags and numbers and the weight
//! of the lines, for every page of the project. The choice is kept in the project and shows at once,
//! on the page, on paper and in the PDF.
//!
//! Where the user finds it: File > Project settings > Drawing style, or Ctrl+K "drawing style".

use eframe::egui;
use novo_canvas::model::{DrawingLook, LOOK_HEIGHTS, LOOK_LINES};
use novo_core::Value;

use super::{Level, NovoApp};

/// The bow of a wire over another, mm: well inside one step of the grid.
const HOP_MM: f32 = 1.2;

/// Ready-made looks; what they leave out is as usual.
fn presets() -> [(&'static str, &'static str, DrawingLook); 3] {
    let usual = DrawingLook::default();
    [
        ("Standard", "The look every project starts with", usual),
        (
            "Large",
            "For A3 sheets that are printed on A4 paper",
            DrawingLook {
                tag: 3.5,
                wire_number: 2.8,
                pin_number: 2.5,
                symbol_lines: 1.3,
                wire_lines: 1.3,
                ..usual
            },
        ),
        (
            "Fine",
            "For full sheets: thin lines and small numbers",
            DrawingLook {
                tag: 2.2,
                wire_number: 1.8,
                pin_number: 1.5,
                symbol_lines: 0.7,
                wire_lines: 0.7,
                ..usual
            },
        ),
    ]
}

impl NovoApp {
    pub(super) fn toggle_drawing_style(&mut self) {
        self.wb.project.drawing_style = match self.wb.project.drawing_style {
            Some(_) => None,
            None => (self.backend.document()).map(|d| DrawingLook::of_project(d.project())),
        };
    }

    pub(super) fn set_drawing_look(&mut self, look: DrawingLook) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Drawing style", |tx| {
            for (key, value) in look.properties() {
                novo_checks::standards::set_info_property(tx, key, value.map(Value::Float))?;
            }
            Ok(())
        });
        match done {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(Level::Error, format!("Drawing style: {e}")),
        }
    }

    pub(super) fn drawing_style_window(&mut self, ctx: &egui::Context) {
        let Some(mut typed) = self.wb.project.drawing_style.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let now = DrawingLook::of_project(project);
        let mut open = true;
        let mut settled = false;
        super::panel::dialog(ctx, "Drawing style", [360.0, 280.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "The sizes of tags and numbers and the weight of the lines on every page of \
this project, on screen, on paper and in the PDF. Texts look for a new free place when they grow.",
                );
                ui.horizontal(|ui| {
                    for (name, hint, look) in presets() {
                        if ui
                            .selectable_label(DrawingLook { hop: 0.0, ..typed } == look, name)
                            .on_hover_text(hint)
                            .clicked()
                        {
                            typed = DrawingLook {
                                hop: typed.hop,
                                ..look
                            };
                            settled = true;
                        }
                    }
                });
                ui.add_space(6.0);
                egui::Grid::new("drawing_style")
                    .num_columns(2)
                    .show(ui, |ui| {
                        let mut row = |name: &str, value: &mut f32, (low, high), unit: &str| {
                            ui.label(name);
                            // To two decimals: 2.2 as an f32 is 2.200000048.
                            let mut typed = (f64::from(*value) * 100.0).round() / 100.0;
                            let field = ui.add(
                                novo_theme::kit::NumberField::new(&mut typed)
                                    .range(f64::from(low)..=f64::from(high))
                                    .step(0.02)
                                    .unit(unit)
                                    .width(80.0),
                            );
                            if field.changed() {
                                *value = typed as f32;
                            }
                            // One undo step for a whole drag, not one for every pixel.
                            settled |= novo_theme::kit::number_committed(ui, &field);
                            ui.end_row();
                        };
                        row("Device tags", &mut typed.tag, LOOK_HEIGHTS, "mm");
                        row("Wire numbers", &mut typed.wire_number, LOOK_HEIGHTS, "mm");
                        row("Pin numbers", &mut typed.pin_number, LOOK_HEIGHTS, "mm");
                        row("Symbol lines", &mut typed.symbol_lines, LOOK_LINES, "x");
                        row("Wire lines", &mut typed.wire_lines, LOOK_LINES, "x");
                    });
                let mut hops = typed.hop > 0.0;
                if ui
                    .checkbox(&mut hops, "Crossing wires hop over each other")
                    .on_hover_text(
                        "Where two wires cross without being joined, one goes over the other in a \
                         small bow. A dot still marks where wires are joined",
                    )
                    .changed()
                {
                    typed.hop = if hops { HOP_MM } else { 0.0 };
                    settled = true;
                }
            });
        if settled && typed != now {
            self.set_drawing_look(typed);
        } else if !settled && !ctx.egui_is_using_pointer() && ctx.memory(|m| m.focused().is_none())
        {
            // Undo, or another project: the window follows.
            typed = now;
        }
        if open {
            self.wb.project.drawing_style = Some(typed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_look_is_kept_in_the_project_and_goes_back_with_undo() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(crate::app::workbench::app_runs("project.drawing_style"));
        d.app.run_command(&ctx, "project.drawing_style", None);
        d.frame();
        assert!(
            d.app.wb.project.drawing_style.is_some(),
            "the window is open"
        );
        let large = presets()[1].2;
        d.app.set_drawing_look(large);
        d.frame();
        assert_eq!(DrawingLook::of_project(d.doc().project()), large);
        d.frame();
        assert_eq!(
            d.app.wb.project.drawing_style,
            Some(large),
            "the window follows"
        );
        d.app.run_command(&ctx, "edit.undo", None);
        d.frame();
        assert_eq!(
            DrawingLook::of_project(d.doc().project()),
            DrawingLook::default()
        );
    }
}
