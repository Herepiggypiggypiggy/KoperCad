//! Revisions in the app (docs/DESIGN.md §7): the Issue revision window.
//! The engine (index rule, snapshot, freezes) is `novo-revisions`; the
//! window proposes everything and asks only for the description.

use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;
use novo_core::{AnyId, Command, Project, RevisionId};
use novo_revisions::{IndexRule, RestoreScope};

use super::{Level, NovoApp};
use crate::backend::BackendError;

/// What the Issue revision window holds while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IssueDraft {
    pub index: String,
    pub date: String,
    pub author: String,
    pub description: String,
    /// A longer note on why; kept with the revision.
    pub note: String,
    /// Lock every page with the revision, so the released sheets cannot be
    /// edited by accident.
    pub lock: bool,
    /// Issue without saying what changed (otherwise the description is
    /// required).
    pub no_description: bool,
    /// Why the last attempt failed, shown in the window.
    pub error: Option<String>,
}

/// A restore waiting for the person's yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RestoreAsk {
    revision: RevisionId,
    scope: RestoreScope,
    index: String,
    inserted: usize,
    replaced: usize,
    removed: usize,
}

/// The rule the project's revisions follow, read from the latest index:
/// `01` is padded, `3` is numbers, anything else is letters. A project
/// without revisions starts with letters.
pub(crate) fn index_rule(project: &Project) -> IndexRule {
    let Some(latest) = project.latest_revision() else {
        return IndexRule::Letters;
    };
    let digits = !latest.index.is_empty() && latest.index.bytes().all(|c| c.is_ascii_digit());
    match (
        digits,
        latest.index.starts_with('0') && latest.index.len() > 1,
    ) {
        (true, true) => IndexRule::Padded,
        (true, false) => IndexRule::Numbers,
        _ => IndexRule::Letters,
    }
}

/// Today's date as `YYYY-MM-DD` (UTC; the model keeps plain ISO dates).
pub(crate) fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    iso_date((secs / 86_400) as i64)
}

/// The civil date of a day count since 1970-01-01.
pub(super) fn iso_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

impl NovoApp {
    /// Opens the window with the next index, today and the remembered
    /// initials; text after the verb (`issue Motor M3 added`) is the
    /// description.
    pub(super) fn open_issue_revision(&mut self, description: Option<&str>) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let index = index_rule(project).next(project).unwrap_or_default();
        self.wb.revisions.issue = Some(IssueDraft {
            index,
            date: today(),
            author: self.settings.initials.clone(),
            description: description.unwrap_or_default().trim().to_owned(),
            note: String::new(),
            lock: true,
            no_description: false,
            error: None,
        });
    }

    pub(super) fn issue_revision_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.wb.revisions.issue.take() else {
            return;
        };
        let mut issue = false;
        let shown = if draft.index.is_empty() {
            "Issue revision".to_owned()
        } else {
            format!("Issue revision {}", draft.index)
        };
        let modal = super::panel::modal(ctx, "issue_revision", shown, [380.0, 0.0], |ui| {
            crate::app::window_help::add(
                ui.ctx(),
                "Freezes the pages as they are now and keeps a copy to compare with.",
            );
            ui.add_space(8.0);
            ui.label("What changed");
            let text = ui.add(
                egui::TextEdit::singleline(&mut draft.description)
                    .hint_text("Motor M3 added")
                    .desired_width(f32::INFINITY),
            );
            // The field takes focus whenever nothing else holds it: the first
            // frames can go to closing the command palette that opened this
            // window or to docking it as a pane, and either drops the focus.
            if !text.has_focus() && !text.lost_focus() && ui.ctx().memory(|m| m.focused()).is_none()
            {
                text.request_focus();
            }
            if text.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                issue = true;
            }
            ui.checkbox(&mut draft.no_description, "No description")
                .on_hover_text("Issue without saying what changed");
            ui.add_space(6.0);
            ui.label("Note (optional)");
            ui.add(
                egui::TextEdit::multiline(&mut draft.note)
                    .hint_text("Why: the longer story, kept with the revision")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.checkbox(&mut draft.lock, "Lock the released pages")
                .on_hover_text(
                    "Locked pages refuse edits to their drawing until File > Revisions > Unlock page (reports and parts are not locked), \
                     and Restore brings a locked page back as issued",
                );
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label("Index");
                ui.add(egui::TextEdit::singleline(&mut draft.index).desired_width(48.0));
                ui.label("Date");
                ui.add(egui::TextEdit::singleline(&mut draft.date).desired_width(86.0));
                ui.label("By");
                ui.add(egui::TextEdit::singleline(&mut draft.author).desired_width(48.0));
            });
            if let Some(error) = &draft.error {
                ui.add_space(4.0);
                ui.colored_label(crate::theme::ui_palette().error, error);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = format!("Issue {}", draft.index);
                if ui
                    .add_enabled(!draft.index.trim().is_empty(), egui::Button::new(label))
                    .clicked()
                {
                    issue = true;
                }
                ui.weak("Enter issues · Esc cancels");
            });
        });
        if modal.should_close() {
            return;
        }
        if issue {
            self.submit_issue(draft);
        } else {
            self.wb.revisions.issue = Some(draft);
        }
    }

    /// Issues the revision the window describes. On success the window
    /// closes; on a refusal it stays, saying why.
    pub(crate) fn submit_issue(&mut self, mut draft: IssueDraft) {
        if draft.description.trim().is_empty() && !draft.no_description {
            draft.error = Some("Say what changed, or tick No description".to_owned());
            self.wb.revisions.issue = Some(draft);
            return;
        }
        if let Some(why) = super::flags::jobs::qa_forced_error("revision.issue") {
            self.job_fail("revision.issue", "Revision not issued", Level::Error, why);
            return;
        }
        let index = draft.index.trim().to_owned();
        let author = draft.author.trim().to_owned();
        let result = self.backend.issue_revision_locking(
            Some(index),
            draft.date.trim(),
            &author,
            draft.description.trim(),
            draft.note.trim(),
            draft.lock,
        );
        match result {
            Ok(issued) => {
                self.job_ok("revision.issue");
                self.settings.initials = author;
                self.changed_outside_canvas(&issued.changes);
                let note = match &issued.unchanged_since {
                    Some(since) => format!(" · no changes since {since}"),
                    None => String::new(),
                };
                let locked = if draft.lock { " · pages locked" } else { "" };
                self.message(
                    Level::Info,
                    format!("Issued revision {}{note}{locked}", issued.index),
                );
            }
            Err(BackendError::Model(e)) => {
                draft.error = Some(e.to_string());
                self.wb.revisions.issue = Some(draft);
            }
            Err(e @ BackendError::IssuedNotLocked(..)) => {
                if let BackendError::IssuedNotLocked(_, changes) = &e {
                    self.changed_outside_canvas(changes);
                }
                self.job_fail(
                    "revision.issue",
                    "Revision not issued",
                    Level::Error,
                    format!("{e}."),
                );
            }
            Err(e) => {
                self.job_fail(
                    "revision.issue",
                    "Revision not issued",
                    Level::Error,
                    format!("Could not issue the revision: {e}"),
                );
            }
        }
    }
}

