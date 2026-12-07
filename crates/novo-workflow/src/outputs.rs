//! The output log: what the program wrote for a project, where, and when.
//!
//! Every export, delivery set and report the program writes is recorded with
//! the command that made it and the file (or folder) it went to, so the
//! Export centre can show where each one last went and say so after each
//! export, instead of leaving the person to find the file. The log is per
//! user and per project (the app keeps it in the user settings, keyed by the
//! project file), bounded, newest last, and never marks a project as
//! changed. This module is pure: the clock and the file system are the
//! caller's.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// How much later than an output the project file may change before the
/// output counts as older than the project.
pub const STALE_GRACE_SECS: u64 = 5;

/// How many records one project keeps.
pub const MAX_RECORDS: usize = 60;

/// One thing the program wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputRecord {
    /// The export command that made it (`export.pdf`); empty when the write
    /// did not come from one.
    #[serde(default)]
    pub command: String,
    /// The file written, or the folder when a command wrote a set of files.
    pub path: PathBuf,
    /// What the program said about it ("Wrote 12 pages", "Exported ...").
    #[serde(default)]
    pub text: String,
    /// Seconds since the Unix epoch.
    pub at: u64,
    /// The project's edit counter when it was written, and the run of the
    /// program it counted in (0 when unknown). The counter starts again
    /// when a project is opened, so it is only compared inside one run.
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub session: u64,
}

impl OutputRecord {
    /// Whether the project changed after this was written, so the file no
    /// longer shows the project. Inside the same run the edit counter
    /// decides; for a record of an earlier run the project file's last
    /// change (`modified`, seconds) is compared with the time it was written,
    /// with a little room for the save that follows an export.
    pub fn is_stale(&self, session: u64, revision: u64, modified: Option<u64>) -> bool {
        if self.session != 0 && self.session == session {
            return self.revision != revision;
        }
        modified.is_some_and(|m| m > self.at + STALE_GRACE_SECS)
    }

    /// The folder to open: the path itself for a folder, else its parent.
    pub fn folder(&self) -> &Path {
        folder_of(&self.path)
    }

    /// The file name, or the folder name for a set.
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

/// The folder a result lives in: `path` when it has an extension-less last
/// part that is not a known file (a folder), else its parent.
fn folder_of(path: &Path) -> &Path {
    if path.extension().is_none() {
        path
    } else {
        path.parent().unwrap_or(path)
    }
}

/// The records of one project and the folder the person chose for its output.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputLog {
    /// Where exports go when the person chose a folder for this project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// Oldest first.
    #[serde(default)]
    pub records: Vec<OutputRecord>,
}

impl OutputLog {
    /// Adds a record. The same command writing the same file again replaces
    /// the older record, so the log lists each output once with its latest
    /// time. Past [`MAX_RECORDS`] the oldest go.
    pub fn record(&mut self, command: &str, path: &Path, text: &str, at: u64) {
        self.record_state(command, path, text, at, 0, 0);
    }

    /// [`record`](Self::record) with the project state the file shows.
    pub fn record_state(
        &mut self,
        command: &str,
        path: &Path,
        text: &str,
        at: u64,
        revision: u64,
        session: u64,
    ) {
        self.records
            .retain(|r| !(r.command == command && r.path == path));
        self.records.push(OutputRecord {
            command: command.to_owned(),
            path: path.to_owned(),
            text: text.to_owned(),
            at,
            revision,
            session,
        });
        if self.records.len() > MAX_RECORDS {
            let excess = self.records.len() - MAX_RECORDS;
            self.records.drain(..excess);
        }
    }

    /// The newest record of a command.
    pub fn last_for(&self, command: &str) -> Option<&OutputRecord> {
        self.records.iter().rev().find(|r| r.command == command)
    }

    /// The newest record of any command.
    pub fn latest(&self) -> Option<&OutputRecord> {
        self.records.last()
    }

    /// The newest records first, at most `n`.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = &OutputRecord> {
        self.records.iter().rev().take(n)
    }

    /// Forgets records whose file is gone: `exists` answers for a path.
    pub fn prune(&mut self, exists: impl Fn(&Path) -> bool) {
        self.records.retain(|r| exists(&r.path));
    }
}

/// "just now", "5 min ago", "3 h ago", "2 days ago". A time in the future
/// (a clock that moved back) reads as "just now".
pub fn ago(now: u64, at: u64) -> String {
    let secs = now.saturating_sub(at);
    match secs {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => {
            let days = secs / 86_400;
            format!("{days} day{} ago", if days == 1 { "" } else { "s" })
        }
    }
}

