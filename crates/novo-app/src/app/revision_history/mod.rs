//! The Revision history window: every issued revision, newest first, with
//! who issued it, when and why, how much changed since the one before, and
//! the ways on: see the changes, compare with now, restore.

use eframe::egui;
use novo_core::RevisionId;
use novo_revisions::{Counts, History, HistoryEntry, RestoreScope};

use super::NovoApp;

/// The window while it is open.
#[derive(Default)]
pub(crate) struct HistoryWindow {
    /// The history at project revision `.0`.
    shown: Option<(u64, History)>,
    filter: String,
}

impl HistoryWindow {
    /// What the window lists now.
    #[cfg(test)]
    pub(super) fn history(&self) -> Option<&History> {
        self.shown.as_ref().map(|(_, h)| h)
    }
}

/// What a button in the window asks for.
enum Ask {
    /// The revision to compare from, and the one to compare with (now without one). Ids,
    /// not marks: a mark can hold spaces.
    Compare(RevisionId, Option<RevisionId>),
    Restore(RevisionId),
    Issue,
    File,
}

/// `3 added · 1 changed`, leaving out what is zero.
fn counts_text(c: Counts) -> String {
    let parts: Vec<String> = [
        (c.added, "added"),
        (c.changed, "changed"),
        (c.removed, "removed"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, word)| format!("{n} {word}"))
    .collect();
    if parts.is_empty() {
        "No changes".to_owned()
    } else {
        parts.join(" · ")
    }
}

/// Whether the entry mentions `needle` (already lower case).
fn matches(e: &HistoryEntry, needle: &str) -> bool {
    [&e.index, &e.date, &e.author, &e.description, &e.note]
        .iter()
        .any(|f| f.to_lowercase().contains(needle))
}

fn entry_ui(
    ui: &mut egui::Ui,
    e: &HistoryEntry,
    previous: Option<(RevisionId, &str)>,
    ask: &mut Option<Ask>,
) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.strong(&e.index);
        ui.label(&e.date);
        if !e.author.is_empty() {
            ui.label(format!("by {}", e.author));
        }
        if let Some(c) = e.changes {
            ui.weak(counts_text(c));
        } else if e.previous.is_none() {
            ui.weak("First issue");
        }
    });
    if !e.description.is_empty() {
        ui.label(&e.description);
    }
    if !e.note.is_empty() {
        ui.weak(format!("Why: {}", e.note));
    }
    if !e.stored {
        ui.weak("No kept copy of this revision, so it cannot be compared or restored");
        return;
    }
    // Wrapped: a long mark must not push Restore out of the pane.
    ui.horizontal_wrapped(|ui| {
        if let Some((id, previous)) = previous
            && ui
                .button(format!("What changed in {}", e.index))
                .on_hover_text(format!("Compare {previous} with {}", e.index))
                .clicked()
        {
            *ask = Some(Ask::Compare(id, Some(e.id)));
        }
        if ui.button(format!("Compare {} with now", e.index)).clicked() {
            *ask = Some(Ask::Compare(e.id, None));
        }
        if ui
            .button(format!("Restore {}", e.index))
            .on_hover_text(
                "Puts every page and device back as issued; the revision list stays. Asks first",
            )
            .clicked()
        {
            *ask = Some(Ask::Restore(e.id));
        }
    });
}

impl NovoApp {
    /// The `revision.history` command.
    pub(super) fn open_revision_history(&mut self) {
        if self.backend.document().is_some() {
            self.wb.revisions.history = Some(HistoryWindow::default());
        }
    }

    pub(super) fn revision_history_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.revisions.history.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        if win
            .shown
            .as_ref()
            .is_none_or(|(rev, _)| *rev != project.revision())
        {
            let history = novo_revisions::history(project, |id| {
                Ok::<_, String>(self.backend.revision_snapshot(id))
            });
            win.shown = Some((project.revision(), history));
        }
        let mut open = true;
        let mut ask = None;
        super::panel::dialog(ctx, "Revision history", [520.0, 440.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Every issued revision, newest first: who, when, why and what changed. Compare one with the project now, or restore it as one undo step.",
                );
                let Some((_, history)) = &win.shown else {
                    return;
                };
                if history.entries.is_empty() {
                    ui.label("No revision has been issued yet.");
                    if ui.button("Issue revision…").clicked() {
                        ask = Some(Ask::Issue);
                    }
                    if ui.button("Compare with another copy…").clicked() {
                        ask = Some(Ask::File);
                    }
                    return;
                }
                if let (Some(pending), Some(latest)) = (history.pending, history.entries.first()) {
                    ui.horizontal(|ui| {
                        if pending.is_none() {
                            ui.weak(format!("No changes since {}", latest.index));
                        } else {
                            ui.label(format!(
                                "Not issued yet, since {}: {}",
                                latest.index,
                                counts_text(pending)
                            ));
                            if ui.button("Show them").clicked() {
                                ask = Some(Ask::Compare(latest.id, None));
                            }
                            if ui.button("Issue revision…").clicked() {
                                ask = Some(Ask::Issue);
                            }
                        }
                    });
                }
                ui.add(
                    egui::TextEdit::singleline(&mut win.filter)
                        .hint_text("Filter by name, date or words")
                        .desired_width(260.0),
                );
                if ui.button("Compare with another copy…").clicked() {
                    ask = Some(Ask::File);
                }
                ui.separator();
                let needle = win.filter.trim().to_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for e in history.entries.iter().filter(|e| matches(e, &needle)) {
                        let previous = e.previous.and_then(|id| {
                            history
                                .entries
                                .iter()
                                .find(|p| p.id == id && p.stored)
                                .map(|p| (p.id, p.index.as_str()))
                        });
                        entry_ui(ui, e, previous, &mut ask);
                    }
                });
            });
        match ask {
            Some(Ask::Compare(from, to)) => {
                self.learn_command("revision.compare");
                self.open_compare_revisions(from, to);
            }
            Some(Ask::Restore(id)) => self.ask_restore(id, RestoreScope::Project),
            Some(Ask::Issue) => {
                self.learn_command("revision.issue");
                self.open_issue_revision(None);
            }
            Some(Ask::File) => self.pick_compare_file(),
            None => {}
        }
        if open {
            self.wb.revisions.history = Some(win);
        }
    }
}

#[cfg(test)]
mod tests;