impl NovoApp {
    /// Locks (`true`) or unlocks the page on screen with the latest
    /// revision's index.
    pub(super) fn set_page_lock(&mut self, lock: bool) {
        let Some(page) = self.current_page else {
            self.message(Level::Info, "Open a page first".to_owned());
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let name = project
            .page(page)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let project_latest = project.latest_revision().map(|r| r.index.clone());
        let was_locked = project.page(page).is_some_and(|p| p.locked.is_some());
        // Nothing to change: say so instead of reporting a lock that did not move.
        if lock == was_locked {
            let state = if lock { "already locked" } else { "not locked" };
            self.message(Level::Info, format!("Page {name} is {state}"));
            return;
        }
        let command = if lock {
            let Some(latest) = project.latest_revision() else {
                self.message(
                    Level::Info,
                    "No revision yet: Issue revision first, it locks the pages".to_owned(),
                );
                return;
            };
            Command::LockPage {
                page,
                revision: latest.index.clone(),
            }
        } else {
            Command::UnlockPage { page }
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.execute(command) {
            Ok(outcome) => {
                self.changed_outside_canvas(&outcome.changes);
                if !lock {
                    self.dismiss_lock_refusals();
                }
                let word = if lock { "locked" } else { "unlocked" };
                let undo = if lock { "" } else { ". Undo locks it again" };
                let since = project_latest.map_or_else(String::new, |i| format!(" (since {i})"));
                self.message(
                    Level::Info,
                    format!(
                        "Page {name} {word}{}{undo}",
                        if lock { since } else { String::new() }
                    ),
                );
            }
            Err(e) => self.job_fail(
                "revision.lock",
                "Lock not changed",
                Level::Error,
                format!("Could not change the lock: {e}"),
            ),
        }
    }

    /// Asks before a restore from the Compare window: shows what it would
    /// replace. Esc or a click outside cancels.
    pub(super) fn ask_restore(&mut self, revision: RevisionId, scope: RestoreScope) {
        let Some(snapshot) = self.backend.revision_snapshot(revision) else {
            self.job_fail(
                "revision.restore",
                "Restore not possible",
                Level::Error,
                "This revision has no stored copy to restore".to_owned(),
            );
            return;
        };
        let Some(doc) = self.backend.document() else {
            return;
        };
        match novo_revisions::preview(doc, &snapshot, &scope) {
            Ok(p) if p.is_empty() => {
                self.message(
                    Level::Info,
                    "Already as issued with that revision".to_owned(),
                );
            }
            Ok(p) => {
                let index = snapshot
                    .issued_revision(revision)
                    .map(|r| r.index.clone())
                    .unwrap_or_default();
                self.wb.revisions.restore = Some(RestoreAsk {
                    revision,
                    scope,
                    index,
                    inserted: p.inserted,
                    replaced: p.replaced,
                    removed: p.removed,
                });
            }
            Err(e) => self.job_fail(
                "revision.restore",
                "Restore not possible",
                Level::Error,
                format!("Could not restore: {e}"),
            ),
        }
    }

    pub(super) fn restore_ask_dialog(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.wb.revisions.restore.take() else {
            return;
        };
        let mut yes = false;
        let what = match ask.scope {
            RestoreScope::Project => "the whole project",
            RestoreScope::Pages(_) => "this page",
            RestoreScope::Objects(_) => "this object",
        };
        let title = format!("Restore {what} to revision {}?", ask.index);
        let modal = super::panel::modal(ctx, "restore_ask", title, [360.0, 0.0], |ui| {
            ui.add_space(6.0);
            ui.label(format!(
                "Replace {} things? {} brought back, {} reset to how they were, {} removed because they were added since.",
                ask.inserted + ask.replaced + ask.removed,
                ask.inserted,
                ask.replaced,
                ask.removed
            ));
            ui.weak("Undo takes it back while this project stays open. Esc cancels.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Yes, restore").clicked() {
                    yes = true;
                }
                if ui.button("Cancel").clicked() {
                    ui.close();
                }
            });
        });
        if yes {
            self.restore_to(ask.revision, ask.scope);
        } else if !modal.should_close() {
            self.wb.revisions.restore = Some(ask);
        }
    }

