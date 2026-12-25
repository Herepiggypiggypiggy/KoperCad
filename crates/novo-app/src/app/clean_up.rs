//! Clean up project: the `project.clean_up` command. A list of what is left in the project and
//! nothing uses: empty pages, potentials without a wire or feed, project parts no device has, and
//! devices that are drawn nowhere and stand in no cabinet. The ticked rows are deleted as one
//! undo step.
//!
//! Where the user finds it: File > Project settings > Clean up project..., or Ctrl+K "clean up".

use std::collections::BTreeSet;

use eframe::egui;
use novo_core::{AnyId, DeviceKind, PageKind, Project};
use novo_theme::widgets;

use super::{Level, NovoApp};

/// The kinds of things that are left over, in the order of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Page,
    Potential,
    Part,
    Device,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Page, Kind::Potential, Kind::Part, Kind::Device];

    fn title(self) -> &'static str {
        match self {
            Kind::Page => "Empty pages",
            Kind::Potential => "Potentials without a wire or feed",
            Kind::Part => "Parts no device has",
            Kind::Device => "Devices drawn nowhere and in no cabinet",
        }
    }

    /// Whether the rows start ticked. A device without a symbol can be meant for later.
    fn ticked(self) -> bool {
        self != Kind::Device
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Leftover {
    pub(super) kind: Kind,
    pub(super) id: AnyId,
    pub(super) name: String,
}

/// The window while it is open.
pub(crate) struct CleanUp {
    /// The list for this revision of the project.
    seen: Option<(u64, Vec<Leftover>)>,
    /// Rows the person switched from how they start.
    switched: BTreeSet<AnyId>,
}

/// Everything nothing uses, by kind and then by name.
pub(super) fn leftovers(project: &Project) -> Vec<Leftover> {
    let mut out = Vec::new();
    let mut add = |kind, id: AnyId, name: String| out.push(Leftover { kind, id, name });
    let free = |id: AnyId| project.referrers(id).next().is_none();
    let drawn = project
        .pages()
        .filter(|p| !matches!(p.kind, PageKind::Generated { .. }))
        .count();
    let empty: Vec<_> = project
        .pages_in_order()
        .into_iter()
        .filter(|p| !matches!(p.kind, PageKind::Generated { .. }))
        // A released page is part of what was sent out, and a property can hold a floor plan or
        // a background.
        .filter(|p| p.frozen.is_none() && p.locked.is_none() && p.properties.is_empty())
        .filter(|p| free(p.id.into()))
        .collect();
    // One page stays to draw on.
    let keep = usize::from(empty.len() == drawn);
    for page in empty.into_iter().skip(keep) {
        let name = format!("{}  {}", page.name, page.title);
        add(Kind::Page, page.id.into(), name.trim_end().to_owned());
    }
    for potential in project.potentials().filter(|p| free(p.id.into())) {
        add(Kind::Potential, potential.id.into(), potential.name.clone());
    }
    for id in novo_parts::unused_parts(project) {
        if let Some(part) = project.part(id) {
            let name = format!("{} {}", part.manufacturer, part.order_number);
            add(Kind::Part, id.into(), name.trim().to_owned());
        }
    }
    let placed: BTreeSet<u64> = project
        .structures()
        .filter_map(|s| novo_layout::model::load(project, s.id))
        .flat_map(|l| l.placements.iter().map(|p| p.id).collect::<Vec<_>>())
        .collect();
    let mut devices: Vec<_> = project
        .devices()
        .filter(|d| d.kind != DeviceKind::TerminalStrip)
        .filter(|d| free(d.id.into()) && !placed.contains(&d.id.raw()))
        .collect();
    devices.sort_by(|a, b| novo_core::natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
    for d in devices {
        let name = format!("{}  {}", d.tag, d.description);
        add(Kind::Device, d.id.into(), name.trim_end().to_owned());
    }
    out.sort_by_key(|l| l.kind);
    out
}

impl NovoApp {
    pub(super) fn toggle_clean_up(&mut self) {
        if self.wb.project.clean_up.take().is_none() {
            self.wb.project.clean_up = Some(CleanUp {
                seen: None,
                switched: BTreeSet::new(),
            });
        }
    }

    pub(super) fn delete_leftovers(&mut self, ids: &[AnyId]) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Clean up project", |tx| {
            for &id in ids {
                // An earlier delete can have taken it along.
                if tx.project().contains(id) {
                    tx.remove(id)?;
                }
            }
            Ok(())
        });
        match done {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                let what = if ids.len() == 1 { "row" } else { "rows" };
                self.message(Level::Info, format!("Deleted {} {what}", ids.len()));
            }
            Err(e) => self.refuse(Level::Error, format!("Clean up: {e}")),
        }
    }

    pub(super) fn clean_up_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.project.clean_up.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        if win
            .seen
            .as_ref()
            .is_none_or(|(at, _)| *at != project.revision())
        {
            win.seen = Some((project.revision(), leftovers(project)));
        }
        let Some((_, list)) = &win.seen else {
            return;
        };
        let switched = &mut win.switched;
        let is_on =
            |switched: &BTreeSet<AnyId>, l: &Leftover| l.kind.ticked() != switched.contains(&l.id);
        let mut open = true;
        let mut delete = false;
        super::panel::dialog(ctx, "Clean up project", [440.0, 460.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Things nothing in the project uses any more, such as a page without a \
drawing or a potential no wire has. Untick what you want to keep. Delete is one undo step.",
                );
                if list.is_empty() {
                    ui.weak("Nothing to clean up: everything in this project is used");
                    return;
                }
                let height = (ui.available_height() - 40.0).max(200.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for kind in Kind::ALL {
                            let rows: Vec<_> = list.iter().filter(|l| l.kind == kind).collect();
                            if rows.is_empty() {
                                continue;
                            }
                            ui.add_space(4.0);
                            widgets::section_label(ui, kind.title());
                            for row in rows {
                                let mut on = is_on(switched, row);
                                if ui.checkbox(&mut on, &row.name).changed()
                                    && !switched.remove(&row.id)
                                {
                                    switched.insert(row.id);
                                }
                            }
                        }
                    });
                ui.add_space(6.0);
                let n = list.iter().filter(|l| is_on(switched, l)).count();
                let words = match n {
                    0 => "Delete".to_owned(),
                    1 => "Delete 1 item".to_owned(),
                    n => format!("Delete {n} items"),
                };
                delete = ui
                    .add_enabled_ui(n > 0, |ui| widgets::primary_button(ui, &words))
                    .inner
                    .on_hover_text("One undo step")
                    .clicked();
            });
        if delete {
            let ids: Vec<AnyId> = list
                .iter()
                .filter(|l| is_on(switched, l))
                .map(|l| l.id)
                .collect();
            self.delete_leftovers(&ids);
        }
        if open {
            self.wb.project.clean_up = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::DeviceTag;

    #[test]
    fn what_nothing_uses_is_listed_and_deleted_in_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 48.0);
        let doc = d.app.backend.document_mut().unwrap();
        let before = leftovers(doc.project()).len();
        doc.transact("leave things", |tx| {
            tx.add_page("77")?;
            tx.add_potential("LOST", novo_core::PotentialKind::default())?;
            tx.add_device(DeviceTag::product("Q99"), "")
        })
        .unwrap();
        let list = leftovers(doc.project());
        assert_eq!(list.len(), before + 3, "{list:?}");
        let has = |kind, name: &str| list.iter().any(|l| l.kind == kind && l.name.contains(name));
        assert!(has(Kind::Page, "77") && has(Kind::Potential, "LOST"));
        assert!(has(Kind::Device, "Q99") && !Kind::Device.ticked());
        assert!(!list.iter().any(|l| l.name.contains("K1")), "{list:?}");
        assert!(crate::app::workbench::app_runs("project.clean_up"));
        d.app.run_command(&ctx, "project.clean_up", None);
        d.frame();
        assert!(d.app.wb.project.clean_up.is_some());
        let ids: Vec<AnyId> = list.iter().map(|l| l.id).collect();
        d.app.delete_leftovers(&ids);
        let project = |d: &Drive| d.app.backend.document().unwrap().project().clone();
        assert!(leftovers(&project(&d)).is_empty());
        d.app.run(&ctx, Action::Undo);
        d.frame();
        assert_eq!(leftovers(&project(&d)), list);
    }

    #[test]
    fn the_last_page_stays_even_when_it_is_empty() {
        let mut doc = novo_core::Document::new(Project::new("T"));
        doc.transact("pages", |tx| {
            tx.add_page("1")?;
            tx.add_page("2")
        })
        .unwrap();
        let list = leftovers(doc.project());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "2");
    }
}
