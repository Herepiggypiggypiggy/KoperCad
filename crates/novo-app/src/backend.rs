//! The hook between the shell and the project file.
//!
//! The open project is a [`novo_core::Document`]. A [`ProjectBackend`] owns it
//! and moves it to and from disk. Every edit's [`ChangeSet`] must reach
//! [`ProjectBackend::record`] so saves and autosaves include it; the shell
//! does that for undo and redo, and [`crate::OpenPage`] does it for the
//! canvas.
//!
//! [`StorageBackend`] keeps the project in a `.kopercad` file (older `.novo` still opens) through
//! `novo-storage`; [`MemoryBackend`] keeps it in memory, for tests.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use novo_core::{ChangeSet, Document, ModelError, PageId, Project};
use novo_storage::{Session, StorageError};

#[derive(Debug)]
pub enum BackendError {
    /// The feature is not built yet.
    Unavailable(&'static str),
    Model(ModelError),
    Storage(StorageError),
    /// The open project could not be written before closing it, so it was
    /// left open (see [`ProjectBackend::close`]).
    NotWritten(StorageError),
    /// No index follows the latest revision under the rule; type one.
    NoNextIndex,
    /// The project is open read-only; saving over its file is refused.
    ReadOnly,
    /// The revision was issued but its pages could not be locked.
    IssuedNotLocked(Box<ModelError>, Box<novo_core::ChangeSet>),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Unavailable(what) => write!(f, "{what} is not available yet"),
            BackendError::Model(e) => write!(f, "{e}"),
            BackendError::Storage(e) => write!(f, "{e}"),
            BackendError::IssuedNotLocked(e, _) => write!(
                f,
                "the revision was issued, but locking the pages failed ({e}); lock them from File > Revisions"
            ),
            BackendError::NoNextIndex => {
                write!(f, "no index follows the latest revision, type one")
            }
            BackendError::ReadOnly => write!(
                f,
                "the project is open read-only, so its file is not written; use Save as to keep a copy"
            ),
            BackendError::NotWritten(e) => {
                write!(
                    f,
                    "the open project could not be written ({e}), so it stays open"
                )
            }
        }
    }
}

impl std::error::Error for BackendError {}

impl From<ModelError> for BackendError {
    fn from(e: ModelError) -> Self {
        BackendError::Model(e)
    }
}

impl From<novo_revisions::IssueError> for BackendError {
    fn from(e: novo_revisions::IssueError) -> Self {
        match e {
            novo_revisions::IssueError::NoIndex => BackendError::NoNextIndex,
            novo_revisions::IssueError::Model(e) => BackendError::Model(e),
            novo_revisions::IssueError::Storage(e) => BackendError::Storage(e),
            novo_revisions::IssueError::LockFailed { reason, issued } => {
                BackendError::IssuedNotLocked(Box::new(reason), Box::new(issued.changes))
            }
        }
    }
}

impl From<StorageError> for BackendError {
    fn from(e: StorageError) -> Self {
        BackendError::Storage(e)
    }
}

/// Unsaved work found when a project was opened after a crash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryOffer {
    pub autosaved_at: Option<SystemTime>,
}

/// Things worth telling the user after a project opened.
#[derive(Debug, Default)]
pub struct OpenReport {
    /// A damaged recovery file was kept here instead of being deleted.
    pub set_aside: Option<PathBuf>,
}

/// Owns the open project and moves it to and from disk.
///
/// At most one project is open at a time.
pub trait ProjectBackend {
    /// Starts a new, unsaved project, replacing any open one. Fails, leaving
    /// the open project as it was, if that one cannot be written first.
    fn new_project(&mut self, name: &str) -> Result<(), BackendError>;

    /// Starts a new, unsaved project holding `project`, replacing any open
    /// one, as [`Self::new_project`] does. It is the way a lesson's sample
    /// project opens. The project counts as saved until the first edit.
    fn new_project_from(&mut self, _project: Project) -> Result<(), BackendError> {
        Err(BackendError::Unavailable("Opening a sample project"))
    }

    /// Starts a new, unsaved project from a document drawn elsewhere (on a
    /// worker thread), keeping its saved state, replacing any open one.
    fn adopt_document(&mut self, document: Document) -> Result<(), BackendError> {
        self.new_project_from(document.project().clone())
    }

    /// Opens a project file, replacing any open project. A file from
    /// [`Self::unsaved_projects`] opens as an untitled project. Fails,
    /// leaving the open project as it was, if that one cannot be written
    /// first.
    fn open(&mut self, path: &Path) -> Result<OpenReport, BackendError>;

    /// Opens a project file for looking only, replacing any open project:
    /// the file is read without a lock, never written, and nothing is
    /// autosaved. [`Self::save`] to the same file is refused; saving to
    /// another file keeps a writable copy and ends the read-only state.
    fn open_read_only(&mut self, _path: &Path) -> Result<OpenReport, BackendError> {
        Err(BackendError::Unavailable("Opening read-only"))
    }

    /// True while the open project is read-only (see
    /// [`Self::open_read_only`]).
    fn is_read_only(&self) -> bool {
        false
    }

    /// Sets how often the open project and its recovery file are written
    /// (the Preferences autosave interval). Applies to every project opened
    /// later too.
    fn set_autosave_interval(&mut self, _interval: Duration) {}

    /// Writes the open project to `path` and clears the unsaved flag.
    fn save(&mut self, path: &Path) -> Result<(), BackendError>;

    /// Closes the open project. A saved project's file is not written: it
    /// changes only at [`Self::save`], so the app asks first (and calls
    /// [`Self::discard_unsaved`] for "don't save"); unsaved changes nobody
    /// answered for stay in the recovery file. An untitled one with work
    /// is kept among [`Self::unsaved_projects`]. If writing that draft
    /// fails, the project stays open and the error is returned.
    fn close(&mut self) -> Result<(), BackendError>;

    fn document(&self) -> Option<&Document>;

    /// For edits only. Pass every resulting [`ChangeSet`] to [`Self::record`].
    fn document_mut(&mut self) -> Option<&mut Document>;

    /// Notes an edit so the next save and autosave include it.
    fn record(&mut self, _changes: &ChangeSet) {}

    /// True when the project has changes that are not saved.
    fn is_dirty(&self) -> bool {
        self.document().is_some_and(|d| d.is_dirty())
    }

    /// Drops the open project's unsaved changes (the answer "don't save"):
    /// afterwards it is not dirty, and closing it writes nothing.
    fn discard_unsaved(&mut self) {
        if let Some(document) = self.document_mut() {
            document.mark_saved();
        }
    }

    /// Unsaved work from a crash, waiting for [`Self::resolve_recovery`].
    fn recovery_offer(&self) -> Option<RecoveryOffer> {
        None
    }

    /// The kept backups of the open project's file, newest first.
    fn backups(&self) -> Vec<novo_storage::Backup> {
        Vec::new()
    }

    /// The kept backups of the project file at `path`, open or not, newest first.
    fn backups_of(&self, _path: &Path) -> Vec<novo_storage::Backup> {
        Vec::new()
    }

    /// Why the last save could not be backed up, if it could not.
    fn backup_problem(&self) -> Option<String> {
        None
    }

