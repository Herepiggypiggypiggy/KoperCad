//! Errors returned when opening, loading or saving a project file.

use std::path::PathBuf;

use novo_core::ModelError;
use thiserror::Error;

/// Why a project file could not be opened, read or written.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Another window or program has the file open.
    #[error("{} is already open in another window or program", .0.display())]
    Locked(PathBuf),
    /// The file is not a KoperCAD project (or not SQLite at all).
    #[error("{} is not a KoperCAD project file", .0.display())]
    NotAProject(PathBuf),
    /// The path is a folder: a project is one file (INS-148).
    #[error("{} is a folder, not a KoperCAD project file. Pick the project file itself (.kopercad)", .0.display())]
    IsAFolder(PathBuf),
    /// The file was written by a newer KoperCAD that changed the format.
    #[error(
        "{} was saved by a newer version of KoperCAD (file format {found}, this version reads up to {supported})",
        path.display()
    )]
    NewerFormat {
        path: PathBuf,
        found: u32,
        supported: u32,
    },
    /// The file or its folder cannot be written, so it cannot be opened for
    /// editing; it can still be read.
    #[error(
        "{} is read-only (the file or its folder is write-protected). Open it read-only, or open it and use Save as to keep changes in a copy",
        .0.display()
    )]
    ReadOnly(PathBuf),
    /// A save did not finish (the program was stopped in the middle) and left
    /// its journal beside the file. A read-only reader cannot roll it back;
    /// opening the file for editing once does, and loses nothing.
    #[error(
        "{} was left by a save that did not finish ({} is beside it). Open it once in KoperCAD, not read-only, to recover it; nothing is lost",
        .0.display(),
        journal_name(.0)
    )]
    NeedsRecovery(PathBuf),
    /// A save was refused before anything was written; `why` says in plain
    /// words what is wrong with the place the person chose. The project and
    /// any earlier file are untouched.
    #[error("{} cannot be saved: {why}", path.display())]
    CannotSave { path: PathBuf, why: &'static str },
    /// The name is one Windows reserves for a device (CON, NUL, COM1 ...).
    #[error(
        "{} uses a name Windows reserves for devices (CON, PRN, AUX, NUL, COM1 to COM9, LPT1 to LPT9). Pick another name",
        .0.display()
    )]
    ReservedName(PathBuf),
    /// The file holds a kind of object this version does not know, so it was
    /// saved by a newer KoperCAD that added one without a schema change.
    #[error(
        "{} holds a kind of object this version of KoperCAD does not know ({kind}); it was probably saved by a newer version",
        path.display()
    )]
    UnknownRecord { path: PathBuf, kind: String },
    /// The file is damaged or holds data the model refuses.
    #[error("{} is damaged: {reason}", path.display())]
    Corrupt { path: PathBuf, reason: String },
    /// The stored objects broke a model integrity rule while loading.
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// The plain reason for a file SQLite reports as malformed.
pub(crate) const DAMAGED_PAGES: &str = "the file is incomplete or has damaged pages (it may have been cut short by a full disk or a bad copy)";

/// Result type for storage operations.
pub type Result<T, E = StorageError> = std::result::Result<T, E>;

/// Whether a SQLite error means another connection holds the file.
pub(crate) fn is_busy(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
    )
}

/// Whether a SQLite error means the file is not a database at all.
pub(crate) fn is_not_a_database(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error_code(),
        Some(rusqlite::ErrorCode::NotADatabase)
    )
}

/// The name of the journal file SQLite keeps beside `path`.
pub(crate) fn journal_name(path: &std::path::Path) -> String {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push("-journal");
    name.to_string_lossy().into_owned()
}

/// Whether a journal of an unfinished save sits beside `path`.
pub(crate) fn has_hot_journal(path: &std::path::Path) -> bool {
    path.with_file_name(journal_name(path))
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// Whether a save is being written to `path` right now, or was cut short. The
/// app's lock mode keeps the journal file between saves with its header
/// wiped, so a journal that exists says nothing; its first bytes do.
pub(crate) fn save_running(path: &std::path::Path) -> bool {
    const JOURNAL_MAGIC: [u8; 8] = [0xd9, 0xd5, 0x05, 0xf9, 0x20, 0xa1, 0x63, 0xd7];
    let mut head = [0; 8];
    std::fs::File::open(path.with_file_name(journal_name(path)))
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok()
        && head == JOURNAL_MAGIC
}

/// Whether a SQLite error on `path` means the file or its folder cannot be
/// written. "Cannot open" counts only when the file or its folder exists:
/// a missing folder, a bad name or a vanished drive is a different problem
/// and keeps its own error.
pub(crate) fn is_read_only(err: &rusqlite::Error, path: &std::path::Path) -> bool {
    match err.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ReadOnly) => true,
        Some(rusqlite::ErrorCode::CannotOpen) => {
            path.exists() || path.parent().is_some_and(|dir| dir.is_dir())
        }
        _ => false,
    }
}

/// Whether a SQLite error means the database image is malformed: a file cut
/// short by a full disk or a bad copy, or with overwritten pages.
pub(crate) fn is_malformed(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseCorrupt)
    )
}

impl StorageError {
    /// A malformed-database error from SQLite as the plain "damaged" error
    /// naming `path`; any other error unchanged.
    pub(crate) fn damaged_at(self, path: &std::path::Path) -> StorageError {
        match self {
            StorageError::Sqlite(e) if is_malformed(&e) => StorageError::Corrupt {
                path: path.to_owned(),
                reason: DAMAGED_PAGES.into(),
            },
            other => other,
        }
    }
}