    /// `restore A`: puts the page on screen back to revision A.
    pub(super) fn restore_page_command(&mut self, argument: Option<&str>) {
        let word = argument.unwrap_or("").trim();
        let Some(page) = self.current_page else {
            self.message(Level::Info, "Open a page first".to_owned());
            return;
        };
        let revision = self
            .backend
            .document()
            .and_then(|d| d.project().revision_by_index(word))
            .map(|r| r.id);
        match revision {
            Some(revision) => self.restore_to(revision, RestoreScope::Pages(vec![page])),
            None => self.message(
                Level::Info,
                "Name the revision to go back to, for example: restore A".to_owned(),
            ),
        }
    }

    /// Takes one change of a comparison back: `id` as it was in `revision`.
    pub(super) fn take_back_change(&mut self, revision: RevisionId, id: AnyId) {
        let Some(snapshot) = self.backend.revision_snapshot(revision) else {
            self.message(Level::Info, "That revision has no kept copy");
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match novo_revisions::take_back(doc, &snapshot, id) {
            Ok(done) if done.is_empty() => {
                self.message(Level::Info, "It already is as it was");
            }
            Ok(done) => {
                self.changed_outside_canvas(&done.changes);
                self.job_ok("revision.take_back");
                self.message(Level::Info, "Taken back; Ctrl+Z undoes it");
            }
            Err(e) => self.job_fail(
                "revision.take_back",
                "Not taken back",
                Level::Warning,
                e.to_string(),
            ),
        }
    }

    /// Puts `scope` back to the state kept with `revision`. One undo step.
    pub(super) fn restore_to(&mut self, revision: RevisionId, scope: RestoreScope) {
        let Some(snapshot) = self.backend.revision_snapshot(revision) else {
            self.job_fail(
                "revision.restore",
                "Restore not possible",
                Level::Error,
                "This revision has no stored copy to restore".to_owned(),
            );
            return;
        };
        let index = snapshot
            .issued_revision(revision)
            .map(|r| r.index.clone())
            .unwrap_or_default();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match novo_revisions::restore(doc, &snapshot, &scope) {
            Ok(restored) if restored.is_empty() => {
                self.message(Level::Info, format!("Already as issued with {index}"));
            }
            Ok(restored) => {
                self.changed_outside_canvas(&restored.changes);
                self.message(
                    Level::Info,
                    format!(
                        "Restored to revision {index}: {} brought back, {} reset, {} removed. Undo takes it back",
                        restored.inserted, restored.replaced, restored.removed
                    ),
                );
            }
            Err(e) => self.job_fail(
                "revision.restore",
                "Restore not possible",
                Level::Error,
                format!("Could not restore: {e}"),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocking_takes_the_lock_refusal_off_the_screen() {
        use crate::actions::Action;
        use crate::app::gate1_tests::Drive;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        d.app.message(
            Level::Error,
            "Page 1: it is locked with revision A; unlock it to edit",
        );
        d.app.dismiss_lock_refusals();
        let last = d.app.messages().last().expect("a message");
        assert!(last.dismissed);
    }

    #[test]
    fn unlock_page_on_a_page_that_was_never_locked_says_so() {
        use crate::actions::Action;
        use crate::app::gate1_tests::Drive;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        d.app.set_page_lock(false);
        let said: Vec<String> = d.app.messages().iter().map(|m| m.text.clone()).collect();
        assert!(
            said.iter().any(|t| t.ends_with("is not locked")),
            "{said:?}"
        );
        assert!(
            !said
                .iter()
                .any(|t| t.ends_with(" unlocked. Undo locks it again")),
            "{said:?}"
        );
    }

    #[test]
    fn the_civil_date_of_a_day_count() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(iso_date(59), "1970-03-01");
        assert_eq!(iso_date(11_016), "2000-02-29");
        assert_eq!(iso_date(20_741), "2026-10-15");
    }
}