    /// The project as it was when `revision` was issued, if the file still
    /// keeps it (DESIGN §7).
    fn revision_snapshot(&self, _revision: novo_core::RevisionId) -> Option<Project> {
        None
    }

    /// The commissioning document kept in the project file (checks and
    /// punch list), as JSON. Not part of the model: not undone, not saved
    /// with the drawing.
    fn commissioning_json(&self) -> Option<String> {
        None
    }

    /// Keeps the commissioning document at once.
    fn set_commissioning_json(&mut self, _json: &str) {}

    /// The review notes kept in the project file, as JSON. Like the
    /// commissioning data they are not part of the model: not undone, and
    /// they never change the drawing's revision counter.
    fn review_notes_json(&self) -> Option<String> {
        None
    }

    /// Keeps the review notes at once.
    fn set_review_notes_json(&mut self, _json: &str) {}

    /// The summary of the last heat result kept in the project file, as JSON
    /// (verdict, devices, margins, hot spots). Not part of the model.
    fn heat_summary_json(&self) -> Option<String> {
        None
    }

    /// Keeps the heat summary at once. True when it was kept.
    fn set_heat_summary_json(&mut self, _json: &str) -> bool {
        false
    }

    /// Issues a revision: the model command and the snapshot kept in the
    /// project file, as one undo step (DESIGN §7). The caller passes
    /// [`novo_revisions::Issued::changes`] on to the views.
    fn issue_revision(
        &mut self,
        _index: Option<String>,
        _date: &str,
        _author: &str,
        _description: &str,
    ) -> Result<novo_revisions::Issued, BackendError> {
        Err(BackendError::Unavailable("Issuing revisions"))
    }

    /// [`Self::issue_revision`] with a longer note on why.
    fn issue_revision_noted(
        &mut self,
        _index: Option<String>,
        _date: &str,
        _author: &str,
        _description: &str,
        _note: &str,
    ) -> Result<novo_revisions::Issued, BackendError> {
        Err(BackendError::Unavailable("Issuing revisions"))
    }

    /// [`Self::issue_revision_noted`], and locks every page with the new
    /// revision when `lock` is set.
    fn issue_revision_locking(
        &mut self,
        index: Option<String>,
        date: &str,
        author: &str,
        description: &str,
        note: &str,
        lock: bool,
    ) -> Result<novo_revisions::Issued, BackendError> {
        let _ = lock;
        self.issue_revision_noted(index, date, author, description, note)
    }

    /// Restores (`true`) or throws away (`false`) the offered recovery.
    fn resolve_recovery(&mut self, _restore: bool) -> Result<(), BackendError> {
        Ok(())
    }

    /// Writes the unsaved work to the recovery file when due (never to the
    /// project file). Returns when to call again at the latest, so
    /// this also runs while the app is idle.
    fn tick(&mut self) -> Result<Option<Duration>, BackendError> {
        Ok(None)
    }

    /// The file holding the open project, temporary ones included.
    fn file(&self) -> Option<PathBuf> {
        None
    }

    /// The open project has never been saved under a name, such as one
    /// opened from [`Self::unsaved_projects`].
    fn is_untitled(&self) -> bool {
        false
    }

    /// Untitled projects closed with work in them, newest first, with when
    /// they last changed. Not the open one.
    fn unsaved_projects(&self) -> Vec<(PathBuf, SystemTime)> {
        Vec::new()
    }

    /// Reopens an unsaved new project a crash left behind, with its work
    /// offered through [`Self::recovery_offer`]. Returns whether it found one.
    fn restore_untitled(&mut self) -> Result<bool, BackendError> {
        Ok(false)
    }

    /// Moves unsaved new projects a crash left behind into the unsaved
    /// list ([`Self::unsaved_projects`]) without opening them. Used when
    /// the app starts with a named project, so the leftovers are not lost.
    fn shelve_untitled(&mut self) {}
}

/// The real backend: one `.kopercad` file per project. A saved project's
/// file changes only at [`ProjectBackend::save`]. Between saves, each
/// [`ProjectBackend::tick`] writes the work to a recovery file kept apart
/// from the project (in the per-user recovery folder), which a crash leaves
/// behind to be offered back; a clean close deletes it. The app asks before
/// it closes a project with unsaved changes ([`ProjectBackend::discard_unsaved`]
/// is the answer "don't save"); without that answer the work stays in the
/// recovery file.
///
/// With an untitled folder set, a new project is kept in a file there from
/// the start, autosaved to a recovery file so its work survives a crash.
/// The first save moves it to the chosen file. Closing it with work keeps
/// it there as `kept-*.kopercad`, offered through `unsaved_projects`; closing
/// it untouched deletes it.
#[derive(Default)]
pub struct StorageBackend {
    document: Option<Document>,
    /// `None` for a new project until it is first saved, unless untitled
    /// projects are kept on disk.
    session: Option<Session>,
    recovery: Option<novo_storage::Recovered>,
    /// The project shown is a restored recovery that differs from the file.
    restored_unsaved: bool,
    /// Where unsaved new projects are kept.
    untitled_dir: Option<PathBuf>,
    /// The open project's file is a temporary one in `untitled_dir`.
    untitled: Option<PathBuf>,
    /// The per-user folder for the recovery files of saved projects, so
    /// nothing is written next to the user's files. `None` keeps them
    /// beside the project. Untitled projects already live in app data.
    recovery_dir: Option<PathBuf>,
    /// The per-user folder backups of saved projects are kept under; `None`
    /// keeps no backups.
    backup_root: Option<PathBuf>,
    /// Why the last backup was not written.
    backup_problem: Option<String>,
    /// The open untitled project came from a kept file, so it is kept
    /// again on close even without new changes.
    keep: bool,
    /// The file the open project was read from without being able to write
    /// it back. There is no session then: no lock, no recovery file.
    read_only: Option<PathBuf>,
    /// What the read-only file keeps beside its model (revision snapshots,
    /// sidecars), held in memory for viewing and for Save as.
    read_only_kept: Option<novo_storage::ProjectFile>,
    /// Notes or commissioning ticks were changed in the read-only project.
    /// Only Save as can keep them, so closing has to ask.
    read_only_changed: bool,
    /// The person's autosave interval; `None` keeps the storage default.
    autosave_interval: Option<Duration>,
    /// Tests: writes to the project file fail, as for a locked file or a
    /// drive that went away.
    #[cfg(test)]
    pub(crate) fail_writes: bool,
}

/// Prefix of untitled projects closed with work in them.
const KEPT: &str = "kept-";
/// Ends the project name in the file name of a kept draft.
const KEPT_SEP: &str = "~";

/// The project name as it is written into a kept draft's file name: short,
/// with nothing a file name cannot hold. Empty for a project that was never
/// named.
fn kept_slug(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || name == "Untitled" {
        return String::new();
    }
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '+' | '=' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The name a kept draft is listed under on the start screen: the project's
/// name when it had one, otherwise "Untitled".
pub fn kept_label(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix(KEPT))
        .and_then(|n| n.split_once(KEPT_SEP))
        .map(|(label, _)| label.to_owned())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "Untitled".to_owned())
}

impl StorageBackend {
    /// Keeps unsaved new projects in `dir`, which is created when needed.
    pub fn with_untitled_dir(dir: impl Into<PathBuf>) -> Self {
        let mut backend = Self::default();
        backend.untitled_dir = Some(dir.into());
        backend
    }

