//! Alternatives for a part that is out of stock or no longer made: what can stand in, what
//! differs, and one button that puts it on every device that had the old part.
//!
//! Where the user finds it: Edit > Part tools > Alternatives for a part, or Ctrl+K
//! "alternatives". With a device selected, its part is already chosen when it opens.

use eframe::egui;
use novo_parts::{Catalog, CatalogPart, PartKey, devices_using, stand_ins, swap_part};

use super::{Level, NovoApp};

const HITS: usize = 8;
const STAND_INS: usize = 30;
/// A new window lays itself out before a focus request holds.
const FOCUS_FRAMES: u8 = 3;

/// The window while it is open.
pub(crate) struct PartsAlternatives {
    pub(crate) catalog: Catalog,
    query: String,
    pub(crate) part: Option<PartKey>,
    /// Puts the cursor in the search field when the window opens without a part.
    focus: u8,
}

impl PartsAlternatives {
    fn chosen(&self) -> Option<&CatalogPart> {
        self.part.as_ref().and_then(|k| self.catalog.get(k))
    }
}

/// What the person asked for in the window this frame.
struct Swap {
    old: PartKey,
    new: PartKey,
}

impl NovoApp {
    pub(super) fn open_parts_alternatives(&mut self) {
        let catalog = match self.wb.parts_ui.catalog.get() {
            Some(c) if !c.is_empty() => c.clone(),
            _ => Catalog::load_default().unwrap_or_else(|_| Catalog::starter()),
        };
        let selected = self.selection();
        let part = self.backend.document().and_then(|d| {
            let project = d.project();
            crate::app::part_picker::selected_devices(project, &selected)
                .into_iter()
                .filter_map(|id| project.device(id))
                .flat_map(|d| &d.parts)
                .filter_map(|id| project.part(*id))
                .map(PartKey::of_model)
                .find(|k| catalog.get(k).is_some())
        });
        let focus = if part.is_none() { FOCUS_FRAMES } else { 0 };
        self.wb.parts_alternatives = Some(PartsAlternatives {
            catalog,
            query: String::new(),
            part,
            focus,
        });
    }

    pub(super) fn parts_alternatives_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.parts_alternatives.take() else {
            return;
        };
        let users = match (&win.part, self.backend.document()) {
            (Some(key), Some(doc)) => devices_using(doc.project(), key).len(),
            _ => 0,
        };
        let mut swap = None;
        let modal = super::panel::modal_fill(
            ctx,
            "parts_alternatives",
            "Alternatives for a part",
            [760.0, 560.0],
            |ui| body(ui, &mut win, users, &mut swap),
        );
        if let Some(swap) = swap {
            self.swap_parts(&win, swap);
        }
        if !modal.should_close() {
            self.wb.parts_alternatives = Some(win);
        }
    }

    fn swap_parts(&mut self, win: &PartsAlternatives, swap: Swap) {
        let Some(part) = win.catalog.get(&swap.new) else {
            return;
        };
        let Some(command) = self
            .backend
            .document()
            .and_then(|d| swap_part(d.project(), &swap.old, part))
        else {
            return;
        };
        let name = format!("{} {}", part.manufacturer, part.order_number);
        match self.execute(command) {
            Some(Ok(_)) => self.message(
                Level::Info,
                format!("Replaced with {name}. Undo brings the old part back."),
            ),
            Some(Err(e)) => self.message(Level::Error, format!("Could not replace the part: {e}")),
            None => {}
        }
    }
}

fn body(ui: &mut egui::Ui, win: &mut PartsAlternatives, users: usize, swap: &mut Option<Swap>) {
    super::window_help::add(
        ui.ctx(),
        "Choose the part you cannot get. Parts matched by their data are suggestions: check the maker's data sheet before you order.",
    );
    ui.add_space(6.0);
    let search = ui.add(
        egui::TextEdit::singleline(&mut win.query)
            .hint_text("Search for the part you cannot get")
            .desired_width(360.0),
    );
    if win.focus > 0 {
        win.focus -= 1;
        search.request_focus();
    }
    let mut pick = None;
    if !win.query.trim().is_empty() {
        let hits = win.catalog.search(&win.query, HITS);
        if hits.is_empty() {
            ui.weak("No part matches.");
        }
        for part in hits {
            let label = format!(
                "Choose {} {}  {}",
                part.manufacturer, part.order_number, part.description
            );
            if ui.button(label).clicked() {
                pick = Some(PartKey::new(&part.manufacturer, &part.order_number));
            }
        }
    }
    ui.separator();
    if let Some(original) = win.chosen() {
        ui.strong(format!(
            "{} {}  {}",
            original.manufacturer, original.order_number, original.description
        ));
        ui.weak(match users {
            0 => "No device in this project has it.".to_owned(),
            1 => "1 device in this project has it.".to_owned(),
            n => format!("{n} devices in this project have it."),
        });
        ui.add_space(6.0);
        let old = PartKey::new(&original.manufacturer, &original.order_number);
        let found = stand_ins(&win.catalog, original, STAND_INS);
        if found.is_empty() {
            ui.label("Nothing in the catalog can be shown to stand in for it.");
            ui.weak("Import the maker's price list or add the replacement to the part's data.");
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for s in found {
                    ui.strong(format!(
                        "{} {}  {}",
                        s.part.manufacturer, s.part.order_number, s.part.description
                    ));
                    ui.weak(s.why.words());
                    for note in &s.notes {
                        ui.label(note);
                    }
                    if users > 0
                        && ui
                            .button(format!("Use {} instead", s.part.order_number))
                            .clicked()
                    {
                        *swap = Some(Swap {
                            old: old.clone(),
                            new: PartKey::new(&s.part.manufacturer, &s.part.order_number),
                        });
                    }
                    ui.separator();
                }
            });
    } else if win.query.trim().is_empty() {
        ui.weak("No part chosen yet.");
    }
    if let Some(key) = pick {
        win.part = Some(key);
        win.query.clear();
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_command_opens_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::actions::Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("parts.alternatives"));
        d.app.run_command(&ctx, "parts.alternatives", None);
        assert!(d.app.wb.parts_alternatives.is_some(), "the window opens");
        d.frame();
    }
}
