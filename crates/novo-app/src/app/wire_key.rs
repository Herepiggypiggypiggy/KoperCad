//! Colour wires by: the `view.wire_colours` command. The wires on screen take a colour by their
//! potential, cross-section, colour code or cable, or by what is still missing, and a small
//! window is the legend with the number of wires. It is a way to look: the project, the PDF and
//! the print stay as they are, and closing the window gives the drawing its own colours back.
//!
//! Where the user finds it: View > Layers > Colour wires by..., or Ctrl+K "wire colours" (with
//! `potential`, `section`, `colour`, `cable`, `missing` or `off` it acts at once).

use eframe::egui;
use novo_canvas::Color;
use novo_canvas::model::{WireColoring, WireKey};

use super::NovoApp;
use crate::theme;

fn row(ui: &mut egui::Ui, color: Color, text: &str, wires: usize) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 12.0), egui::Sense::hover());
        let line = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 4.0));
        ui.painter()
            .rect_filled(line, 1.0, theme::on_screen(color));
        ui.label(text);
        ui.weak(wires.to_string());
    });
}

impl NovoApp {
    pub(super) fn open_wire_key(&mut self, argument: Option<&str>) {
        let word = argument.map(|a| a.trim().to_lowercase());
        let typed = WireKey::ALL
            .into_iter()
            .find(|k| word.as_deref() == Some(k.word()));
        if word.as_deref() == Some("off") {
            self.colour_wires(None);
            return;
        }
        let key = typed.or(theme::wire_key()).unwrap_or(WireKey::Potential);
        self.colour_wires(Some(key));
    }

    fn colour_wires(&mut self, key: Option<WireKey>) {
        self.wb.engineering.wire_key = key.is_some();
        if theme::set_wire_key(key) {
            self.canvas.restyle();
        }
    }

    pub(super) fn wire_key_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.wire_key {
            return;
        }
        let (Some(key), Some(project)) = (
            theme::wire_key(),
            self.backend.document().map(|d| d.project()),
        ) else {
            // The project was closed: the next one starts in its own colours.
            self.colour_wires(None);
            return;
        };
        let coloring = WireColoring::of_project(project, key);
        let mut next = key;
        let mut open = true;
        super::panel::dialog(ctx, "Colour wires by", [300.0, 320.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "Shows on the drawing which wires belong together. Only the screen changes: \
the project, the PDF and the print keep their colours. Close this window to go back.",
                );
                let choices = WireKey::ALL.map(|k| (k, k.label()));
                novo_theme::kit::dropdown_of_sized(ui, "wire_key", &mut next, &choices, 220.0);
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for r in &coloring.rows {
                        row(ui, r.color, &r.value, r.wires);
                    }
                    if coloring.without > 0 {
                        let faint = theme::model_style().wire.color.with_alpha(90);
                        row(ui, faint, key.nothing(), coloring.without);
                    }
                    if coloring.rows.is_empty() && coloring.without == 0 {
                        ui.weak("No wires in this project yet");
                    }
                });
            });
        if !open {
            self.colour_wires(None);
        } else if next != key {
            self.colour_wires(Some(next));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    // The choice is one for the whole program, so a second test beside this one would see it.
    #[test]
    fn a_typed_word_colours_at_once_and_closing_gives_the_colours_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        assert!(crate::app::workbench::app_runs("view.wire_colours"));
        d.app
            .run_command(&ctx, "view.wire_colours", Some("missing"));
        d.frame();
        assert!(d.app.wb.engineering.wire_key);
        assert_eq!(crate::theme::wire_key().map(|k| k.word()), Some("missing"));
        d.app.run_command(&ctx, "view.wire_colours", Some("off"));
        d.frame();
        assert!(!d.app.wb.engineering.wire_key);
        assert_eq!(crate::theme::wire_key(), None);
    }
}
