//! Line up selection: the `edit.arrange` command. A small window that stays open while symbols are
//! lined up in a column or a row, or spread with the same space between them; the wires follow.
//! The work is `novo_editor::arrange`.
//!
//! Where the user finds it: Draw > Arrange > Line up selection, or Ctrl+K "align" (with `column`, `row`,
//! `across`, `down`, `left`, `right`, `top` or `bottom` it acts at once).

use eframe::egui;
use novo_core::AnyId;
use novo_editor::arrange::{self, Arrange};
use novo_theme::icons;

use super::{Level, NovoApp};

/// The Line up window while it is open.
#[derive(Default)]
pub(crate) struct ArrangeWindow;

const WAYS: [(Arrange, &str, &str, &str); 4] = [
    (
        Arrange::Column,
        "column",
        "One above the other",
        "On the line of the topmost symbol, so the wires between them run straight",
    ),
    (
        Arrange::Row,
        "row",
        "Side by side",
        "At the height of the leftmost symbol",
    ),
    (
        Arrange::SpreadAcross,
        "across",
        "Same space across",
        "The outer two stay, the ones between them are spread evenly",
    ),
    (
        Arrange::SpreadDown,
        "down",
        "Same space down",
        "The top and the bottom one stay, the ones between them are spread evenly",
    ),
];

/// All on one line, that of an outer symbol or halfway.
const EDGES: [(Arrange, &str, &str, &str); 6] = [
    (Arrange::Left, "left", "Left", icons::ALIGN_LEFT),
    (
        Arrange::Centre,
        "centre",
        "Centre, across",
        icons::ALIGN_CENTER_HORIZONTAL,
    ),
    (Arrange::Right, "right", "Right", icons::ALIGN_RIGHT),
    (Arrange::Top, "top", "Top", icons::ALIGN_TOP),
    (
        Arrange::Middle,
        "middle",
        "Middle, up and down",
        icons::ALIGN_CENTER_VERTICAL,
    ),
    (Arrange::Bottom, "bottom", "Bottom", icons::ALIGN_BOTTOM),
];

impl NovoApp {
    /// Opens the window, or acts at once when `argument` says how.
    pub(super) fn open_arrange(&mut self, argument: Option<&str>) {
        let typed = argument.map(|a| a.trim().to_lowercase());
        let ways = WAYS.iter().chain(&EDGES);
        match ways
            .map(|(how, word, ..)| (how, word))
            .find(|(_, word)| typed.as_deref() == Some(**word))
        {
            Some((how, _)) => self.arrange_selection(*how),
            None => self.wb.engineering.arrange = Some(ArrangeWindow),
        }
    }

    pub(super) fn arrange_selection(&mut self, how: Arrange) {
        let items = self.selection();
        let symbols = items
            .iter()
            .filter(|id| matches!(id, AnyId::Symbol(_)))
            .count();
        if symbols < how.least() {
            let need = how.least();
            self.message(Level::Info, format!("Select {need} or more symbols first"));
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Line up", |tx| {
            arrange::arrange(tx, &items, how, novo_symbols::GRID)
        });
        match done {
            Ok((0, _)) => self.message(Level::Info, "They are lined up already"),
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let what = if n == 1 { "symbol" } else { "symbols" };
                self.message(Level::Info, format!("Moved {n} {what}"));
            }
            Err(e) => self.refuse(Level::Error, format!("Line up: {e}")),
        }
    }

    pub(super) fn arrange_window(&mut self, ctx: &egui::Context) {
        if self.wb.engineering.arrange.is_none() {
            return;
        }
        let symbols = self
            .selection()
            .iter()
            .filter(|id| matches!(id, AnyId::Symbol(_)))
            .count();
        let mut open = true;
        let mut run = None;
        super::panel::dialog(ctx, "Line up selection", [260.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Select symbols on the drawing, then press how to line them up. They are \
lined up on their connection points, and the wires follow. Each press is one undo step.",
                );
                ui.weak(match symbols {
                    0 => "Select symbols on the drawing".to_owned(),
                    1 => "1 symbol selected, select more".to_owned(),
                    n => format!("{n} symbols selected"),
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for (how, _, name, glyph) in EDGES {
                        let button = egui::Button::new(egui::RichText::new(glyph).size(16.0))
                            .min_size(egui::vec2(36.0, 28.0));
                        if ui
                            .add_enabled(symbols >= how.least(), button)
                            .on_hover_text(format!("{name}: all on one line"))
                            .on_disabled_hover_text(format!("{name}: select 2 or more symbols"))
                            .clicked()
                        {
                            run = Some(how);
                        }
                    }
                });
                ui.add_space(4.0);
                let glyphs = [
                    icons::ALIGN_CENTER_VERTICAL,
                    icons::ALIGN_CENTER_HORIZONTAL,
                    icons::ARROWS_HORIZONTAL,
                    icons::ARROWS_VERTICAL,
                ];
                for ((how, _, name, hint), glyph) in WAYS.iter().zip(glyphs) {
                    let button = egui::Button::new(format!("{glyph}  {name}"))
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    let need = how.least();
                    if ui
                        .add_enabled(symbols >= need, button)
                        .on_hover_text(*hint)
                        .on_disabled_hover_text(format!("Select {need} or more symbols"))
                        .clicked()
                    {
                        run = Some(*how);
                    }
                }
            });
        if let Some(how) = run {
            self.arrange_selection(how);
        }
        if !open {
            self.wb.engineering.arrange = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_typed_way_acts_at_once_and_is_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let first = d.place("coil", 80.0, 48.0);
        let second = d.place("coil", 120.0, 60.0);
        d.frame();
        let y = |d: &Drive, s| {
            let doc = d.app.backend.document().unwrap();
            doc.project().symbol(s).unwrap().placement.origin.y
        };
        let was = (y(&d, first), y(&d, second));
        assert!(was.0 != was.1);
        assert!(crate::app::workbench::app_runs("edit.arrange"));
        d.app.run_command(&ctx, "edit.select_all", None);
        d.frame();
        d.app.run_command(&ctx, "edit.arrange", Some("row"));
        assert_eq!((y(&d, first), y(&d, second)), (was.0, was.0));
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!((y(&d, first), y(&d, second)), was);
        d.app.run_command(&ctx, "edit.arrange", Some("bottom"));
        let low = was.0.max(was.1);
        assert_eq!((y(&d, first), y(&d, second)), (low, low));
        d.app.run_command(&ctx, "edit.arrange", None);
        d.frame();
        assert!(d.app.wb.engineering.arrange.is_some());
    }
}