/// The result line of the Export centre for a record: what was written,
/// where, and how long ago.
pub fn result_line(record: &OutputRecord, now: u64) -> String {
    let what = if record.text.is_empty() {
        format!("Wrote {}", record.name())
    } else {
        record.text.clone()
    };
    format!("{what} · {}", ago(now, record.at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_output_is_listed_once_with_its_latest_time() {
        let mut log = OutputLog::default();
        log.record("export.pdf", Path::new("/d/a.pdf"), "Wrote a.pdf", 10);
        log.record("export.bom", Path::new("/d/b.xlsx"), "", 20);
        log.record("export.pdf", Path::new("/d/a.pdf"), "Wrote a.pdf", 30);
        assert_eq!(log.records.len(), 2);
        assert_eq!(log.latest().map(|r| r.at), Some(30));
        assert_eq!(log.last_for("export.bom").map(|r| r.at), Some(20));
        assert!(log.last_for("export.dxf_all").is_none());
    }

    #[test]
    fn the_log_is_bounded_and_drops_the_oldest() {
        let mut log = OutputLog::default();
        for i in 0..(MAX_RECORDS as u64 + 5) {
            log.record("export.pdf", Path::new(&format!("/d/{i}.pdf")), "", i);
        }
        assert_eq!(log.records.len(), MAX_RECORDS);
        assert_eq!(log.records[0].at, 5);
    }

    #[test]
    fn a_file_opens_its_folder_and_a_set_opens_itself() {
        let file = OutputRecord {
            command: String::new(),
            path: PathBuf::from("/d/job/a.pdf"),
            text: String::new(),
            at: 0,
            revision: 0,
            session: 0,
        };
        assert_eq!(file.folder(), Path::new("/d/job"));
        assert_eq!(file.name(), "a.pdf");
        let set = OutputRecord {
            path: PathBuf::from("/d/job/Handover"),
            ..file
        };
        assert_eq!(set.folder(), Path::new("/d/job/Handover"));
    }

    #[test]
    fn an_output_is_stale_when_the_project_changed_after_it() {
        let mut log = OutputLog::default();
        log.record_state("export.pdf", Path::new("/d/a.pdf"), "", 1000, 7, 42);
        let r = log.latest().unwrap().clone();
        // Same run: the edit counter decides, the file time does not matter.
        assert!(!r.is_stale(42, 7, Some(9999)));
        assert!(r.is_stale(42, 8, None));
        // An earlier run: the project file's time against the output's.
        assert!(!r.is_stale(43, 0, Some(1003)));
        assert!(r.is_stale(43, 0, Some(1006)));
        assert!(!r.is_stale(43, 0, None));
        // A record with no state (older settings) uses the file time too.
        let old = OutputRecord { session: 0, ..r };
        assert!(old.is_stale(0, 0, Some(2000)));
    }

    #[test]
    fn times_read_in_plain_words() {
        assert_eq!(ago(100, 100), "just now");
        assert_eq!(ago(100, 500), "just now");
        assert_eq!(ago(400, 100), "5 min ago");
        assert_eq!(ago(7300, 0), "2 h ago");
        assert_eq!(ago(86_400, 0), "1 day ago");
        assert_eq!(ago(3 * 86_400, 0), "3 days ago");
    }

    #[test]
    fn the_result_line_names_what_went_where_and_when() {
        let r = OutputRecord {
            command: "export.pdf".into(),
            path: PathBuf::from("/d/a.pdf"),
            text: String::new(),
            at: 0,
            revision: 0,
            session: 0,
        };
        assert_eq!(result_line(&r, 120), "Wrote a.pdf · 2 min ago");
        let r = OutputRecord {
            text: "Exported 12 pages".into(),
            ..r
        };
        assert_eq!(result_line(&r, 0), "Exported 12 pages · just now");
    }

    #[test]
    fn pruning_forgets_files_that_are_gone_and_the_log_survives_json() {
        let mut log = OutputLog {
            folder: Some(PathBuf::from("/out")),
            ..Default::default()
        };
        log.record("export.pdf", Path::new("/d/a.pdf"), "x", 1);
        log.record("export.bom", Path::new("/d/b.xlsx"), "y", 2);
        let json = serde_json::to_string(&log).expect("json");
        let mut back: OutputLog = serde_json::from_str(&json).expect("back");
        assert_eq!(back, log);
        back.prune(|p| p.ends_with("b.xlsx"));
        assert_eq!(back.records.len(), 1);
    }
}
