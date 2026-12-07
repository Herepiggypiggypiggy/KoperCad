//! What the program wrote and where: the app side of
//! `novo_workflow::outputs`. Every file an export reports (`message_file`)
//! is recorded for the open project with the export command that made it, so
//! the Export centre can say where each one last went, list the recent ones
//! and open their folders. The person can also choose one output folder per
//! project; exports that pick their own place use it. Kept per user in the
//! settings, never in the project file.
//!
//! Where the user finds it: File > Export..., the footer line and the detail
//! pane of the Export centre.

use std::path::{Path, PathBuf};

use novo_workflow::outputs::{OutputLog, OutputRecord};

use super::{NovoApp, pdf, projects_dir};

/// Seconds since the Unix epoch.
pub(super) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// One number for this run of the program: when it first asked.
fn session() -> u64 {
    static SESSION: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SESSION.get_or_init(|| now_secs().max(1))
}

impl NovoApp {
    /// Whether the project changed after `record` was written (see
    /// `OutputRecord::is_stale`).
    pub(super) fn output_is_stale(&self, record: &OutputRecord) -> bool {
        let Some(doc) = self.backend.document() else {
            return false;
        };
        let modified = self
            .backend
            .file()
            .and_then(|f| std::fs::metadata(f).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        record.is_stale(session(), doc.project().revision(), modified)
    }

    fn output_key(&self) -> String {
        self.backend
            .file()
            .as_deref()
            .map_or_else(|| "untitled".to_owned(), pdf::owner_tag)
    }

    /// The output log of the open project (empty when nothing was written).
    pub(super) fn output_log(&self) -> OutputLog {
        self.settings
            .outputs
            .get(&self.output_key())
            .cloned()
            .unwrap_or_default()
    }

    /// Records a file an export reported.
    pub(super) fn record_output(&mut self, path: &Path, text: &str) {
        if !self.is_open() {
            return;
        }
        let key = self.output_key();
        let command = self.wb.exports.command.clone();
        let revision = self
            .backend
            .document()
            .map_or(0, |d| d.project().revision());
        self.settings.outputs.entry(key).or_default().record_state(
            &command,
            path,
            text,
            now_secs(),
            revision,
            session(),
        );
    }

    /// The folder the person chose for this project's output, if any.
    pub(super) fn chosen_output_folder(&self) -> Option<PathBuf> {
        self.settings
            .outputs
            .get(&self.output_key())?
            .folder
            .clone()
    }

    /// Chooses (or with `None` forgets) the output folder of this project.
    pub(super) fn set_output_folder(&mut self, folder: Option<PathBuf>) {
        let key = self.output_key();
        self.settings.outputs.entry(key).or_default().folder = folder;
    }

    /// The folder exports go to when they have no better place: the chosen
    /// folder, else `<Documents>\KoperCAD`.
    pub(super) fn default_output_dir(&self) -> Option<PathBuf> {
        self.chosen_output_folder().or_else(projects_dir)
    }

    /// The records still on disk, newest first.
    pub(super) fn recent_outputs(&self, n: usize) -> Vec<OutputRecord> {
        let mut log = self.output_log();
        log.prune(|p| p.exists());
        log.recent(n).cloned().collect()
    }
}

/// Opens a file or folder with the system's own program (no elevation).
#[cfg_attr(test, allow(dead_code))]
pub(super) fn open_target(path: &Path) -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not open {}: {e}", path.display()))
}

impl NovoApp {
    /// Opens `path` and says so in a message when that fails.
    pub(super) fn open_output(&mut self, path: &Path) {
        #[cfg(test)]
        {
            self.wb.exports.opened = Some(path.to_owned());
        }
        #[cfg(not(test))]
        if let Err(why) = open_target(path) {
            self.message(super::Level::Warning, why);
        }
    }
}

#[cfg(test)]
mod tests;
