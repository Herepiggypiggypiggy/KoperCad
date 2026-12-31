//! Interruption points and PE terminals in the app: the commands behind the
//! context-menu rows and the override diamond on PE terminals set by hand
//! (novo-terminals, novo-xref; WS-10, WS-11).

use eframe::egui;
use novo_canvas::model::item_id;
use novo_canvas::{Mark, MarkKind};
use novo_core::{AnyId, PageId, PotentialId, Project, SymbolId, SymbolRole};

use super::{Level, NovoApp};

/// The id to state for the name typed in "Same conductor as"; `None` for an emptied field.
fn target_of(
    project: &Project,
    potential: PotentialId,
    earlier: &str,
) -> Result<Option<PotentialId>, String> {
    if earlier.is_empty() {
        return Ok(None);
    }
    let mut named = project
        .potentials()
        .filter(|p| p.id != potential && p.name == earlier);
    match (named.next(), named.next()) {
        (Some(target), None) => {
            novo_sim::can_continue(project, potential, target.id)?;
            Ok(Some(target.id))
        }
        (Some(_), Some(_)) => Err(format!("more than one potential is called {earlier}")),
        _ => Err(format!("there is no other potential called {earlier}")),
    }
}

impl NovoApp {
    /// The Inspector of one selected potential feed (B5-86): which potential it names, with a
    /// field to change it, as F2 on the drawing does. False when the selection is not one feed.
    pub(super) fn feed_panel(&mut self, ctx: &egui::Context, canvas: egui::Rect) -> bool {
        let selection = self.selection();
        let [AnyId::Symbol(symbol)] = selection.as_slice() else {
            return false;
        };
        let symbol = *symbol;
        let Some(potential) = self.backend.document().and_then(|doc| {
            let project = doc.project();
            match project.symbol(symbol)?.role {
                SymbolRole::PotentialFeed { potential } => project.potential(potential).cloned(),
                _ => None,
            }
        }) else {
            return false;
        };
        let id = egui::Id::new("feed_potential");
        // What is being typed stays; else the field follows the drawing.
        let typing = crate::app::inspector::still_typing(ctx, id);
        let mut name = ctx
            .data_mut(|d| d.get_temp::<(SymbolId, String)>(id))
            .filter(|(of, _)| typing && *of == symbol)
            .map_or_else(|| potential.name.clone(), |(_, text)| text);
        let mut commit = false;
        let said = self.backend.document().and_then(|doc| {
            let said = novo_sim::same::shown(doc.project(), potential.id)?;
            // The other potential may be gone: the field is then empty, and Enter clears.
            let name = doc
                .project()
                .potential(said.earlier)
                .map(|p| p.name.clone());
            Some((name.unwrap_or_default(), said.holds.is_ok()))
        });
        let dead = said.as_ref().is_some_and(|(_, holds)| !holds);
        let stated = said.map(|(name, _)| name).unwrap_or_default();
        let same_id = egui::Id::new("feed_same_conductor");
        let typing_same = crate::app::inspector::still_typing(ctx, same_id);
        let mut same = ctx
            .data_mut(|d| d.get_temp::<(SymbolId, String)>(same_id))
            .filter(|(of, _)| typing_same && *of == symbol)
            .map_or_else(|| stated.clone(), |(_, text)| text);
        let mut commit_same = false;
        let mut entered_same = false;
        crate::app::panel::Panel::new(
            "inspector",
            "Inspector",
            canvas,
            crate::app::panel::Side::Right,
            crate::app::inspector::INSPECTOR_WIDTH,
        )
        .above_card()
        .dockable()
        .fixed_open()
        .closable()
        .show(ctx, |ui| {
            ui.heading(format!("Feed {}", potential.name));
            ui.horizontal(|ui| {
                let label = ui.label("Potential");
                let field = ui
                    .add(
                        egui::TextEdit::singleline(&mut name)
                            .id(id)
                            .desired_width(120.0),
                    )
                    .labelled_by(label.id);
                commit = field.lost_focus() && ui.input(|i| !i.key_pressed(egui::Key::Escape));
            });
            ui.weak("Enter renames what this feed supplies, like F2 on the drawing.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let label = ui.label("Same conductor as");
                let field = ui
                    .add(
                        egui::TextEdit::singleline(&mut same)
                            .id(same_id)
                            .desired_width(120.0),
                    )
                    .labelled_by(label.id);
                crate::app::field_anchors::note(ui.ctx(), "inspector.same_conductor", field.rect);
                commit_same = field.lost_focus() && ui.input(|i| !i.key_pressed(egui::Key::Escape));
                entered_same = commit_same && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
            if dead {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Not followed any more: the drawing changed. Press Enter in the field to state \
                     it again, or empty it.",
                );
            }
            ui.weak(
                "Only for a second name of one wire, such as a rail behind a contactor or a \
                 breaker, not for a motor wire that swaps phases. Other names that meet are a \
                 short circuit in the simulation.",
            );
        });
        ctx.data_mut(|d| d.insert_temp(id, (symbol, name.clone())));
        ctx.data_mut(|d| d.insert_temp(same_id, (symbol, same.clone())));
        // The close button puts the card away with its selection, as on a device (batch 33).
        if crate::app::panel::take_closed(ctx, "inspector")
            && let Some(view) = self.canvas.schematic()
        {
            view.select_ids(&[]);
        }
        if commit && name.trim() != potential.name && !name.trim().is_empty() {
            let done = self.backend.document_mut().map(|doc| {
                doc.transact("Rename", |tx| {
                    Ok(novo_editor::edit::rename_label(tx, symbol, &name))
                })
                .map_err(|e| e.to_string())
                .and_then(|(r, changes)| r.map(|()| changes))
            });
            match done {
                Some(Ok(changes)) => self.changed_outside_canvas(&changes),
                Some(Err(e)) => self.refuse(Level::Error, format!("Rename feed: {e}")),
                None => {}
            }
        }
        // A statement that is not followed is made again by Enter on the same name.
        if commit_same && (same.trim() != stated || dead && entered_same) {
            self.set_same_conductor(potential.id, &same);
        }
        true
    }

