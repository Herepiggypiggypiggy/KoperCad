//! Compare parts: up to four catalog parts side by side, the rows that differ marked.
//!
//! Where the user finds it: Edit > Part tools > Compare parts, or Ctrl+K "compare parts". With
//! devices selected, their parts are already in the table when it opens.

use eframe::egui;
use novo_parts::{Catalog, CatalogPart, PartKey, compare_parts};

use super::NovoApp;

const MAX_PARTS: usize = 4;
const HITS: usize = 8;
/// A new window lays itself out before a focus request holds.
const FOCUS_FRAMES: u8 = 3;

/// The window while it is open.
pub(crate) struct PartsCompare {
    pub(crate) catalog: Catalog,
    pub(crate) query: String,
    pub(crate) picked: Vec<PartKey>,
    only_differences: bool,
    /// Selected devices' parts that the catalog lacks: they take no column.
    unknown: Vec<String>,
    /// Puts the cursor in the search field when the window opens.
    focus: u8,
}

impl PartsCompare {
    pub(crate) fn add(&mut self, key: PartKey) {
        if self.picked.len() < MAX_PARTS && !self.picked.contains(&key) {
            self.picked.push(key);
        }
    }

    fn parts(&self) -> Vec<&CatalogPart> {
        self.picked
            .iter()
            .filter_map(|k| self.catalog.parts().iter().find(|p| key_of(p) == *k))
            .collect()
    }
}

fn key_of(p: &CatalogPart) -> PartKey {
    PartKey::new(&p.manufacturer, &p.order_number)
}

impl NovoApp {
    pub(super) fn open_parts_compare(&mut self) {
        let catalog = match self.wb.parts_ui.catalog.get() {
            Some(c) if !c.is_empty() => c.clone(),
            _ => Catalog::load_default().unwrap_or_else(|_| Catalog::starter()),
        };
        let mut win = PartsCompare {
            catalog,
            query: String::new(),
            picked: Vec::new(),
            only_differences: false,
            unknown: Vec::new(),
            focus: FOCUS_FRAMES,
        };
        let selected = self.selection();
        if let Some(project) = self.backend.document().map(|d| d.project()) {
            for device in crate::app::part_picker::selected_devices(project, &selected) {
                for part in project
                    .device(device)
                    .into_iter()
                    .flat_map(|d| &d.parts)
                    .filter_map(|id| project.part(*id))
                {
                    let key = PartKey::of_model(part);
                    if win.catalog.get(&key).is_some() {
                        win.add(key);
                        continue;
                    }
                    let name = format!("{} {}", part.manufacturer, part.order_number);
                    if !win.unknown.contains(&name) {
                        win.unknown.push(name);
                    }
                }
            }
        }
        self.wb.parts_compare = Some(win);
    }

    pub(super) fn parts_compare_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.parts_compare.take() else {
            return;
        };
        let modal = super::panel::modal_fill(
            ctx,
            "parts_compare",
            "Compare parts",
            [860.0, 560.0],
            |ui| body(ui, &mut win),
        );
        if !modal.should_close() {
            self.wb.parts_compare = Some(win);
        }
    }
}

fn body(ui: &mut egui::Ui, win: &mut PartsCompare) {
    super::window_help::add(
        ui.ctx(),
        "Search by maker, order number or words, then add up to four parts. An empty cell means the data does not say.",
    );
    ui.add_space(6.0);
    let mut add = None;
    let mut remove = None;
    let search = ui.add(
        egui::TextEdit::singleline(&mut win.query)
            .hint_text("Search parts to add")
            .desired_width(360.0),
    );
    if win.focus > 0 {
        win.focus -= 1;
        search.request_focus();
    }
    if !win.query.trim().is_empty() {
        let hits = win.catalog.search(&win.query, HITS);
        if hits.is_empty() {
            ui.weak("No part matches.");
        }
        for part in hits {
            let label = format!(
                "Add {} {}  {}",
                part.manufacturer, part.order_number, part.description
            );
            if ui.button(label).clicked() {
                add = Some(key_of(part));
            }
        }
    }
    for name in &win.unknown {
        ui.weak(format!(
            "{name} is not in the parts catalog, so it cannot be compared."
        ));
    }
    if win.picked.len() >= MAX_PARTS {
        ui.weak("Four parts is the most. Remove one to add another.");
    }
    ui.separator();
    let mut only = win.only_differences;
    let parts = win.parts();
    if parts.is_empty() {
        ui.weak("No parts picked yet.");
    } else {
        ui.checkbox(&mut only, "Only the differences");
        let rows = compare_parts(&parts);
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("compare_grid")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("");
                        for part in &parts {
                            if ui.button(format!("Remove {}", part.order_number)).clicked() {
                                remove = Some(key_of(part));
                            }
                        }
                        ui.end_row();
                        for row in rows.iter().filter(|r| !only || r.differs) {
                            if row.differs {
                                ui.strong(&row.name);
                            } else {
                                ui.weak(&row.name);
                            }
                            for cell in &row.cells {
                                ui.scope(|ui| {
                                    ui.set_max_width(260.0);
                                    ui.add(egui::Label::new(cell).wrap());
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
    }
    win.only_differences = only;
    if let Some(key) = add {
        win.add(key);
        win.query.clear();
        win.focus = FOCUS_FRAMES;
    }
    if let Some(key) = remove {
        win.picked.retain(|k| *k != key);
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_command_opens_the_window_and_holds_at_most_four_parts() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::actions::Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("parts.compare"));
        d.app.run_command(&ctx, "parts.compare", None);
        let win = d.app.wb.parts_compare.as_mut().expect("the window opens");
        let keys: Vec<_> = win
            .catalog
            .parts()
            .iter()
            .take(6)
            .map(super::key_of)
            .collect();
        for k in &keys {
            win.add(k.clone());
            win.add(k.clone());
        }
        assert_eq!(win.picked.len(), 4);
        assert_eq!(win.parts().len(), 4);
        d.frame();
        d.frame();
        assert!(d.app.wb.parts_compare.is_some());
    }
}
