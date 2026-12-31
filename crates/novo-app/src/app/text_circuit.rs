//! Circuit from text: the `draw.text_circuit` command. One line such as `L, F1 mcb 1p, S1
//! pushbutton nc, S2 pushbutton no | K1 no, K1 contactor coil, N` becomes a drawn, wired and fed
//! circuit at a free place on the page, as one undo step. The window says what it reads in every
//! piece before anything is drawn. The work is `novo_editor::text_circuit`.
//!
//! Where the user finds it: Draw > Arrange > Insert on page > Circuit from text, or Ctrl+K
//! "circuit from text".

use eframe::egui;
use novo_core::{AnyId, SymbolId};
use novo_editor::text_circuit::{self, Piece};

use super::{Level, NovoApp};
use crate::theme::ui_palette;

/// The window while it is open.
#[derive(Default)]
pub(crate) struct TextCircuitWindow {
    pub(super) text: String,
    focus: bool,
    /// Why the last try drew nothing.
    refused: Option<String>,
}

/// What the empty field shows.
const HINT: &str = text_circuit::EXAMPLES[0].1;

impl NovoApp {
    pub(super) fn open_text_circuit(&mut self) {
        if self.current_page().is_none() {
            self.message(Level::Info, "Open a drawing page first");
            return;
        }
        self.wb.sheet_windows.text_circuit = Some(TextCircuitWindow {
            focus: true,
            ..TextCircuitWindow::default()
        });
    }

    fn free_tags(&self, text: &str) -> String {
        match self.backend.document() {
            Some(doc) => text_circuit::with_free_tags(doc.project(), text),
            None => text.to_owned(),
        }
    }

    fn selected_drawn_symbols(&self) -> Vec<SymbolId> {
        let symbol = |id: &AnyId| match id {
            AnyId::Symbol(s) => Some(*s),
            _ => None,
        };
        self.selection().iter().filter_map(symbol).collect()
    }

    /// The selected circuit as text, its devices renamed to free numbers.
    fn selected_circuit_text(&self) -> Result<String, String> {
        let doc = self.backend.document().ok_or("No project is open")?;
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let symbols = self.selected_drawn_symbols();
        let text = text_circuit::write(doc.project(), catalog, &symbols)?;
        Ok(self.free_tags(&text))
    }

