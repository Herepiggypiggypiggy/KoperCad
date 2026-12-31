//! Swap symbol: the `edit.swap_symbol` command. A window with the symbols that can take the place
//! of the selected one and the page as it would be; Swap changes the selected symbols of that
//! kind as one undo step. The device, its tag, its part and the wires stay. The work is
//! `novo_editor::edit::swap_symbol`.
//!
//! Where the user finds it: Draw > Arrange > Swap symbol..., or Ctrl+K "swap".

use eframe::egui;
use novo_core::{AnyId, Document, PageId, Project, SymbolId, Tx};
use novo_editor::edit;
use novo_symbols::Symbol;

use super::page_picture::{PagePicture, scene_of};
use super::{Level, NovoApp};

/// The Swap symbol window while it is open.
pub(crate) struct SwapSymbol {
    page: PageId,
    /// The symbols to change, all drawn with the library symbol `old`.
    symbols: Vec<SymbolId>,
    old: String,
    search: String,
    /// The library symbol to take.
    pub(super) chosen: Option<String>,
    /// What is drawn: the project's revision and the choice.
    drawn: Option<(u64, Option<String>)>,
    /// Why the choice cannot be used.
    pub(super) refused: Option<String>,
    picture: PagePicture,
}

fn swap_all(
    tx: &mut Tx<'_>,
    symbols: &[SymbolId],
    old: &Symbol,
    new: &Symbol,
) -> novo_core::Result<()> {
    symbols
        .iter()
        .try_for_each(|s| edit::swap_symbol(tx, *s, old, new))
}

/// The selected symbols that share the symbol of the first one, all on its page.
fn same_kind(project: &Project, selection: &[AnyId]) -> Option<(PageId, String, Vec<SymbolId>)> {
    let mut symbols = selection.iter().filter_map(|id| match id {
        AnyId::Symbol(s) => project.symbol(*s),
        _ => None,
    });
    let first = symbols.next()?;
    let mut ids = vec![first.id];
    ids.extend(
        symbols
            .filter(|s| s.symbol == first.symbol && s.page == first.page)
            .map(|s| s.id),
    );
    Some((first.page, first.symbol.0.clone(), ids))
}

impl NovoApp {
    pub(super) fn open_swap_symbol(&mut self) {
        let selection = self.selection();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let Some((page, old, symbols)) = same_kind(project, &selection) else {
            self.message(Level::Info, "Select the symbol to swap first");
            return;
        };
        let catalog = self.editor_catalog();
        let any = catalog
            .get(&old)
            .is_some_and(|o| catalog.library().iter().any(|n| edit::can_swap(o, n)));
        if !any {
            self.message(
                Level::Info,
                "No other symbol can take the place of this one",
            );
            return;
        }
        self.wb.engineering.swap_symbol = Some(SwapSymbol {
            page,
            symbols,
            old,
            search: String::new(),
            chosen: None,
            drawn: None,
            refused: None,
            picture: PagePicture::new(),
        });
    }