    /// Keeps the recovery files of saved projects in `dir` (created when
    /// needed) instead of beside them.
    pub fn with_recovery_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.recovery_dir = Some(dir.into());
        self
    }

    /// Keeps a backup of each saved project under `dir`.
    pub fn with_backup_root(mut self, dir: impl Into<PathBuf>) -> Self {
        self.backup_root = Some(dir.into());
        self
    }

    /// The folder of the backups of the project file at `path`.
    fn backup_dir_of(&self, path: &Path) -> Option<PathBuf> {
        if self.in_untitled_dir(path) {
            return None;
        }
        Some(novo_storage::backup_dir(self.backup_root.as_deref()?, path))
    }

    /// Keeps a copy of what was just saved. A backup that cannot be written
    /// does not fail the save.
    fn back_up_saved(&mut self, path: &Path) {
        let Some(dir) = self.backup_dir_of(path) else {
            return;
        };
        if let Some(session) = self.session.as_mut() {
            self.backup_problem = session
                .back_up(&dir, SystemTime::now())
                .err()
                .map(|e| e.to_string());
            if let Some(e) = &self.backup_problem {
                log::warn!("could not back up {}: {e}", path.display());
            }
        }
    }

    /// The recovery folder for the project file at `path`: none for
    /// untitled projects, whose files are already in app data.
    fn recovery_dir_for(&self, path: &Path) -> Option<&Path> {
        if self.in_untitled_dir(path) {
            None
        } else {
            self.recovery_dir.as_deref()
        }
    }

    /// The sidecar of the open file, or of the read-only one.
    fn sidecar_json(&self, key: &str) -> Option<String> {
        match &self.read_only_kept {
            Some(kept) => kept.sidecar(key),
            None => self.session.as_ref()?.sidecar(key),
        }
        .ok()
        .flatten()
    }

    /// In a read-only project this stays in memory and goes with Save as.
    fn put_sidecar_json(&mut self, key: &str, json: &str) -> Result<(), BackendError> {
        match (&mut self.read_only_kept, &mut self.session) {
            (Some(kept), _) => {
                if kept.sidecar(key)?.as_deref() != Some(json) {
                    kept.put_sidecar(key, json)?;
                    self.read_only_changed = true;
                }
            }
            (None, Some(session)) => session.put_sidecar(key, json)?,
            (None, None) => {}
        }
        Ok(())
    }

    /// Writes and closes the open project's file. If the write fails,
    /// nothing is closed: the project stays open and bound to its file (with
    /// its work also put in the recovery file) and the error is returned, so
    /// the caller must not go on to replace or drop the project.
    fn close_session(&mut self) -> Result<(), BackendError> {
        // Undecided recovered work stays on disk (the session keeps its
        // recovery file), so an untitled project's file must stay with it
        // to be offered again on the next start.
        let undecided = self.recovery.is_some();
        let changed = self.read_only.is_none()
            && (self.restored_unsaved || self.document().is_some_and(|d| d.is_dirty()));
        let keep_untitled = self.untitled.is_some() && !undecided && (changed || self.keep);
        // Only a draft's own file is written here. The file of a saved
        // project changes at Save and nowhere else: unsaved changes are
        // dropped (the app asked first).
        let write = !undecided && changed && keep_untitled;
        let fail = self.writes_fail();
        if write
            && let (Some(session), Some(document)) = (self.session.as_mut(), &self.document)
            && let Err(e) = Self::write(session, document.project(), fail)
        {
            // Keep everything as it is so later edits are still written,
            // and put the work in the recovery file in case of a crash.
            if let Err(e) = session.autosave(document.project()) {
                log::error!("could not keep the unsaved work: {e}");
            }
            return Err(BackendError::NotWritten(e));
        }
        if changed && !undecided && self.untitled.is_none() {
            // Closed with unsaved changes nobody answered for (the app is
            // shutting down, or another project replaces this one): the
            // recovery file keeps the work and is offered at the next open.
            // Only "don't save" ([`ProjectBackend::discard_unsaved`]) drops it.
            if let (Some(session), Some(document)) = (self.session.as_mut(), &self.document) {
                let kept = if fail {
                    Err(std::io::Error::other("the recovery file cannot be written").into())
                } else {
                    session.autosave(document.project())
                };
                if let Err(e) = kept {
                    return Err(BackendError::NotWritten(e));
                }
            }
            self.session = None;
        }
        self.recovery = None;
        self.restored_unsaved = false;
        self.keep = false;
        self.read_only = None;
        self.read_only_kept = None;
        self.read_only_changed = false;
        let untitled = self.untitled.take();
        let Some(session) = self.session.take() else {
            return Ok(());
        };
        let closed = session.close();
        if let Some(path) = untitled
            && !undecided
        {
            if !keep_untitled {
                remove_file_if_exists(&path);
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && !name.starts_with(KEPT)
            {
                let label = self
                    .document
                    .as_ref()
                    .map(|d| kept_slug(&d.project().info().name))
                    .unwrap_or_default();
                let sep = if label.is_empty() { "" } else { KEPT_SEP };
                let kept = path.with_file_name(format!("{KEPT}{label}{sep}{name}"));
                if let Err(e) = std::fs::rename(&path, &kept) {
                    log::warn!("could not keep {}: {e}", path.display());
                }
            }
        }
        Ok(closed?)
    }

    /// Writes the open project to its file.
    fn write(session: &mut Session, project: &Project, fail: bool) -> Result<(), StorageError> {
        if fail {
            return Err(std::io::Error::other("the file cannot be written").into());
        }
        session.save(project)
    }

    fn writes_fail(&self) -> bool {
        #[cfg(test)]
        return self.fail_writes;
        #[cfg(not(test))]
        false
    }

    fn in_untitled_dir(&self, path: &Path) -> bool {
        self.untitled_dir
            .as_deref()
            .is_some_and(|dir| path.parent() == Some(dir))
    }

    /// Starts a temporary file for a new project, if untitled projects are
    /// kept on disk. Failing that, the project still works, unprotected.
    fn start_untitled(&mut self) {
        let (Some(dir), Some(document)) = (&self.untitled_dir, &self.document) else {
            return;
        };
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        let path = dir.join(format!(
            "untitled-{stamp}-{}.{}",
            std::process::id(),
            novo_storage::PROJECT_EXTENSION
        ));
        let created = std::fs::create_dir_all(dir)
            .map_err(StorageError::from)
            .and_then(|()| Session::create(&path, document.project()));
        match created {
            Ok(session) => {
                self.session = Some(session);
                self.untitled = Some(path);
            }
            Err(e) => log::warn!("unsaved new projects are not protected from crashes: {e}"),
        }
    }
}

/// Whether two paths name the same file: equal after canonicalising, which
/// settles spelling and case on Windows. Falls back to a literal compare
/// when either cannot be resolved.
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn remove_file_if_exists(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("could not delete {}: {e}", path.display()),
    }
}

impl ProjectBackend for StorageBackend {
    fn new_project(&mut self, name: &str) -> Result<(), BackendError> {
        let document = new_document(name)?;
        self.close_session()?;
        self.document = Some(document);
        self.start_untitled();
        Ok(())
    }