    /// States that `potential` is a further name of the potential called `earlier`
    /// ([`novo_sim::same`]); an empty name takes the statement away. One undo step.
    pub(super) fn set_same_conductor(&mut self, potential: PotentialId, earlier: &str) {
        let earlier = earlier.trim().to_owned();
        let Some(doc) = self.backend.document() else {
            return;
        };
        match target_of(doc.project(), potential, &earlier) {
            Ok(target) => self.write_same_conductor(potential, target),
            Err(why) => self.refuse(Level::Error, format!("Same conductor: {why}")),
        }
    }

    fn write_same_conductor(&mut self, potential: PotentialId, target: Option<PotentialId>) {
        let done = self.backend.document_mut().map(|doc| {
            doc.transact("Same conductor", |tx| {
                novo_sim::same::state(tx, potential, target)
            })
            .map_err(|e| e.to_string())
        });
        match done {
            Some(Ok((_, changes))) => self.changed_outside_canvas(&changes),
            Some(Err(e)) => self.refuse(Level::Error, format!("Same conductor: {e}")),
            None => {}
        }
    }

    /// Interruption points among the selected symbols.
    fn selected_interruptions(&self) -> Vec<SymbolId> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        self.selection()
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .filter(|&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::Interruption { .. }))
            })
            .collect()
    }

    /// "Number automatically": renumbers the selected interruption points,
    /// or every point in the project when none is selected. A pair keeps
    /// one name. One undo step.
    pub(super) fn renumber_interruptions(&mut self) {
        let picked = self.selected_interruptions();
        let selection = self.selection();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        // Selected feeds are numbered L1, L2, L3 instead.
        let feeds: Vec<SymbolId> = selection
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .filter(|&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
            })
            .collect();
        if picked.is_empty() && !feeds.is_empty() {
            match doc.transact("Number feeds", |tx| {
                novo_editor::potential::renumber_feeds(tx, &feeds)
            }) {
                Ok((0, _)) => self.message(Level::Info, "Feeds are already in order"),
                Ok((n, changes)) => {
                    self.changed_outside_canvas(&changes);
                    self.message(Level::Info, format!("Numbered {n} feeds L1, L2, ..."));
                }
                Err(e) => self.refuse(Level::Error, format!("Number feeds: {e}")),
            }
            return;
        }
        let result = doc.transact("Number interruption points", |tx| {
            novo_xref::renumber_interruptions(tx, &picked)
        });
        match result {
            Ok((0, _)) => self.message(Level::Info, "Interruption points are already in order"),
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let what = if n == 1 { "point" } else { "points" };
                self.message(Level::Info, format!("Numbered {n} interruption {what}"));
            }
            Err(e) => self.refuse(Level::Error, format!("Number interruption points: {e}")),
        }
    }

    /// "Number feeds" (Shift+N, right-click a feed): the selected feeds are
    /// named L1, L2, L3, then PE, and N before PE when there are five. One
    /// undo step.
    pub(super) fn number_feeds(&mut self) {
        let selection = self.selection();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let feeds: Vec<SymbolId> = selection
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .filter(|&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
            })
            .collect();
        if feeds.is_empty() {
            self.refuse(Level::Info, "Select the feeds to number first");
            return;
        }
        let Some(result) = self.with_editor(|editor, doc| editor.number_feeds(doc, &feeds)) else {
            return;
        };
        match result {
            Ok(0) => self.message(Level::Info, "Feeds are already numbered"),
            Ok(n) => self.message(Level::Info, format!("Numbered {n} feeds")),
            Err(e) => self.refuse(Level::Error, format!("Number feeds: {e}")),
        }
    }

    /// The override diamond on each terminal of `page` whose PE state was
    /// chosen by hand; shown while Shift+O is held (DESIGN.md §5).
    pub(super) fn pe_override_marks(&self, page: PageId) -> Vec<Mark> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        project
            .terminals()
            .filter(|t| !t.pe_override.is_auto())
            .flat_map(|t| project.symbols_of_terminal(t.id))
            .filter(|s| s.page == page)
            .map(|s| {
                Mark::on(MarkKind::Override, item_id(AnyId::Symbol(s.id)))
                    .with_text("PE set by hand")
            })
            .collect()
    }
}