    pub(super) fn apply_swap_symbol(&mut self, symbols: &[SymbolId], old: &str, new: &str) {
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let (Some(old), Some(new)) = (catalog.get(old).cloned(), catalog.get(new).cloned()) else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Swap symbol", |tx| swap_all(tx, symbols, &old, &new)) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                let what = match symbols.len() {
                    1 => "The symbol is".to_owned(),
                    n => format!("{n} symbols are"),
                };
                let name = new.name.to_lowercase();
                self.message(Level::Info, format!("{what} now drawn as {name}"));
            }
            Err(e) => self.refuse(Level::Error, e.to_string()),
        }
    }

    pub(super) fn swap_symbol_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.swap_symbol.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        // What was selected may be gone since (an undo, another tool).
        win.symbols.retain(|s| {
            project
                .symbol(*s)
                .is_some_and(|s| s.symbol.0 == win.old && s.page == win.page)
        });
        let catalog = self.editor_catalog();
        let Some(old) = catalog.get(&win.old).filter(|_| !win.symbols.is_empty()) else {
            return;
        };
        let words: Vec<String> = win
            .search
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let mut offers: Vec<&Symbol> = catalog
            .library()
            .iter()
            .filter(|n| edit::can_swap(old, n))
            .filter(|n| {
                let text = format!("{} {} {}", n.name, n.id, n.aliases.join(" ")).to_lowercase();
                words.iter().all(|w| text.contains(w))
            })
            .collect();
        // The nearest first: the same function, then the same number of connection points.
        offers.sort_by_key(|n| {
            (
                n.function != old.function,
                n.connections.len() != old.connections.len(),
                n.name.clone(),
            )
        });
        let new = win.chosen.as_deref().and_then(|id| catalog.get(id));

        let now = (project.revision(), win.chosen.clone());
        if win.drawn.as_ref() != Some(&now) {
            let first = win.drawn.is_none();
            let mut after = Document::new(project.clone());
            win.refused = new.and_then(|new| {
                after
                    .transact("Swap symbol", |tx| swap_all(tx, &win.symbols, old, new))
                    .err()
                    .map(|e| e.to_string())
            });
            let scene = scene_of(after.project(), win.page, self.library()).into_scene();
            win.picture.set(scene, false);
            // Close enough to see the symbol with what it is wired to.
            if first && let Some(s) = project.symbol(win.symbols[0]) {
                let at = novo_canvas::model::vec(s.placement.origin);
                win.picture.canvas.set_view(at, 5.0);
            }
            let ids = win.symbols.iter().map(|s| AnyId::from(*s));
            win.picture.mark(ids, "this symbol");
            win.drawn = Some(now);
        }

        let mut open = true;
        let mut apply = false;
        super::panel::dialog(ctx, "Swap symbol", [760.0, 520.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Puts another symbol in the place of the selected one. The device, its tag, \
its part and the wires stay; a wire goes to the connection point with the same name, or to the one \
in the same place. With more symbols of one kind selected, all of them change.",
                );
                let count = match win.symbols.len() {
                    1 => old.name.clone(),
                    n => format!("{} ({n} symbols)", old.name),
                };
                ui.horizontal(|ui| {
                    ui.label("Now:");
                    ui.strong(count);
                });
                ui.add_space(4.0);
                let height = (ui.available_height() - 60.0).max(240.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(250.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut win.search)
                                .hint_text("Search")
                                .desired_width(240.0),
                        );
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .max_height(height - 32.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if offers.is_empty() {
                                    ui.weak("No symbol with these words");
                                }
                                for n in &offers {
                                    let on = win.chosen.as_deref() == Some(n.id.as_str());
                                    if ui
                                        .selectable_label(on, &n.name)
                                        .on_hover_text(&n.id)
                                        .clicked()
                                    {
                                        win.chosen = Some(n.id.clone());
                                    }
                                }
                            });
                    });
                    win.picture.show(ui, height);
                });
                ui.add_space(6.0);
                if let Some(why) = &win.refused {
                    ui.colored_label(ui.visuals().warn_fg_color, why);
                }
                let ready = win.chosen.is_some() && win.refused.is_none();
                apply = ui
                    .add_enabled_ui(ready, |ui| novo_theme::widgets::primary_button(ui, "Swap"))
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if apply && let Some(new) = win.chosen.take() {
            self.apply_swap_symbol(&win.symbols, &win.old, &new);
            return;
        }
        if open {
            self.wb.engineering.swap_symbol = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_coil_becomes_a_timer_coil_and_keeps_its_device() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let coil = d.place("coil", 80.0, 48.0);
        d.frame();
        d.app.run_command(&ctx, "edit.select_all", None);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.swap_symbol"));
        d.app.run_command(&ctx, "edit.swap_symbol", None);
        d.frame();
        let look = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            let s = project.symbol(coil).unwrap();
            (s.symbol.0.clone(), s.role.clone())
        };
        let (was, role) = look(&d);
        let win = d.app.wb.engineering.swap_symbol.as_mut().unwrap();
        let old = win.old.clone();
        assert_eq!(old, was);
        win.chosen = Some("iec/coils/timer_on_delay".into());
        d.frame();
        let win = d.app.wb.engineering.swap_symbol.as_ref().unwrap();
        assert_eq!(win.refused, None);
        assert_eq!(look(&d).0, was, "only looked at so far");
        d.app
            .apply_swap_symbol(&[coil], &old, "iec/coils/timer_on_delay");
        assert_eq!(look(&d), ("iec/coils/timer_on_delay".into(), role.clone()));
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(look(&d), (was, role));
    }
}