    fn new_project_from(&mut self, project: Project) -> Result<(), BackendError> {
        self.close_session()?;
        self.document = Some(Document::new(healed(project)));
        self.start_untitled();
        Ok(())
    }

    fn adopt_document(&mut self, document: Document) -> Result<(), BackendError> {
        self.close_session()?;
        self.document = Some(document);
        self.start_untitled();
        Ok(())
    }

    fn open(&mut self, path: &Path) -> Result<OpenReport, BackendError> {
        let opened = Session::open_in(path, self.recovery_dir_for(path))?;
        self.close_session()?;
        self.document = Some(Document::new(healed(opened.project)));
        self.session = Some(opened.session);
        self.recovery = opened.recovered;
        if self.in_untitled_dir(path) {
            self.untitled = Some(path.to_owned());
            self.keep = true;
        }
        Ok(OpenReport {
            set_aside: opened.set_aside.map(|s| s.path),
        })
    }

    fn open_read_only(&mut self, path: &Path) -> Result<OpenReport, BackendError> {
        // The file this window holds open is released first: opening your own file read-only
        // is not "open in another window" (walk 2, F12-2).
        let own = self
            .session
            .as_ref()
            .is_some_and(|s| same_file(s.path(), path));
        if own {
            self.close_session()?;
        }
        let kept = novo_storage::ProjectFile::read_to_memory(path)?;
        let project = kept.load()?;
        if !own {
            self.close_session()?;
        }
        self.document = Some(Document::new(healed(project)));
        self.read_only = Some(path.to_owned());
        self.read_only_kept = Some(kept);
        Ok(OpenReport::default())
    }

    fn is_read_only(&self) -> bool {
        self.read_only.is_some()
    }

    fn save(&mut self, path: &Path) -> Result<(), BackendError> {
        if self
            .read_only
            .as_deref()
            .is_some_and(|ro| same_file(ro, path))
        {
            return Err(BackendError::ReadOnly);
        }
        let recovery_dir = self.recovery_dir_for(path).map(Path::to_owned);
        let Some(document) = self.document.as_mut() else {
            return Ok(());
        };
        match self.session.as_mut() {
            Some(session) if session.path() == path => session.save(document.project())?,
            Some(session) => {
                session.save_as(path, document.project())?;
                session.set_recovery_dir(recovery_dir.as_deref());
            }
            None => {
                let dir = recovery_dir.as_deref();
                self.session = Some(match &self.read_only_kept {
                    Some(kept) => Session::create_keeping(path, document.project(), kept, dir)?,
                    None => Session::create_in(path, document.project(), dir)?,
                });
            }
        }
        document.mark_saved();
        self.restored_unsaved = false;
        self.read_only = None;
        self.read_only_kept = None;
        self.read_only_changed = false;
        if let Some(temp) = self.untitled.take() {
            remove_file_if_exists(&temp);
        }
        self.keep = false;
        self.back_up_saved(path);
        Ok(())
    }

    fn backup_problem(&self) -> Option<String> {
        self.backup_problem.clone()
    }

    fn backups(&self) -> Vec<novo_storage::Backup> {
        // A read-only file has no session, but its backups are there all the same.
        self.session
            .as_ref()
            .map(Session::path)
            .or(self.read_only.as_deref())
            .map(|path| self.backups_of(path))
            .unwrap_or_default()
    }

    fn backups_of(&self, path: &Path) -> Vec<novo_storage::Backup> {
        self.backup_dir_of(path)
            .map(|dir| novo_storage::list_backups(&dir))
            .unwrap_or_default()
    }

    fn close(&mut self) -> Result<(), BackendError> {
        self.close_session()?;
        self.document = None;
        Ok(())
    }

    fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    fn document_mut(&mut self) -> Option<&mut Document> {
        self.document.as_mut()
    }

    fn revision_snapshot(&self, revision: novo_core::RevisionId) -> Option<Project> {
        match &self.read_only_kept {
            Some(kept) => kept.snapshot(revision),
            None => self.session.as_ref()?.snapshot(revision),
        }
        .ok()
        .flatten()
    }

    fn commissioning_json(&self) -> Option<String> {
        self.sidecar_json(COMMISSIONING_KEY)
    }

    fn set_commissioning_json(&mut self, json: &str) {
        if let Err(e) = self.put_sidecar_json(COMMISSIONING_KEY, json) {
            log::warn!("could not keep the commissioning data: {e}");
        }
    }

    fn review_notes_json(&self) -> Option<String> {
        self.sidecar_json(novo_revisions::NOTES_SIDECAR_KEY)
    }

    fn set_review_notes_json(&mut self, json: &str) {
        if let Err(e) = self.put_sidecar_json(novo_revisions::NOTES_SIDECAR_KEY, json) {
            log::warn!("could not keep the review notes: {e}");
        }
    }

    fn heat_summary_json(&self) -> Option<String> {
        self.sidecar_json(HEAT_SUMMARY_KEY)
    }

