//! Insert on the page: the `draw.insert_object` command. One window that offers what can be put on a
//! drawing beside symbols and texts, so that the Draw menu needs one row for all of it.
//!
//! Where the user finds it: Draw > Arrange > Insert on the page..., or Ctrl+K "insert".

use eframe::egui;
use novo_theme::widgets;

use super::NovoApp;

/// What the window offers: the words on the button, what it says on hover, and the command it runs.
const CHOICES: [(&str, &str, &str); 5] = [
    (
        "Frame or line…",
        "A rectangle, line, arrow or ellipse: two clicks on the page",
        "draw.shape",
    ),
    (
        "Picture…",
        "A photo or logo from a file, in the drawing, the PDF and on paper",
        "draw.picture",
    ),
    (
        "Table…",
        "Cells typed here or pasted from a spreadsheet",
        "draw.table",
    ),
    (
        "Connections from a list…",
        "Paste lines that say which point goes to which; the wires are drawn",
        "wire.list",
    ),
    (
        "Circuit from text…",
        "Type a supply and what stands in each line; the circuit is drawn",
        "draw.text_circuit",
    ),
];

impl NovoApp {
    pub(super) fn insert_object_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.insert_object {
            return;
        }
        let mut open = true;
        let mut chosen = None;
        super::panel::dialog(ctx, "Insert on the page", [320.0, 200.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                super::window_help::add(
                    ui,
                    "Puts a shape, a table or a picture on the page. Pick one; hover a button to read what it does.",
                );
                for (label, hover, id) in CHOICES {
                    if widgets::ghost_button(ui, label)
                        .on_hover_text(hover)
                        .clicked()
                    {
                        chosen = Some(id);
                    }
                }
            });
        self.wb.engineering.insert_object = open && chosen.is_none();
        if let Some(id) = chosen {
            self.run_command(ctx, id, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_window_offers_commands_the_app_runs() {
        assert!(crate::app::workbench::app_runs("draw.insert_object"));
        for (_, _, id) in CHOICES {
            assert!(crate::app::workbench::app_runs(id), "{id}");
        }
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.run_command(&ctx, "draw.insert_object", None);
        d.frame();
        assert!(d.app.wb.engineering.insert_object);
    }
}
