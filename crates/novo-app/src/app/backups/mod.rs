//! The Backups window: every kept copy of the open project's file, newest
//! first. A backup is opened as a copy beside the project, so nothing is
//! overwritten.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_storage::Backup;

use super::{Leaving, Level, NovoApp};

/// The window while it is open.
#[derive(Default)]
pub(crate) struct BackupsWindow;

/// `2026-12-25 01:30`, in UTC.
pub(crate) fn when(secs: u64) -> String {
    let day = super::revisions::iso_date((secs / 86_400) as i64);
    format!("{day} {:02}:{:02}", secs % 86_400 / 3600, secs % 3600 / 60)
}

/// `1.2 MB`, `340 kB`.
fn size(bytes: u64) -> String {
    // From 999 001 bytes the kB figure would round up to "1000 kB".
    if bytes > 999_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{} kB", bytes.div_ceil(1000))
    }
}

/// The file a recovered copy was made from: `x.recovered.kopercad` or
/// `x.recovered-2.kopercad` came from `x.kopercad`.
pub(crate) fn original_of(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_str()?;
    let (name, number) = stem.rsplit_once(".recovered")?;
    let number = number.strip_prefix('-').unwrap_or(number);
    number.chars().all(|c| c.is_ascii_digit()).then(|| {
        path.with_file_name(format!(
            "{name}.{}",
            path.extension().unwrap_or_default().to_string_lossy()
        ))
    })
}

/// A name for the copy of `project` as it was at `made` that no file has yet.
pub(crate) fn copy_name(project: &Path, made: u64) -> PathBuf {
    let stem = project
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stamp = when(made).replace(':', "");
    let ext = novo_storage::PROJECT_EXTENSION;
    let mut path = project.with_file_name(format!("{stem} (backup {stamp}).{ext}"));
    let mut n = 2;
    while path.exists() {
        path = project.with_file_name(format!("{stem} (backup {stamp}) {n}.{ext}"));
        n += 1;
    }
    path
}

impl NovoApp {
    /// The `file.backups` command.
    pub(super) fn open_backups(&mut self) {
        if self.backend.document().is_some() {
            self.wb.revisions.backups = Some(BackupsWindow);
        }
    }

    /// Opens `backup` as a new file beside the project. With unsaved edits "Save changes?"
    /// comes first, and the copy is made only after the answer.
    pub(super) fn open_backup_copy(&mut self, backup: &Backup) {
        let bytes = match std::fs::read(&backup.path) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.message(Level::Warning, format!("The backup could not be read: {e}"));
                return;
            }
        };
        if self.is_open() && self.is_dirty() {
            let made = backup.made;
            self.leave_later(Leaving::OpenBackupCopy { made, bytes });
            return;
        }
        self.copy_backup_and_open(backup.made, &bytes);
    }

    pub(super) fn copy_backup_and_open(&mut self, made: u64, bytes: &[u8]) {
        let Some(project) = self.project_path.clone() else {
            return;
        };
        let copy = copy_name(&project, made);
        if let Err(e) = novo_storage::write_copy(&copy, bytes) {
            self.message(
                Level::Warning,
                format!("The backup could not be copied: {e}"),
            );
            return;
        }
        self.wb.revisions.backups = None;
        self.open_path(&copy);
        if self.project_path.as_deref() == Some(copy.as_path()) {
            let name = copy.file_name().unwrap_or_default().to_string_lossy();
            self.message(
                Level::Info,
                format!("Opened the copy {name}; the original file is as it was"),
            );
        }
    }

    pub(super) fn backups_window(&mut self, ctx: &egui::Context) {
        if self.wb.revisions.backups.is_none() {
            return;
        }
        let mut backups = self.backend.backups();
        // A recovered copy has none of its own yet: the damaged file's are what helps.
        let original = self
            .project_path
            .as_deref()
            .and_then(original_of)
            .map(|p| self.backend.backups_of(&p))
            .unwrap_or_default();
        let of_original = !original.is_empty();
        backups.extend(original);
        backups.sort_by_key(|b| std::cmp::Reverse(b.made));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let problem = self.backend.backup_problem();
        let mut open = true;
        let mut pick = None;
        let mut compare = None;
        super::panel::dialog(ctx, "Backups", [420.0, 380.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                ui.label(
                    "Saving keeps a copy on this computer, at most one every two minutes: the \
                     newest 30, then one a day for 30 days. Opening one makes a new file. A moved or \
                     renamed project starts a new list.",
                );
                if let Some(problem) = &problem {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("The last save could not be backed up: {problem}"),
                    );
                }
                if of_original {
                    ui.label("This is a recovered copy: the list holds the original's backups.");
                }
                if backups.is_empty() {
                    ui.weak("No backups yet. Save the project to make the first one.");
                    return;
                }
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for backup in &backups {
                        ui.horizontal(|ui| {
                            ui.label(format!("{} UTC", when(backup.made)));
                            ui.weak(size(backup.bytes));
                            if backup.made > now {
                                ui.weak("dated ahead of this clock");
                            }
                            if ui.button("Open a copy").clicked() {
                                pick = Some(backup.clone());
                            }
                            if ui
                                .button("Compare")
                                .on_hover_text("List what changed since this copy was kept")
                                .clicked()
                            {
                                compare = Some(backup.clone());
                            }
                        });
                    }
                });
            });
        if !open {
            self.wb.revisions.backups = None;
        }
        if let Some(backup) = compare {
            let name = format!("Backup {} UTC", when(backup.made));
            self.compare_with_copy(&backup.path, name, false);
        }
        if let Some(backup) = pick {
            self.open_backup_copy(&backup);
        }
    }
}

#[cfg(test)]
mod tests;