    fn set_heat_summary_json(&mut self, json: &str) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        match session.put_sidecar(HEAT_SUMMARY_KEY, json) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("could not keep the heat summary: {e}");
                false
            }
        }
    }

    fn issue_revision(
        &mut self,
        index: Option<String>,
        date: &str,
        author: &str,
        description: &str,
    ) -> Result<novo_revisions::Issued, BackendError> {
        self.issue_revision_noted(index, date, author, description, "")
    }

    fn issue_revision_noted(
        &mut self,
        index: Option<String>,
        date: &str,
        author: &str,
        description: &str,
        note: &str,
    ) -> Result<novo_revisions::Issued, BackendError> {
        self.issue_revision_locking(index, date, author, description, note, false)
    }

    fn issue_revision_locking(
        &mut self,
        index: Option<String>,
        date: &str,
        author: &str,
        description: &str,
        note: &str,
        lock: bool,
    ) -> Result<novo_revisions::Issued, BackendError> {
        let (Some(session), Some(document)) = (self.session.as_mut(), self.document.as_mut())
        else {
            return Err(BackendError::Unavailable("Issuing revisions"));
        };
        let index = match index {
            Some(index) => index,
            None => crate::app::index_rule(document.project())
                .next(document.project())
                .ok_or(novo_revisions::IssueError::NoIndex)?,
        };
        let issue = if lock {
            novo_revisions::issue_revision_locked
        } else {
            novo_revisions::issue_revision_noted
        };
        Ok(issue(
            document,
            session,
            index,
            date,
            author,
            description,
            note,
        )?)
    }

    fn record(&mut self, changes: &ChangeSet) {
        if let Some(session) = &mut self.session {
            session.record(changes);
        }
    }

    fn is_dirty(&self) -> bool {
        self.read_only_changed
            || self.read_only.is_none()
                && (self.restored_unsaved || self.document().is_some_and(|d| d.is_dirty()))
    }

    fn recovery_offer(&self) -> Option<RecoveryOffer> {
        self.recovery.as_ref().map(|r| RecoveryOffer {
            autosaved_at: r.autosaved_at,
        })
    }

    fn resolve_recovery(&mut self, restore: bool) -> Result<(), BackendError> {
        let (Some(recovered), Some(session)) = (self.recovery.take(), self.session.as_mut()) else {
            return Ok(());
        };
        if restore {
            session.accept_recovery();
            self.document = Some(Document::new(healed(recovered.project)));
            self.restored_unsaved = true;
        } else if self.untitled.is_some() {
            // An untitled project is nothing without its unsaved work.
            session.discard_recovery()?;
            self.close()?;
        } else {
            session.discard_recovery()?;
        }
        Ok(())
    }

    fn discard_unsaved(&mut self) {
        self.read_only_changed = false;
        if let Some(document) = self.document.as_mut() {
            document.mark_saved();
        }
        self.restored_unsaved = false;
        self.keep = false;
    }

    fn set_autosave_interval(&mut self, interval: Duration) {
        self.autosave_interval = Some(interval);
        if let Some(session) = self.session.as_mut() {
            session.set_autosave_interval(interval);
        }
    }

    fn tick(&mut self) -> Result<Option<Duration>, BackendError> {
        let (Some(session), Some(document)) = (self.session.as_mut(), self.document.as_ref())
        else {
            return Ok(None);
        };
        if let Some(interval) = self.autosave_interval {
            session.set_autosave_interval(interval);
        }
        // The project file is not touched: only the recovery file is kept
        // current, so a crash loses little and Save stays the one way the
        // file changes.
        session.autosave_if_due(document.project())?;
        Ok(Some(session.autosave_wait()))
    }

    fn file(&self) -> Option<PathBuf> {
        self.read_only
            .clone()
            .or_else(|| self.session.as_ref().map(|s| s.path().to_owned()))
    }

    fn is_untitled(&self) -> bool {
        self.document.is_some()
            && self.read_only.is_none()
            && (self.session.is_none() || self.untitled.is_some())
    }

    fn unsaved_projects(&self) -> Vec<(PathBuf, SystemTime)> {
        let Some(entries) = self
            .untitled_dir
            .as_ref()
            .and_then(|d| std::fs::read_dir(d).ok())
        else {
            return Vec::new();
        };
        let mut kept: Vec<(PathBuf, SystemTime)> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(novo_storage::is_project_extension)
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with(KEPT))
                    && self.untitled.as_deref() != Some(p.as_path())
            })
            .map(|p| {
                let modified = p
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                (p, modified)
            })
            .collect();
        kept.sort_by_key(|(_, modified)| std::cmp::Reverse(*modified));
        kept
    }

    fn shelve_untitled(&mut self) {
        let Some(dir) = self.untitled_dir.clone() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        for path in entries.filter_map(Result::ok).map(|e| e.path()) {
            let named_ok = path
                .extension()
                .is_some_and(novo_storage::is_project_extension)
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with(KEPT));
            if !named_ok || self.untitled.as_deref() == Some(path.as_path()) {
                continue;
            }
            // Locked: another window is using it.
            let Ok(mut opened) = Session::open(&path) else {
                continue;
            };
            let Some(recovered) = opened.recovered.take() else {
                if let Err(e) = opened.session.close() {
                    log::warn!("could not close {}: {e}", path.display());
                }
                remove_file_if_exists(&path);
                continue;
            };
            opened.session.accept_recovery();
            let label = kept_slug(&recovered.project.info().name);
            let saved = opened.session.save(&recovered.project);
            if let Err(e) = saved.and(opened.session.close()) {
                log::warn!("could not shelve {}: {e}", path.display());
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("x");
            let sep = if label.is_empty() { "" } else { KEPT_SEP };
            let kept = path.with_file_name(format!("{KEPT}{label}{sep}{name}"));
            if let Err(e) = std::fs::rename(&path, &kept) {
                log::warn!("could not keep {}: {e}", path.display());
            }
        }
    }

    fn restore_untitled(&mut self) -> Result<bool, BackendError> {
        let Some(dir) = self.untitled_dir.clone() else {
            return Ok(false);
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Ok(false);
        };
        let mut leftovers: Vec<(SystemTime, PathBuf)> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(novo_storage::is_project_extension)
            })
            .map(|p| {
                let modified = p
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                (modified, p)
            })
            .collect();
        // Newest first; older ones are offered on later starts.
        leftovers.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        for (_, path) in leftovers {
            let opened = match Session::open(&path) {
                Ok(opened) => opened,
                // Another window is using it.
                Err(StorageError::Locked(_)) => continue,
                Err(e) => {
                    log::warn!("leaving unreadable {}: {e}", path.display());
                    continue;
                }
            };
            let kept = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(KEPT));
            if opened.recovered.is_none() && kept {
                // Closed with work in it: offered in the unsaved list.
                if let Err(e) = opened.session.close() {
                    log::warn!("could not close {}: {e}", path.display());
                }
                continue;
            }
            if opened.recovered.is_none() {
                // Nothing was autosaved before the crash: nothing to offer.
                if let Some(aside) = &opened.set_aside {
                    log::warn!(
                        "unreadable unsaved work from an untitled project kept at {}",
                        aside.path.display()
                    );
                }
                if let Err(e) = opened.session.close() {
                    log::warn!("could not close {}: {e}", path.display());
                }
                remove_file_if_exists(&path);
                continue;
            }
            self.close_session()?;
            self.document = Some(Document::new(healed(opened.project)));
            self.session = Some(opened.session);
            self.recovery = opened.recovered;
            self.untitled = Some(path);
            self.keep = kept;
            return Ok(true);
        }
        Ok(false)
    }
}

impl Drop for StorageBackend {
    /// Closing cleanly deletes the recovery file; only a crash leaves it.
    fn drop(&mut self) {
        if let Err(e) = self.close_session() {
            log::warn!("could not close the project cleanly: {e}");
        }
    }
}

/// The sidecar document the commissioning data is kept under.
const COMMISSIONING_KEY: &str = "commissioning";
const HEAT_SUMMARY_KEY: &str = "heat_summary";

/// Keeps projects in memory and cannot read or write files.
#[derive(Default)]
pub struct MemoryBackend {
    document: Option<Document>,
    commissioning: Option<String>,
    review_notes: Option<String>,
    heat_summary: Option<String>,
}

impl ProjectBackend for MemoryBackend {
    fn heat_summary_json(&self) -> Option<String> {
        self.heat_summary.clone()
    }

    fn set_heat_summary_json(&mut self, json: &str) -> bool {
        self.heat_summary = Some(json.to_owned());
        true
    }

    fn commissioning_json(&self) -> Option<String> {
        self.commissioning.clone()
    }

    fn set_commissioning_json(&mut self, json: &str) {
        self.commissioning = Some(json.to_owned());
    }

    fn review_notes_json(&self) -> Option<String> {
        self.review_notes.clone()
    }

    fn set_review_notes_json(&mut self, json: &str) {
        self.review_notes = Some(json.to_owned());
    }

    fn new_project(&mut self, name: &str) -> Result<(), BackendError> {
        self.document = Some(new_document(name)?);
        Ok(())
    }

    fn new_project_from(&mut self, project: Project) -> Result<(), BackendError> {
        self.document = Some(Document::new(healed(project)));
        Ok(())
    }

    fn open(&mut self, _path: &Path) -> Result<OpenReport, BackendError> {
        Err(BackendError::Unavailable("Opening project files"))
    }

