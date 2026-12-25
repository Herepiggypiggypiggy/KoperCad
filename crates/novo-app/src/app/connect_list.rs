//! Connections from a list: the `wire.list` command. Pasted lines such as `K1:A1  X1:5  12  BU  1.5`
//! draw the wires between points that stand on the drawing, as one undo step. The window says what
//! every line does before anything is drawn. The work is `novo_editor::connect_list`.
//!
//! Where the user finds it: Draw > Arrange > Insert on page > Connections from a list, or Ctrl+K
//! "connection list", then paste the lines (or cells from Excel).

use eframe::egui;
use novo_editor::connect_list::{self, Line, Outcome};

use super::{Level, NovoApp};
use crate::theme::ui_palette;

/// What the window worked out for one text and one state of the project.
struct Preview {
    text: String,
    revision: u64,
    lines: Vec<Line>,
    outcomes: Vec<Outcome>,
}

/// The window while it is open.
#[derive(Default)]
pub(crate) struct ConnectListWindow {
    pub(super) text: String,
    preview: Option<Preview>,
    focus: bool,
}

impl NovoApp {
    pub(super) fn open_connect_list(&mut self) {
        if self.backend.document().is_some() {
            self.wb.sheet_windows.connect_list = Some(ConnectListWindow {
                focus: true,
                ..ConnectListWindow::default()
            });
        }
    }

    fn connect_list_preview(&self, text: &str) -> Option<Preview> {
        let project = self.backend.document()?.project();
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let lines = connect_list::parse(text);
        let outcomes = connect_list::preview(project, catalog, &lines);
        Some(Preview {
            text: text.to_owned(),
            revision: project.revision(),
            lines,
            outcomes,
        })
    }

    /// Draws the lines of the list that can be drawn. Says whether it did.
    pub(super) fn connect_from_list(&mut self, text: &str) -> bool {
        let Some(found) = self.connect_list_preview(text) else {
            return false;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        let done = doc.transact("Connections from a list", |tx| {
            connect_list::apply(tx, catalog, &found.lines, &found.outcomes)
        });
        match done {
            Ok((drawn, changes)) => {
                self.changed_outside_canvas(&changes);
                let left = found
                    .outcomes
                    .iter()
                    .filter(|o| matches!(o, Outcome::Left(_)))
                    .count();
                let rest = match left {
                    0 => String::new(),
                    1 => ", 1 line not drawn".to_owned(),
                    n => format!(", {n} lines not drawn"),
                };
                let drawn = match drawn {
                    1 => "1 connection".to_owned(),
                    n => format!("{n} connections"),
                };
                self.message(Level::Info, format!("{drawn} drawn{rest}"));
                true
            }
            Err(e) => {
                self.message(Level::Error, format!("Connections from a list: {e}"));
                false
            }
        }
    }

    pub(super) fn connect_list_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.sheet_windows.connect_list.take() else {
            return;
        };
        let revision = self
            .backend
            .document()
            .map_or(0, |d| d.project().revision());
        let stale = win
            .preview
            .as_ref()
            .is_none_or(|p| p.text != win.text || p.revision != revision);
        if stale {
            win.preview = self.connect_list_preview(&win.text);
        }
        let page_name = |id| {
            let doc = self.backend.document();
            let page = doc.and_then(|d| d.project().page(id));
            page.map_or_else(String::new, |p| p.name.clone())
        };
        let p = ui_palette();
        let mut open = true;
        let mut draw = false;
        super::panel::dialog(ctx, "Connections from a list", [560.0, 480.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Connections");
                    crate::app::window_help::add(
                        ui.ctx(),
                        "One wire per line: the two ends as device:point, then in any order a wire \
number, a colour (BU, GNYE) and a cross-section (1.5 or 2.5mm2). Cells copied from Excel work too. \
Both devices must stand on the drawing. Two points on different pages get a link with one name.",
                    );
                });
                let edit = egui::TextEdit::multiline(&mut win.text)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("K1:A1  X1:5  12  BU  1.5\nK1:A2  X1:6  13  BU  1.5")
                    .code_editor();
                let response = egui::ScrollArea::vertical()
                    .id_salt("connect_list_text")
                    .max_height(140.0)
                    .show(ui, |ui| ui.add(edit))
                    .inner;
                if win.focus {
                    if response.has_focus() {
                        win.focus = false;
                    } else {
                        response.request_focus();
                        ui.ctx().request_repaint();
                    }
                }
                let Some(preview) = &win.preview else {
                    return;
                };
                let count =
                    |f: fn(&Outcome) -> bool| preview.outcomes.iter().filter(|o| f(o)).count();
                let ready = count(Outcome::draws);
                let there = count(|o| matches!(o, Outcome::Connected));
                let left = count(|o| matches!(o, Outcome::Left(_)));
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{ready} to draw, {there} connected already"));
                    if left > 0 {
                        ui.colored_label(p.warning, format!("{left} left out"));
                    }
                });
                let button =
                    egui::Button::new(format!("Draw {ready}")).min_size(egui::vec2(140.0, 28.0));
                if ui.add_enabled(ready > 0, button).clicked() {
                    draw = true;
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("connect_list_rows")
                    .show(ui, |ui| {
                        for (line, outcome) in preview.lines.iter().zip(&preview.outcomes) {
                            ui.add(egui::Label::new(&line.text).wrap());
                            let (color, text) = match outcome {
                                Outcome::Wire(page) => {
                                    (p.success, format!("a wire on page {}", page_name(*page)))
                                }
                                Outcome::Link(name, [a, b]) => (
                                    p.success,
                                    format!(
                                        "link {name} between pages {} and {}",
                                        page_name(*a),
                                        page_name(*b)
                                    ),
                                ),
                                Outcome::Connected => {
                                    (p.text_secondary, "connected already".to_owned())
                                }
                                Outcome::Left(why) => (p.error, format!("left out: {why}")),
                            };
                            let text = egui::RichText::new(format!("   {text}")).color(color);
                            ui.add(egui::Label::new(text).wrap());
                            ui.add_space(2.0);
                        }
                    });
            });
        if draw && self.connect_from_list(&win.text) {
            return;
        }
        if open {
            self.wb.sheet_windows.connect_list = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_pasted_line_connects_two_drawn_coils() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 80.0);
        d.place("coil", 140.0, 80.0);
        assert!(crate::app::workbench::app_runs("wire.list"));
        d.app.run_command(&ctx, "wire.list", None);
        d.frame();
        let win = d.app.wb.sheet_windows.connect_list.as_mut().unwrap();
        win.text = "K1:A2 K2:A2 5 BU\nK7:A1 K1:A1".into();
        d.frame();
        let text = "K1:A2 K2:A2 5 BU\nK7:A1 K1:A1";
        assert!(d.app.connect_from_list(text));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        let wires: Vec<_> = project.wires().collect();
        assert_eq!(wires.len(), 1);
        assert_eq!(wires[0].color.as_deref(), Some("BU"));
        assert_eq!(wires[0].number.as_deref(), Some("5"));
    }
}