    /// Every line that is not empty, with its pieces.
    fn read_text_circuit(&self, text: &str) -> Vec<Vec<(String, Result<Piece, String>)>> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        text.lines()
            .map(|line| text_circuit::parse(doc.project(), catalog, line))
            .filter(|pieces| !pieces.is_empty())
            .collect()
    }

    /// Draws the circuit on the page in sight and selects it; why not, when it can't.
    pub(super) fn draw_text_circuit(&mut self, text: &str) -> Result<(), String> {
        let read = self.read_text_circuit(text);
        let circuits: Vec<Vec<Piece>> = read
            .into_iter()
            .map(|line| line.into_iter().map(|p| p.1).collect())
            .collect::<Result<_, _>>()?;
        let page = self.current_page().ok_or("Open a drawing page first")?;
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let doc = self.backend.document_mut().ok_or("No project is open")?;
        let (new, changes) = doc
            .transact("Circuit from text", |tx| {
                text_circuit::draw_all(tx, catalog, page, &circuits)
            })
            .map_err(|e| e.to_string())?;
        self.changed_outside_canvas(&changes);
        let ids: Vec<AnyId> = new.iter().map(|s| (*s).into()).collect();
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(&ids);
        }
        let what = match circuits.len() {
            1 => "Circuit".to_owned(),
            n => format!("{n} circuits"),
        };
        let text = match ids.len() {
            1 => format!("{what} drawn with 1 symbol"),
            n => format!("{what} drawn with {n} symbols"),
        };
        let motor = self.backend.document().is_some_and(|d| {
            ids.iter().any(|id| match id {
                novo_core::AnyId::Symbol(id) => d
                    .project()
                    .symbol(*id)
                    .is_some_and(|s| s.symbol.0.contains("/motors/")),
                _ => false,
            })
        });
        let text = match motor {
            true => format!("{text}. The motor's PE is not drawn"),
            false => text,
        };
        self.message(Level::Info, text);
        Ok(())
    }

    pub(super) fn text_circuit_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.sheet_windows.text_circuit.take() else {
            return;
        };
        let read = self.read_text_circuit(&win.text);
        let ready = !read.is_empty() && read.iter().flatten().all(|(_, p)| p.is_ok());
        let selected = !self.selected_drawn_symbols().is_empty();
        let p = ui_palette();
        let mut open = true;
        let mut draw = false;
        super::panel::dialog(ctx, "Circuit from text", [520.0, 360.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("One circuit per line, from the top down");
                    crate::app::window_help::add(
                        ui.ctx(),
                        "Each piece is a symbol by the words of the symbol search, with a device \
in front if you like: K1 no. A | puts the next one beside it, in parallel. The first and the last \
piece can be a supply such as L, +24V or 0V, and L1/L2/L3 feeds three poles. The next line is the \
next circuit, beside the first.",
                    );
                });
                ui.horizontal(|ui| {
                    // Above the text: in a low pane the rest may lie below the edge.
                    let button =
                        |ui: &mut egui::Ui| novo_theme::widgets::primary_button(ui, "Draw");
                    if ui.add_enabled_ui(ready, button).inner.clicked() {
                        draw = true;
                    }
                    ui.menu_button("Start from", |ui| {
                        let hint = "Writes the selected circuit as text, with device numbers that \
are free: change a word and draw it again beside the first";
                        let button =
                            ui.add_enabled(selected, egui::Button::new("The selected circuit"));
                        if button.on_hover_text(hint).clicked() {
                            match self.selected_circuit_text() {
                                Ok(text) => (win.text, win.refused) = (text, None),
                                Err(why) => win.refused = Some(why),
                            }
                            ui.close();
                        }
                        for (name, text) in text_circuit::EXAMPLES {
                            let hint = "Fills in the text, with device numbers that are free";
                            if ui.button(name).on_hover_text(hint).clicked() {
                                win.text = self.free_tags(text);
                                win.refused = None;
                                ui.close();
                            }
                        }
                    });
                });
                if let Some(why) = &win.refused {
                    ui.colored_label(p.error, why);
                }
                let edit = egui::TextEdit::multiline(&mut win.text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text(HINT);
                let response = ui.add(edit);
                if response.changed() {
                    win.refused = None;
                }
                if win.focus {
                    if response.has_focus() {
                        win.focus = false;
                    } else {
                        response.request_focus();
                        ui.ctx().request_repaint();
                    }
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("text_circuit_pieces")
                    .show(ui, |ui| {
                        for (i, (text, piece)) in
                            read.iter().flat_map(|line| line.iter().enumerate())
                        {
                            if i == 0 {
                                ui.add_space(4.0);
                            }
                            let (color, says) = match piece {
                                Ok(piece) => (p.text_secondary, piece.says()),
                                Err(why) => (p.error, why.clone()),
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(text);
                                ui.colored_label(color, says);
                            });
                        }
                    });
            });
        if draw {
            match self.draw_text_circuit(&win.text) {
                Ok(()) => return,
                Err(why) => win.refused = Some(why),
            }
        }
        if open {
            self.wb.sheet_windows.text_circuit = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_typed_line_becomes_a_circuit_that_is_selected_and_one_undo_takes_it_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("draw.text_circuit"));
        d.app.run_command(&ctx, "draw.text_circuit", None);
        d.frame();
        assert!(d.app.wb.sheet_windows.text_circuit.is_some());
        let why = d.app.draw_text_circuit("L, qqqxyz, N").unwrap_err();
        assert!(why.contains("qqqxyz"), "{why}");
        d.app.draw_text_circuit(super::HINT).unwrap();
        d.frame();
        assert_eq!(d.app.selection().len(), 5);
        let again = d.app.selected_circuit_text().unwrap();
        assert!(
            again.starts_with("L, F2 ") && again.contains("| K2 no"),
            "{again}"
        );
        d.app.run(&ctx, Action::Undo);
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), 0);
        let two = "+24V, K1 no, P1 lamp, 0V\n\n+24V, S1 pushbutton no, K1 relay coil, 0V";
        d.app.draw_text_circuit(two).unwrap();
        d.frame();
        assert_eq!(d.app.selection().len(), 4);
        let interlocked = d.app.free_tags(super::text_circuit::EXAMPLES[3].1);
        assert!(interlocked.contains("K2 contactor coil") && interlocked.contains("K3 nc"));
        d.app.draw_text_circuit(&interlocked).unwrap();
    }
}