    fn save(&mut self, _path: &Path) -> Result<(), BackendError> {
        Err(BackendError::Unavailable("Saving project files"))
    }

    fn close(&mut self) -> Result<(), BackendError> {
        self.document = None;
        Ok(())
    }

    fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    fn document_mut(&mut self) -> Option<&mut Document> {
        self.document.as_mut()
    }
}

/// A loaded project with open wire ends that lie on a pin or junction
/// linked to it (a project from an older file, a lesson start or a script
/// can have such coincidences). Never fails: a project that cannot be
/// healed is returned as it was.
pub fn healed(project: Project) -> Project {
    let mut copy = project.clone();
    match novo_editor::edit::heal_project(&mut copy) {
        Ok(_) => copy,
        Err(e) => {
            log::warn!("could not join coincident wire ends: {e}");
            project
        }
    }
}

/// A fresh project with one empty page, saved and with no undo history.
pub fn new_document(name: &str) -> Result<Document, ModelError> {
    let mut project = Project::new(name);
    project.transact("New project", |tx| tx.add_page("1"))?;
    Ok(Document::new(healed(project)))
}

/// The project panel's labels in display order: each page, and each sheet
/// of a generated page (see [`page_rows`]).
///
/// Page numbers count within a cabinet or group, so two pages can both be
/// "1": this flat list then says where each one is (the tree shows it by
/// nesting).
pub fn page_labels(document: &Document) -> Vec<(PageId, String)> {
    let project = document.project();
    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for p in project.pages() {
        *seen.entry(p.name.as_str()).or_default() += 1;
    }
    page_rows(project, &mut novo_reports::LiveReports::standard())
        .into_iter()
        .map(|row| {
            let mut label = row.label;
            if let Some(p) = project.page(row.page) {
                let place = p.structure.to_string();
                if row.sheet == 0
                    && !place.is_empty()
                    && seen.get(p.name.as_str()).is_some_and(|n| *n > 1)
                {
                    label.push_str(&format!(" · {place}"));
                }
            }
            (row.page, label)
        })
        .collect()
}

/// One row of the project panel: a page, or one sheet of a generated page
/// whose report needs several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRow {
    pub page: PageId,
    /// The sheet of a generated page (0 for the first, and for any other
    /// page).
    pub sheet: usize,
    pub label: String,
}

/// The project panel's rows in page order. A generated page lists each of
/// its sheets by name and what it shows (`20a  Terminal diagram · -X1`,
/// DESIGN.md §8), so any sheet can be opened from the panel.
pub fn page_rows(project: &Project, reports: &mut novo_reports::LiveReports) -> Vec<PageRow> {
    page_rows_reusing(project, reports, None).0
}

