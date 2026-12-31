//! Alternatives for a part that is out of stock or no longer made: what can stand in, what
//! differs, and one button that puts it everywhere the project has the old part.
//!
//! Where the user finds it: Edit > Part tools > Alternatives for a part, or Ctrl+K
//! "alternatives". With a device selected, its part is already chosen when it opens.

use eframe::egui;
use novo_parts::{Catalog, CatalogPart, PartKey, Users, Why, stand_ins, swap_part, users_of};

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
    /// The stand-ins for the chosen part. The search reads the whole catalog, so it runs
    /// once per choice and not in every frame.
    found: Option<(PartKey, Vec<Found>)>,
    /// A selected device's part that the catalog lacks, so nothing could be chosen.
    unknown: Option<String>,
}

/// A stand-in kept between frames.
struct Found {
    part: CatalogPart,
    why: Why,
    notes: Vec<String>,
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
        let mut unknown = None;
        let part = self.backend.document().and_then(|d| {
            let project = d.project();
            crate::app::part_picker::selected_devices(project, &selected)
                .into_iter()
                .filter_map(|id| project.device(id))
                .flat_map(|d| &d.parts)
                .filter_map(|id| project.part(*id))
                .find_map(|p| {
                    let key = PartKey::of_model(p);
                    if catalog.get(&key).is_some() {
                        return Some(key);
                    }
                    unknown = Some(format!("{} {}", p.manufacturer, p.order_number));
                    None
                })
        });
        let focus = if part.is_none() { FOCUS_FRAMES } else { 0 };
        self.wb.parts_alternatives = Some(PartsAlternatives {
            catalog,
            query: String::new(),
            part,
            focus,
            found: None,
            unknown,
        });
    }

    pub(super) fn parts_alternatives_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.parts_alternatives.take() else {
            return;
        };
        let users = match (&win.part, self.backend.document()) {
            (Some(key), Some(doc)) => users_of(doc.project(), key),
            _ => Users::default(),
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

fn body(ui: &mut egui::Ui, win: &mut PartsAlternatives, users: Users, swap: &mut Option<Swap>) {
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
    let mut found = win.found.take();
    if let Some(original) = win.chosen() {
        ui.strong(format!(
            "{} {}  {}",
            original.manufacturer, original.order_number, original.description
        ));
        ui.weak(match users.words() {
            None => "Nothing in this project has it.".to_owned(),
            Some(what) => format!("In this project: {what}."),
        });
        ui.add_space(6.0);
        let old = PartKey::new(&original.manufacturer, &original.order_number);
        if found.as_ref().is_none_or(|(key, _)| *key != old) {
            let list = stand_ins(&win.catalog, original, STAND_INS)
                .into_iter()
                .map(|s| Found {
                    part: s.part.clone(),
                    why: s.why,
                    notes: s.notes,
                })
                .collect();
            found = Some((old.clone(), list));
        }
        let list: &[Found] = found.as_ref().map_or(&[], |(_, list)| list);
        if list.is_empty() {
            ui.label("Nothing in the catalog can be shown to stand in for it.");
            ui.weak("This window offers a part by its data only when both state the same function and their descriptions say the same. Most built-in and maker parts state no function yet, so look for a replacement in the maker's catalog.");
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for s in list {
                    ui.strong(format!(
                        "{} {}  {}",
                        s.part.manufacturer, s.part.order_number, s.part.description
                    ));
                    ui.weak(s.why.words());
                    for note in &s.notes {
                        ui.label(note);
                    }
                    if users.any()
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
        match &win.unknown {
            Some(name) => ui.weak(format!(
                "{name} is not in the parts catalog, so no alternatives can be looked up. Search for a part instead."
            )),
            None => ui.weak("No part chosen yet."),
        };
    }
    win.found = found;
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

    #[test]
    fn use_instead_replaces_the_part_in_one_undo_step() {
        use novo_parts::{AssignMode, Catalog, PartKey, assign_part, users_of};

        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::actions::Action::NewProject);
        d.frame();
        d.app.run_command(&ctx, "parts.alternatives", None);
        let catalog = Catalog::starter();
        let old = PartKey::new("Schneider Electric", "LRD14");
        let new = PartKey::new("Siemens", "3RU2116-1JB0");
        let part = catalog.get(&old).expect("in the starter catalog").clone();
        let doc = d.app.backend.document_mut().unwrap();
        let device = doc
            .transact("add", |tx| tx.add_device("-F2".parse().unwrap(), ""))
            .unwrap()
            .0;
        let command = assign_part(doc.project(), &[device], &part, AssignMode::Replace).unwrap();
        doc.execute(command).unwrap();

        let mut window = d.app.wb.parts_alternatives.take().unwrap();
        window.catalog = catalog;
        d.app.swap_parts(
            &window,
            super::Swap {
                old: old.clone(),
                new: new.clone(),
            },
        );
        let doc = d.app.backend.document().unwrap();
        assert_eq!(users_of(doc.project(), &new).devices, 1);
        assert!(!users_of(doc.project(), &old).any());
        d.app.run_command(&ctx, "edit.undo", None);
        let doc = d.app.backend.document().unwrap();
        assert_eq!(users_of(doc.project(), &old).devices, 1);
    }
}
