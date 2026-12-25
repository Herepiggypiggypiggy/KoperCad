//! Select the same: the `edit.select_like` command. A small window that says how many things on the
//! page are like the selected one, and selects them: the same symbol, part or device, the whole
//! circuit, equal wires or equal texts. The work is `novo_editor::select_like`.
//!
//! Where the user finds it: right-click a symbol, wire or text > Select the same..., or Ctrl+K
//! "select the same" (with `symbol`, `part`, `device`, `circuit`, `wire` or `text` it acts at once).

use eframe::egui;
use novo_core::AnyId;
use novo_editor::select_like::{Like, select_like};

use super::{Level, NovoApp};

/// The window while it is open: the things it compares with, so that pressing one row and then
/// another still starts from what was selected first.
pub(crate) struct SelectLike {
    seeds: Vec<AnyId>,
    /// What this window selected last; another selection than this is a new start.
    chosen: Vec<AnyId>,
    /// `(revision, page)` and the finds of every row.
    found: Option<(u64, novo_core::PageId, Finds)>,
}

type Finds = Vec<(Like, Vec<AnyId>)>;

fn words(like: Like) -> (&'static str, &'static str, &'static str) {
    match like {
        Like::Symbol => ("symbol", "The same symbol", "Drawn with the same symbol"),
        Like::Part => ("part", "The same part", "Devices with the same part number"),
        Like::Device => (
            "device",
            "The same device",
            "The coil and the contacts of one device",
        ),
        Like::Circuit => (
            "circuit",
            "The whole circuit",
            "Everything on the page that is wired to it",
        ),
        Like::Wire => ("wire", "Equal wires", "The same colour and cross-section"),
        Like::Text => (
            "text",
            "Texts of this size",
            "Free texts of the same height",
        ),
    }
}

fn as_set(ids: &[AnyId]) -> std::collections::BTreeSet<AnyId> {
    ids.iter().copied().collect()
}

impl NovoApp {
    /// Opens the window, or selects at once when `argument` says what.
    pub(super) fn open_select_like(&mut self, argument: Option<&str>) {
        let seeds = self.selection_or_picked_wire();
        let typed = argument.map(|a| a.trim().to_lowercase());
        let like = Like::ALL
            .into_iter()
            .find(|&l| typed.as_deref() == Some(words(l).0));
        if let (Some(like), Some(page), Some(doc)) =
            (like, self.current_page, self.backend.document())
        {
            let ids = select_like(doc.project(), page, &seeds, like);
            if ids.is_empty() {
                self.message(Level::Info, "Nothing selected that can be compared");
            } else {
                self.select_found(&ids);
            }
            return;
        }
        self.wb.engineering.select_like = Some(SelectLike {
            chosen: seeds.clone(),
            seeds,
            found: None,
        });
    }

    fn select_found(&mut self, ids: &[AnyId]) {
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(ids);
        }
        self.message(Level::Info, format!("{} selected", ids.len()));
    }

    pub(super) fn select_like_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.select_like.take() else {
            return;
        };
        let now = self.selection_or_picked_wire();
        if !now.is_empty() && as_set(&now) != as_set(&win.chosen) {
            win.seeds.clone_from(&now);
            win.chosen = now;
            win.found = None;
        }
        let (Some(page), Some(doc)) = (self.current_page, self.backend.document()) else {
            return;
        };
        let project = doc.project();
        let key = (project.revision(), page);
        if win.found.as_ref().is_none_or(|f| (f.0, f.1) != key) {
            let all = Like::ALL
                .into_iter()
                .map(|l| (l, select_like(project, page, &win.seeds, l)))
                .filter(|(_, ids)| !ids.is_empty())
                .collect();
            win.found = Some((key.0, key.1, all));
        }
        let mut open = true;
        let mut pick = None;
        super::panel::dialog(ctx, "Select the same", [280.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Counts what is like the selected symbol, wire or text on this page. Press a \
row to select all of it, then move, line up, delete or change it together.",
                );
                let found = win.found.as_ref().map_or(&[][..], |f| f.2.as_slice());
                if found.is_empty() {
                    ui.weak("Select a symbol, a wire or a text on the drawing");
                }
                for (i, (like, ids)) in found.iter().enumerate() {
                    let (_, name, hint) = words(*like);
                    let button = egui::Button::new(name)
                        .shortcut_text(ids.len().to_string())
                        .selected(as_set(ids) == as_set(&win.chosen))
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    if ui.add(button).on_hover_text(hint).clicked() {
                        pick = Some(i);
                    }
                }
            });
        if let Some(ids) = pick.and_then(|i| Some(win.found.as_ref()?.2.get(i)?.1.clone())) {
            self.select_found(&ids);
            win.chosen = ids;
        }
        if open {
            self.wb.engineering.select_like = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn one_coil_selects_every_coil_of_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let first = d.place("coil", 80.0, 48.0);
        let second = d.place("coil", 120.0, 60.0);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.select_like"));
        let view = d.app.canvas.schematic().unwrap();
        view.select_ids(&[first.into()]);
        d.app.run_command(&ctx, "edit.select_like", None);
        d.frame();
        let win = d.app.wb.engineering.select_like.as_ref().unwrap();
        assert_eq!(win.seeds, [first.into()]);
        let rows = &win.found.as_ref().unwrap().2;
        assert!(rows.iter().any(|(_, ids)| ids.len() == 2));
        d.app.run_command(&ctx, "edit.select_like", Some("symbol"));
        d.frame();
        let mut now = d.app.selection();
        now.sort();
        let mut both = vec![first.into(), second.into()];
        both.sort();
        assert_eq!(now, both);
    }
}