/// Like [`page_rows`]. With `previous` (the rows of the project a moment
/// ago) a generated page whose report is out of date keeps its old rows
/// instead of waiting for the report: at a thousand pages the contents list
/// takes over a second to build, and every edit made it stale. The flag says
/// whether any old rows were kept.
pub fn page_rows_reusing(
    project: &Project,
    reports: &mut novo_reports::LiveReports,
    previous: Option<&[PageRow]>,
) -> (Vec<PageRow>, bool) {
    let mut rows = Vec::new();
    let mut kept = false;
    for p in project.pages_in_order() {
        if let Some(previous) = previous
            && let novo_core::PageKind::Generated { generator } = &p.kind
            && !reports.is_current(project, generator)
        {
            let old: Vec<&PageRow> = previous.iter().filter(|r| r.page == p.id).collect();
            if !old.is_empty() {
                rows.extend(old.into_iter().cloned());
                kept = true;
                continue;
            }
        }
        let sheets = reports.sheets_of_page(project, p.id);
        if sheets.is_empty() {
            let label = if p.title.is_empty() {
                p.name.clone()
            } else {
                format!("{} {}", p.name, p.title)
            };
            rows.push(PageRow {
                page: p.id,
                sheet: 0,
                label,
            });
            continue;
        }
        let output = reports.get(project, &sheets[0].report);
        for (i, sheet) in sheets.iter().enumerate() {
            let (title, shows) = output
                .map(|o| (o.title.as_str(), sheet.sheet.shows(o)))
                .unwrap_or_default();
            let mut label = format!("{}  {title}", sheet.name);
            if !shows.is_empty() {
                label.push_str(" · ");
                label.push_str(&shows);
            }
            rows.push(PageRow {
                page: p.id,
                sheet: i,
                label,
            });
        }
    }
    (rows, kept)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use novo_storage::autosave_path;

    fn edit(backend: &mut impl ProjectBackend, page: &str) {
        let doc = backend.document_mut().unwrap();
        let (_, changes) = doc.transact("Add page", |tx| tx.add_page(page)).unwrap();
        backend.record(&changes);
    }

    fn page_names(backend: &impl ProjectBackend) -> Vec<String> {
        let doc = backend.document().unwrap();
        doc.project()
            .pages_in_order()
            .into_iter()
            .map(|p| p.name.clone())
            .collect()
    }

    #[test]
    fn new_document_has_one_page_and_is_clean() {
        let doc = new_document("Plant").unwrap();
        assert_eq!(doc.project().info().name, "Plant");
        assert_eq!(page_labels(&doc).len(), 1);
        assert!(!doc.is_dirty());
        assert!(!doc.can_undo());
    }

    #[test]
    fn save_reopen_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");

        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        edit(&mut backend, "2");
        assert!(backend.is_dirty());
        backend.save(&path).unwrap();
        assert!(!backend.is_dirty());

        // Later edits go through the session's incremental save.
        edit(&mut backend, "3");
        backend.save(&path).unwrap();
        backend.close().unwrap();

        let mut reopened = StorageBackend::default();
        let report = reopened.open(&path).unwrap();
        assert!(report.set_aside.is_none());
        assert!(reopened.recovery_offer().is_none());
        assert_eq!(page_names(&reopened), vec!["1", "2", "3"]);
        assert_eq!(reopened.document().unwrap().project().info().name, "Plant");
    }

    #[test]
    fn save_as_moves_to_the_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("a.novo");
        let second = dir.path().join("b.novo");

        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&first).unwrap();
        edit(&mut backend, "2");
        backend.save(&second).unwrap();
        backend.close().unwrap();

        let mut a = StorageBackend::default();
        a.open(&first).unwrap();
        assert_eq!(page_names(&a), vec!["1"]);
        let mut b = StorageBackend::default();
        b.open(&second).unwrap();
        assert_eq!(page_names(&b), vec!["1", "2"]);
    }

    /// Leaves `path` with a saved project of pages 1 and 2 plus an autosave
    /// holding page 3, as a crash after autosaving would.
    pub(crate) fn crash_after_autosave(path: &Path) {
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        edit(&mut backend, "2");
        backend.save(path).unwrap();
        edit(&mut backend, "3");
        let session = backend.session.as_mut().unwrap();
        session
            .autosave(backend.document.as_ref().unwrap().project())
            .unwrap();
        // A crash: the session goes away without close(), so the recovery
        // file stays.
        drop(backend.session.take());
    }

    #[test]
    fn recovery_files_go_to_the_recovery_folder_not_beside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let recovery = dir.path().join("appdata").join("recovery");
        let path = dir.path().join("plant.novo");

        // A new project is saved, then edited and autosaved, then crashes.
        let mut backend = StorageBackend::default().with_recovery_dir(&recovery);
        backend.new_project("Plant").unwrap();
        edit(&mut backend, "2");
        backend.save(&path).unwrap();
        edit(&mut backend, "3");
        let session = backend.session.as_mut().unwrap();
        session
            .autosave(backend.document.as_ref().unwrap().project())
            .unwrap();
        let file = session.recovery_path();
        assert_eq!(file.parent(), Some(recovery.as_path()));
        assert!(file.exists());
        assert!(!autosave_path(&path).exists(), "nothing beside the file");
        drop(backend.session.take());

        // The next start offers the work back; the saved file is untouched.
        let mut next = StorageBackend::default().with_recovery_dir(&recovery);
        next.open(&path).unwrap();
        assert!(next.recovery_offer().is_some());
        assert_eq!(page_names(&next), vec!["1", "2"]);
        next.resolve_recovery(true).unwrap();
        assert_eq!(page_names(&next), vec!["1", "2", "3"]);
        next.save(&path).unwrap();
        next.close().unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn the_chosen_autosave_interval_applies_to_projects_opened_later_and_recovery_still_works() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut backend = StorageBackend::default();
        backend.set_autosave_interval(Duration::from_secs(10));
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        assert_eq!(
            backend.tick().unwrap(),
            Some(Duration::from_secs(10)),
            "the next wake-up follows the chosen interval"
        );
        backend.set_autosave_interval(Duration::from_secs(120));
        assert_eq!(backend.tick().unwrap(), Some(Duration::from_secs(120)));
        // The interval does not change what recovery keeps.
        crash_after_autosave(&dir.path().join("other.novo"));
        assert!(autosave_path(dir.path().join("other.novo")).exists());
    }

    #[test]
    fn recovery_can_be_restored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        crash_after_autosave(&path);
        assert!(autosave_path(&path).exists());

        let mut backend = StorageBackend::default();
        backend.open(&path).unwrap();
        assert!(backend.recovery_offer().is_some());
        assert_eq!(page_names(&backend), vec!["1", "2"]);

        backend.resolve_recovery(true).unwrap();
        assert!(backend.recovery_offer().is_none());
        assert_eq!(page_names(&backend), vec!["1", "2", "3"]);
        assert!(backend.is_dirty(), "restored work is not in the file yet");

        backend.save(&path).unwrap();
        assert!(!backend.is_dirty());
        backend.close().unwrap();
        assert!(!autosave_path(&path).exists());

        let mut reopened = StorageBackend::default();
        reopened.open(&path).unwrap();
        assert_eq!(page_names(&reopened), vec!["1", "2", "3"]);
    }

    #[test]
    fn recovery_can_be_discarded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        crash_after_autosave(&path);

        let mut backend = StorageBackend::default();
        backend.open(&path).unwrap();
        backend.resolve_recovery(false).unwrap();
        assert_eq!(page_names(&backend), vec!["1", "2"]);
        assert!(!backend.is_dirty());
        assert!(!autosave_path(&path).exists());
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|d| {
                d.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn a_new_project_is_kept_on_disk_until_saved() {
        let dir = tempfile::tempdir().unwrap();
        let untitled = dir.path().join("untitled");
        let path = dir.path().join("plant.novo");

        let mut backend = StorageBackend::with_untitled_dir(&untitled);
        backend.new_project("Plant").unwrap();
        assert_eq!(files_in(&untitled).len(), 1);
        edit(&mut backend, "2");
        backend.save(&path).unwrap();
        assert!(files_in(&untitled).is_empty(), "{:?}", files_in(&untitled));
        backend.close().unwrap();

        let mut reopened = StorageBackend::default();
        reopened.open(&path).unwrap();
        assert_eq!(page_names(&reopened), vec!["1", "2"]);
    }

    #[test]
    fn closing_an_untouched_new_project_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let mut backend = StorageBackend::with_untitled_dir(dir.path());
        backend.new_project("Plant").unwrap();
        backend.close().unwrap();
        assert!(files_in(dir.path()).is_empty());
        assert!(backend.unsaved_projects().is_empty());
    }

    #[test]
    fn closing_a_new_project_with_work_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut backend = StorageBackend::with_untitled_dir(dir.path());
        backend.new_project("Plant").unwrap();
        edit(&mut backend, "2");
        backend.close().unwrap();
        assert!(!backend.restore_untitled().unwrap(), "not a crash");
        let kept = backend.unsaved_projects();
        assert_eq!(kept.len(), 1, "{:?}", files_in(dir.path()));
        assert_eq!(kept_label(&kept[0].0), "Plant", "listed by project name");

        backend.open(&kept[0].0).unwrap();
        assert!(backend.is_untitled());
        assert_eq!(page_names(&backend), vec!["1", "2"]);
        assert!(
            backend.unsaved_projects().is_empty(),
            "the open one is not listed"
        );
        backend.close().unwrap();
        assert_eq!(backend.unsaved_projects().len(), 1, "kept again");

        backend.open(&kept[0].0).unwrap();
        let saved = tempfile::tempdir().unwrap();
        backend.save(&saved.path().join("plant.novo")).unwrap();
        assert!(!backend.is_untitled());
        backend.close().unwrap();
        assert!(
            files_in(dir.path()).is_empty(),
            "{:?}",
            files_in(dir.path())
        );
    }

    #[test]
    fn a_saved_project_file_changes_only_at_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        backend
            .session
            .as_mut()
            .unwrap()
            .set_autosave_interval(Duration::ZERO);
        let before = std::fs::read(&path).unwrap();

        edit(&mut backend, "2");
        assert!(backend.is_dirty());
        backend.tick().unwrap();
        assert!(backend.is_dirty(), "a recovery copy is not a save");
        assert_eq!(std::fs::read(&path).unwrap(), before);

        backend.save(&path).unwrap();
        assert!(!backend.is_dirty());
        backend.close().unwrap();
        let mut reopened = StorageBackend::default();
        reopened.open(&path).unwrap();
        assert!(reopened.recovery_offer().is_none());
        assert_eq!(page_names(&reopened), vec!["1", "2"]);
    }

    #[test]
    fn dont_save_leaves_the_file_as_saved_and_keeps_no_recovery_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        backend
            .session
            .as_mut()
            .unwrap()
            .set_autosave_interval(Duration::ZERO);
        edit(&mut backend, "2");
        backend.tick().unwrap();
        assert!(autosave_path(&path).exists());

        backend.discard_unsaved();
        assert!(!backend.is_dirty());
        backend.close().unwrap();
        assert!(!autosave_path(&path).exists());
        let mut reopened = StorageBackend::default();
        reopened.open(&path).unwrap();
        assert!(reopened.recovery_offer().is_none());
        assert_eq!(page_names(&reopened), vec!["1"]);
    }

    #[test]
    fn closing_with_unanswered_changes_keeps_them_in_the_recovery_file_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        let before = std::fs::read(&path).unwrap();
        edit(&mut backend, "2");
        backend.close().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);

        let mut reopened = StorageBackend::default();
        reopened.open(&path).unwrap();
        assert!(reopened.recovery_offer().is_some());
        assert_eq!(page_names(&reopened), vec!["1"]);
        reopened.resolve_recovery(true).unwrap();
        assert_eq!(page_names(&reopened), vec!["1", "2"]);
        assert!(reopened.is_dirty(), "restored work still needs a save");
    }

    #[test]
    fn a_read_only_project_is_never_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        backend.close().unwrap();
        let before = std::fs::read(&path).unwrap();

        let mut ro = StorageBackend::default();
        ro.open_read_only(&path).unwrap();
        assert!(ro.is_read_only());
        assert_eq!(ro.file().as_deref(), Some(path.as_path()));
        assert!(!ro.is_untitled());
        assert_eq!(page_names(&ro), vec!["1"]);

        edit(&mut ro, "2");
        assert!(!ro.is_dirty(), "a read-only project is never unsaved");
        assert_eq!(ro.tick().unwrap(), None, "no autosave");
        assert!(matches!(ro.save(&path), Err(BackendError::ReadOnly)));
        ro.close().unwrap();
        assert!(!ro.is_read_only());
        assert_eq!(std::fs::read(&path).unwrap(), before, "file untouched");
        assert!(files_in(dir.path()).iter().all(|f| f == "plant.novo"));
    }

    #[test]
    fn saving_over_a_read_only_file_is_refused_by_another_spelling() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        backend.close().unwrap();
        let mut ro = StorageBackend::default();
        ro.open_read_only(&path).unwrap();
        let other = dir.path().join(".").join("plant.novo");
        assert!(matches!(ro.save(&other), Err(BackendError::ReadOnly)));
    }

    #[test]
    fn save_as_from_read_only_keeps_issued_revisions_and_notes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let copy = dir.path().join("copy.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        let issued = backend
            .issue_revision(Some("A".to_owned()), "2026-10-15", "AB", "First")
            .unwrap();
        backend.set_review_notes_json("notes");
        backend.set_commissioning_json("checks");
        assert!(backend.set_heat_summary_json("heat"));
        backend.save(&path).unwrap();
        let revision = backend.document().unwrap().project();
        let revision = revision.latest_revision().unwrap().id;
        drop(issued);
        backend.close().unwrap();

        let mut ro = StorageBackend::default();
        ro.open_read_only(&path).unwrap();
        assert!(ro.revision_snapshot(revision).is_some());
        // Writing what is already there is no change; a new note is.
        ro.set_review_notes_json("notes");
        assert!(!ro.is_dirty());
        ro.set_review_notes_json("more notes");
        assert!(ro.is_dirty(), "closing has to ask");
        ro.set_review_notes_json("notes");
        ro.save(&copy).unwrap();
        assert!(!ro.is_dirty());
        ro.close().unwrap();

        let mut reopened = StorageBackend::default();
        reopened.open(&copy).unwrap();
        assert!(reopened.revision_snapshot(revision).is_some());
        assert_eq!(reopened.review_notes_json().as_deref(), Some("notes"));
        assert_eq!(reopened.commissioning_json().as_deref(), Some("checks"));
        assert_eq!(reopened.heat_summary_json().as_deref(), Some("heat"));
    }

    #[test]
    fn save_as_from_read_only_makes_a_writable_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let copy = dir.path().join("copy.novo");
        let mut backend = StorageBackend::default();
        backend.new_project("Plant").unwrap();
        backend.save(&path).unwrap();
        backend.close().unwrap();

        let mut ro = StorageBackend::default();
        ro.open_read_only(&path).unwrap();
        edit(&mut ro, "2");
        ro.save(&copy).unwrap();
        assert!(!ro.is_read_only());
        ro.close().unwrap();

        let mut reopened = StorageBackend::default();
        reopened.open(&copy).unwrap();
        assert_eq!(page_names(&reopened), vec!["1", "2"]);
        let mut original = StorageBackend::default();
        original.open(&path).unwrap();
        assert_eq!(page_names(&original), vec!["1"]);
    }

    #[test]
    fn a_file_open_elsewhere_still_reads_or_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut ro = StorageBackend::default();
        let err = ro
            .open_read_only(&dir.path().join("missing.novo"))
            .unwrap_err();
        assert!(matches!(err, BackendError::Storage(_)), "{err:?}");
        assert!(!ro.is_read_only());
    }

    /// An untitled project with page 2 autosaved, then a crash.
    pub(crate) fn crash_untitled(dir: &Path) {
        let mut backend = StorageBackend::with_untitled_dir(dir);
        backend.new_project("Plant").unwrap();
        edit(&mut backend, "2");
        let session = backend.session.as_mut().unwrap();
        session
            .autosave(backend.document.as_ref().unwrap().project())
            .unwrap();
        drop(backend.session.take());
        backend.untitled = None;
    }

    #[test]
    fn an_untitled_project_survives_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        crash_untitled(dir.path());

        let mut backend = StorageBackend::with_untitled_dir(dir.path());
        assert!(backend.restore_untitled().unwrap());
        assert!(backend.recovery_offer().is_some());
        backend.resolve_recovery(true).unwrap();
        assert_eq!(page_names(&backend), vec!["1", "2"]);
        assert!(backend.is_dirty());

        let saved = tempfile::tempdir().unwrap();
        backend.save(&saved.path().join("plant.novo")).unwrap();
        backend.close().unwrap();
        assert!(
            files_in(dir.path()).is_empty(),
            "{:?}",
            files_in(dir.path())
        );
    }

    #[test]
    fn discarding_a_crashed_untitled_project_deletes_it() {
        let dir = tempfile::tempdir().unwrap();
        crash_untitled(dir.path());

        let mut backend = StorageBackend::with_untitled_dir(dir.path());
        assert!(backend.restore_untitled().unwrap());
        backend.resolve_recovery(false).unwrap();
        assert!(backend.document().is_none());
        assert!(
            files_in(dir.path()).is_empty(),
            "{:?}",
            files_in(dir.path())
        );
        assert!(!backend.restore_untitled().unwrap());
    }

    #[test]
    fn quitting_before_answering_keeps_a_crashed_untitled_project() {
        let dir = tempfile::tempdir().unwrap();
        crash_untitled(dir.path());
        let mut backend = StorageBackend::with_untitled_dir(dir.path());
        assert!(backend.restore_untitled().unwrap());
        backend.close().unwrap();
        assert_eq!(
            files_in(dir.path())
                .iter()
                .filter(|f| f.ends_with(".kopercad"))
                .count(),
            1,
            "{:?}",
            files_in(dir.path())
        );
    }

    #[test]
    fn an_untitled_project_open_in_another_window_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = StorageBackend::with_untitled_dir(dir.path());
        first.new_project("Plant").unwrap();
        let mut second = StorageBackend::with_untitled_dir(dir.path());
        assert!(!second.restore_untitled().unwrap());
        assert_eq!(files_in(dir.path()).len(), 1);
    }

    #[test]
    fn a_second_window_cannot_open_the_same_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plant.novo");
        let mut first = StorageBackend::default();
        first.new_project("Plant").unwrap();
        first.save(&path).unwrap();

        let mut second = StorageBackend::default();
        let err = second.open(&path).unwrap_err();
        assert!(
            matches!(err, BackendError::Storage(StorageError::Locked(_))),
            "{err}"
        );
    }
}
