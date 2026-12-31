//! One project file: a single SQLite database holding a whole project.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use novo_core::{
    AnyId, ChangeSet, EntityKind, JSON_FORMAT_VERSION, Project, ProjectInfo, Record, RevisionId,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};

use crate::error::{
    DAMAGED_PAGES, Result, StorageError, is_busy, is_not_a_database, is_read_only, save_running,
};
use crate::schema::{self, APPLICATION_ID, MIGRATIONS, Migration};
use crate::session::AUTOSAVE_SUFFIX;

/// File name extension new project files are saved with.
pub const PROJECT_EXTENSION: &str = "kopercad";

/// The extension projects had before the product was renamed. Such files
/// still open, and are kept as they are until the user saves a copy as
/// `.kopercad`.
pub const LEGACY_PROJECT_EXTENSION: &str = "novo";

/// Every extension a project file may carry, current first.
pub const PROJECT_EXTENSIONS: [&str; 2] = [PROJECT_EXTENSION, LEGACY_PROJECT_EXTENSION];

/// Whether `ext` (without the dot) is a project file extension, ignoring case.
pub fn is_project_extension(ext: &std::ffi::OsStr) -> bool {
    PROJECT_EXTENSIONS
        .iter()
        .any(|e| ext.eq_ignore_ascii_case(e))
}

/// What a file is for. Autosave files share the project file's schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Project,
    Autosave,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Role::Project => "project",
            Role::Autosave => "autosave",
        }
    }
}

/// An open project file.
///
/// The file is locked for as long as this value lives, so a second window
/// or program opening it gets [`StorageError::Locked`]. Every write is one
/// SQLite transaction: a crash or power cut during a save leaves the file as
/// it was before the save, never half written.
///
/// The lock is SQLite's file lock. It is reliable on local disks; network
/// shares (SMB, NFS) may not honour it, so two machines opening the same
/// file on a share are not guaranteed to be kept apart.
///
/// While a file is open, SQLite keeps an empty `<file>-journal` next to it
/// (exclusive locking blanks the journal instead of deleting it). It is
/// removed when the file is closed and is harmless if copied or synced.
#[derive(Debug)]
pub struct ProjectFile {
    conn: Connection,
    path: PathBuf,
}

impl ProjectFile {
    /// Writes `project` to a new file at `path`, replacing any file there.
    ///
    /// The project is written to a temporary file next to `path` and moved
    /// into place only once complete, so an existing file is never left half
    /// overwritten. A file that is open elsewhere is not replaced:
    /// [`StorageError::Locked`].
    ///
    /// On Unix, another program could open the new file in the instant
    /// between moving it into place and opening it here; the file is then
    /// written but this returns `Locked`.
    pub fn create(path: impl AsRef<Path>, project: &Project) -> Result<ProjectFile> {
        Self::create_as(path.as_ref(), project, Role::Project, |_| Ok(()))
    }

    /// Like [`ProjectFile::create`], with the snapshots and sidecar documents
    /// of `source` (save as). The file at `path` is replaced only once all of
    /// them are written.
    pub(crate) fn create_keeping(
        path: &Path,
        project: &Project,
        source: &ProjectFile,
    ) -> Result<ProjectFile> {
        Self::create_as(path, project, Role::Project, |tx| source.copy_kept_to(tx))
    }

    /// Opens an existing project file, upgrading its schema if it was written
    /// by an older version.
    pub fn open(path: impl AsRef<Path>) -> Result<ProjectFile> {
        Self::open_as(path.as_ref(), Role::Project)
    }

    /// Reads the project at `path` without writing to it, for tools that
    /// only read (such as the command-line exporter). Works on read-only
    /// media; a file from an older version is upgraded in memory only. A file
    /// open in the app gives [`StorageError::Locked`].
    pub fn read(path: impl AsRef<Path>) -> Result<Project> {
        Self::read_only(path)?.load()
    }

    /// Like [`ProjectFile::read`] but keeps the file, so the snapshots of
    /// issued revisions can be read too ([`ProjectFile::snapshot`]), for
    /// comparing revisions from the command line. Never writes.
    pub fn read_only(path: impl AsRef<Path>) -> Result<ProjectFile> {
        let path = path.as_ref();
        Self::read_only_inner(path).map_err(|e| match e {
            // A reader that may not write cannot roll back the journal of a
            // save that was cut short.
            StorageError::Sqlite(ref s)
                if s.sqlite_error_code() == Some(rusqlite::ErrorCode::ReadOnly)
                    && crate::error::has_hot_journal(path) =>
            {
                StorageError::NeedsRecovery(path.to_owned())
            }
            other => other.damaged_at(path),
        })
    }

    /// Like [`ProjectFile::read_only`], but copied into memory, so nothing
    /// stays open on the file. Changes to it are never written there.
    pub fn read_to_memory(path: impl AsRef<Path>) -> Result<ProjectFile> {
        let mut file = Self::read_only(path)?;
        let mut memory = Connection::open_in_memory()?;
        // One step, not `run_to_completion`: that one retries for as long as
        // another program holds the file, and the window would hang with it.
        let step = rusqlite::backup::Backup::new(&file.conn, &mut memory)?.step(i32::MAX)?;
        if step != rusqlite::backup::StepResult::Done {
            return Err(StorageError::Locked(file.path));
        }
        file.conn = memory;
        Ok(file)
    }

    /// The last saved state of a project that **another program** holds open
    /// (the app keeps an exclusive lock on its file), for tools that only
    /// read. The file's bytes are copied without asking SQLite for a lock, the
    /// copy is opened, and it is then held in memory only. A copy taken while a
    /// save was running is thrown away and taken again; if the file never
    /// holds still this gives [`StorageError::Locked`].
    ///
    /// Never call it on a file this same process has open: closing any handle
    /// to a file drops the process's locks on it on Unix.
    pub fn read_held(path: impl AsRef<Path>) -> Result<ProjectFile> {
        let path = path.as_ref();
        let dir = HeldCopy::new()?;
        let copy = dir.0.join("copy.novo");
        for _ in 0..20 {
            let before = stamp(path)?;
            if !save_running(path) {
                let bytes = std::fs::read(path)?;
                if !save_running(path) && stamp(path)? == before {
                    std::fs::write(&copy, bytes)?;
                    let mut file = Self::read_only(&copy)?;
                    let mut memory = Connection::open_in_memory()?;
                    rusqlite::backup::Backup::new(&file.conn, &mut memory)?.run_to_completion(
                        i32::MAX,
                        Duration::ZERO,
                        None,
                    )?;
                    file.conn = memory;
                    file.path = path.to_owned();
                    return Ok(file);
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(StorageError::Locked(path.to_owned()))
    }

    fn read_only_inner(path: &Path) -> Result<ProjectFile> {
        ensure_exists(path)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags)
            .map_err(|e| blocked_by_other(&e, path).unwrap_or(e.into()))?;
        let version = check_existing(&conn, path, schema::SCHEMA_VERSION)?;
        let conn = if version < schema::SCHEMA_VERSION || !schema::has_side_tables(&conn)? {
            let mut memory = Connection::open_in_memory()?;
            // rusqlite refuses -1 ("all pages") here; one step of any
            // realistic file size copies everything.
            rusqlite::backup::Backup::new(&conn, &mut memory)?.run_to_completion(
                i32::MAX,
                Duration::ZERO,
                None,
            )?;
            schema::migrate(&mut memory, path, MIGRATIONS, false)?;
            schema::restore_side_tables(&memory)?;
            memory
        } else {
            conn
        };
        let file = ProjectFile {
            conn,
            path: path.to_owned(),
        };
        file.check_role(Role::Project)?;
        Ok(file)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn create_as(
        path: &Path,
        project: &Project,
        role: Role,
        extra: impl FnOnce(&Transaction<'_>) -> Result<()>,
    ) -> Result<ProjectFile> {
        let cannot = |why| StorageError::CannotSave {
            path: path.to_owned(),
            why,
        };
        if crate::reserved_device_name(path) {
            return Err(StorageError::ReservedName(path.to_owned()));
        }
        let temp = sibling(path, ".saving");
        if crate::too_long_for_windows(&temp, 0) {
            return Err(cannot(
                "the path is too long for Windows. Pick a shorter folder or name",
            ));
        }
        if !path
            .parent()
            .is_none_or(|dir| dir.as_os_str().is_empty() || dir.is_dir())
        {
            return Err(cannot("the folder does not exist"));
        }
        // Hold the target's lock while preparing, so a file open in another
        // window is never replaced and its recovery file never touched.
        let lock = lock_existing(path, role == Role::Project)?;
        remove_if_exists(&temp).map_err(|_| cannot(UNWRITABLE))?;
        let written = (|| {
            // The temporary file is an internal detail: whatever stops it
            // being made is a problem with the place the person chose.
            let mut file = Self::connect(&temp, true, MIGRATIONS).map_err(|e| match e {
                StorageError::ReadOnly(_) => cannot(UNWRITABLE),
                StorageError::Sqlite(ref s)
                    if s.sqlite_error_code() == Some(rusqlite::ErrorCode::CannotOpen) =>
                {
                    cannot(UNWRITABLE)
                }
                other => other,
            })?;
            let tx = file.conn.transaction()?;
            set_meta(&tx, "role", role.as_str())?;
            set_meta(&tx, "created_at", &now_millis().to_string())?;
            set_meta(&tx, "file_id", &new_file_id())?;
            write_all(&tx, project)?;
            finish_save(&tx)?;
            extra(&tx)?;
            tx.commit()?;
            // Close before moving: Windows cannot rename an open file.
            file.close()?;
            replace(&temp, path, lock).map_err(|e| match e {
                StorageError::Io(ref io) if io.kind() == std::io::ErrorKind::PermissionDenied => {
                    cannot("the file is write-protected or in use by another program. Pick another name")
                }
                other => other,
            })
        })();
        if let Err(err) = written {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
        if role == Role::Project {
            // A recovery file left by a crash belonged to the replaced file.
            // It names that file's id, so it would never be offered against
            // the new one; this only tidies it away.
            let _ = remove_if_exists(&sibling(path, AUTOSAVE_SUFFIX));
        }
        Self::open_as(path, role)
    }

    pub(crate) fn open_as(path: &Path, role: Role) -> Result<ProjectFile> {
        ensure_exists(path)?;
        let file = Self::connect(path, false, MIGRATIONS).map_err(|e| e.damaged_at(path))?;
        file.check_role(role).map_err(|e| e.damaged_at(path))?;
        Ok(file)
    }

    fn check_role(&self, role: Role) -> Result<()> {
        if self.meta("role")?.as_deref() != Some(role.as_str()) {
            return Err(StorageError::NotAProject(self.path.clone()));
        }
        Ok(())
    }

    /// Opens (and with `create`, creates) a database, takes the exclusive
    /// lock, checks it is ours and runs pending migrations. Recovery files
    /// are upgraded without a backup copy.
    fn connect(path: &Path, create: bool, migrations: &[Migration]) -> Result<ProjectFile> {
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        if !create && !is_autosave(path) && !writable(path)? {
            return Err(StorageError::ReadOnly(path.to_owned()));
        }
        let mut conn = Connection::open_with_flags(path, flags).map_err(|e| classify(e, path))?;
        // EXCLUSIVE locking keeps the write lock between transactions, so the
        // file stays ours until this connection closes.
        conn.execute_batch(
            "PRAGMA locking_mode = EXCLUSIVE;
             PRAGMA journal_mode = DELETE;
             PRAGMA synchronous = FULL;",
        )
        .map_err(|e| classify(e, path))?;
        conn.execute_batch("BEGIN EXCLUSIVE; COMMIT;")
            .map_err(|e| classify(e, path))?;

        if create {
            let app_id = schema::application_id(&conn).map_err(|e| classify(e, path))?;
            if schema::user_version(&conn)? != 0 || app_id != 0 {
                return Err(StorageError::NotAProject(path.to_owned()));
            }
        } else {
            check_existing(&conn, path, schema::latest(migrations))?;
        }
        let backup = !create && !is_autosave(path);
        schema::migrate(&mut conn, path, migrations, backup)?;
        if !create && !schema::has_side_tables(&conn)? {
            schema::restore_side_tables(&conn).map_err(|e| classify(e, path))?;
        }
        Ok(ProjectFile {
            conn,
            path: path.to_owned(),
        })
    }

    /// Writes a whole, consistent copy of this file (records, snapshots and
    /// sidecars) to `path`, which must not exist yet.
    pub(crate) fn copy_to(&self, path: &Path) -> Result<()> {
        self.conn
            .execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    /// Closes the file and releases its lock, reporting any error.
    pub fn close(self) -> Result<()> {
        self.conn.close().map_err(|(_, e)| e.into())
    }

    /// Reads the whole project, checking every model integrity rule.
    pub fn load(&self) -> Result<Project> {
        self.load_inner().map_err(|e| e.damaged_at(&self.path))
    }

    fn load_inner(&self) -> Result<Project> {
        let corrupt = |reason: String| StorageError::Corrupt {
            path: self.path.clone(),
            reason,
        };
        let format: u32 = self
            .meta("record_format")?
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| corrupt("missing record format".into()))?;
        // A change to novo-core's record JSON comes with a schema migration
        // that rewrites the rows, so after migrating the formats match.
        if format > JSON_FORMAT_VERSION {
            return Err(StorageError::NewerFormat {
                path: self.path.clone(),
                found: format,
                supported: JSON_FORMAT_VERSION,
            });
        }
        if format != JSON_FORMAT_VERSION {
            return Err(corrupt(format!(
                "records use format {format} but no migration upgraded them to {JSON_FORMAT_VERSION}"
            )));
        }
        let info: ProjectInfo = serde_json::from_str(
            &self
                .meta("info")?
                .ok_or_else(|| corrupt("missing project info".into()))?,
        )
        .map_err(|e| corrupt(format!("project info: {e}")))?;
        let next_id: u64 = self
            .meta("next_id")?
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| corrupt("missing next id".into()))?;

        let mut stmt = self.conn.prepare("SELECT id, kind, data FROM records")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut records = Vec::new();
        for row in rows {
            let (id, kind, data) = row?;
            let record = decode(&kind, &data).map_err(|e| match e {
                DecodeError::UnknownKind => StorageError::UnknownRecord {
                    path: self.path.clone(),
                    kind: kind.clone(),
                },
                DecodeError::Damaged(e) => corrupt(format!("object {id}: {e}")),
            })?;
            if record.id().raw() != id as u64 {
                return Err(corrupt(format!("object {id} is stored under the wrong id")));
            }
            records.push(record);
        }
        // Objects that refer to ones the file no longer holds are damage like
        // any other: Open and Recover send the file to salvage, which drops
        // the orphans and keeps the rest.
        Project::from_records(info, next_id, records).map_err(|e| {
            corrupt(format!(
                "some objects refer to others that are missing from the file ({e})"
            ))
        })
    }

    /// Replaces the file's contents with `project`.
    pub fn save(&mut self, project: &Project) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM records", [])?;
        write_all(&tx, project)?;
        finish_save(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Writes only the objects in `changes`, which must cover every change
    /// since the file was last written (merge successive change sets with
    /// [`ChangeSet::merge`]). Much faster than [`ProjectFile::save`] for
    /// small edits to a large project.
    pub fn save_changes(&mut self, project: &Project, changes: &ChangeSet) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut upsert = tx.prepare_cached(
                "INSERT OR REPLACE INTO records (id, kind, page, data) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut delete = tx.prepare_cached("DELETE FROM records WHERE id = ?1")?;
            let ids = changes
                .added
                .iter()
                .chain(&changes.modified)
                .chain(&changes.removed);
            for &id in ids {
                match project.record(id) {
                    Some(record) => write_record(&mut upsert, &record)?,
                    None => {
                        delete.execute([raw(id)])?;
                    }
                }
            }
        }
        set_meta(&tx, "info", &to_json(project.info()))?;
        set_meta(&tx, "next_id", &project.next_id().to_string())?;
        finish_save(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Keeps `project` as the state issued with `revision` (DESIGN §7,
    /// Revisions), replacing any snapshot already kept for it.
    pub fn put_snapshot(&mut self, revision: RevisionId, project: &Project) -> Result<()> {
        use std::io::Write as _;
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(project.to_json().as_bytes())?;
        let data = encoder.finish()?;
        self.conn.execute(
            "INSERT OR REPLACE INTO snapshots (revision, format, data) VALUES (?1, ?2, ?3)",
            params![raw(revision.into()), JSON_FORMAT_VERSION, data],
        )?;
        Ok(())
    }

    /// The project as it was issued with `revision`, if a snapshot is kept.
    pub fn snapshot(&self, revision: RevisionId) -> Result<Option<Project>> {
        use std::io::Read as _;
        let corrupt = |reason: String| StorageError::Corrupt {
            path: self.path.clone(),
            reason: format!("snapshot of {revision}: {reason}"),
        };
        let Some((format, data)) = self
            .conn
            .query_row(
                "SELECT format, data FROM snapshots WHERE revision = ?1",
                [raw(revision.into())],
                |r| Ok((r.get::<_, u32>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()?
        else {
            return Ok(None);
        };
        if format != JSON_FORMAT_VERSION {
            return Err(corrupt(format!(
                "uses format {format} but no migration upgraded it to {JSON_FORMAT_VERSION}"
            )));
        }
        let mut json = String::new();
        flate2::read::ZlibDecoder::new(data.as_slice())
            .read_to_string(&mut json)
            .map_err(|e| corrupt(e.to_string()))?;
        Ok(Some(Project::from_json(&json)?))
    }

    /// The revisions a snapshot is kept for, in id order.
    pub fn snapshot_revisions(&self) -> Result<Vec<RevisionId>> {
        let mut stmt = self
            .conn
            .prepare("SELECT revision FROM snapshots ORDER BY revision")?;
        let ids = stmt.query_map([], |r| r.get::<_, i64>(0))?;
        let mut out = Vec::new();
        for id in ids {
            out.push(RevisionId(id? as u64));
        }
        Ok(out)
    }

    /// Drops the snapshots of revisions `project` no longer has (issued and
    /// then undone). Call it on open or close only: while the undo history
    /// can still redo a revision, its snapshot must stay.
    pub fn drop_orphan_snapshots(&mut self, project: &Project) -> Result<usize> {
        let mut dropped = 0;
        for revision in self.snapshot_revisions()? {
            if project.issued_revision(revision).is_none() {
                dropped += self.conn.execute(
                    "DELETE FROM snapshots WHERE revision = ?1",
                    [raw(revision.into())],
                )?;
            }
        }
        Ok(dropped)
    }

    /// Keeps a snapshot exactly as stored in another file (salvage).
    pub(crate) fn put_snapshot_raw(
        &mut self,
        revision: i64,
        format: u32,
        data: &[u8],
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO snapshots (revision, format, data) VALUES (?1, ?2, ?3)",
            params![revision, format, data],
        )?;
        Ok(())
    }

    /// Keeps `data` (JSON text) under `key`, replacing what was there. It is
    /// written at once, like a snapshot, not with the next save.
    pub fn put_sidecar(&mut self, key: &str, data: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO sidecar (key, data) VALUES (?1, ?2)",
            params![key, data],
        )?;
        Ok(())
    }

    /// The document kept under `key`, if any.
    pub fn sidecar(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT data FROM sidecar WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Drops the document kept under `key`.
    pub fn remove_sidecar(&mut self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM sidecar WHERE key = ?1", [key])?;
        Ok(())
    }

    /// Writes every snapshot and sidecar document, as stored, into `to`.
    fn copy_kept_to(&self, to: &Connection) -> Result<()> {
        let mut stmt = self
            .conn
            .prepare("SELECT revision, format, data FROM snapshots")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })?;
        for row in rows {
            let (revision, format, data) = row?;
            to.execute(
                "INSERT OR REPLACE INTO snapshots (revision, format, data) VALUES (?1, ?2, ?3)",
                params![revision, format, data],
            )?;
        }
        let mut stmt = self.conn.prepare("SELECT key, data FROM sidecar")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (key, data) = row?;
            to.execute(
                "INSERT OR REPLACE INTO sidecar (key, data) VALUES (?1, ?2)",
                params![key, data],
            )?;
        }
        Ok(())
    }

    /// When the file was last written.
    pub fn saved_at(&self) -> Result<Option<SystemTime>> {
        Ok(self
            .meta("saved_at")?
            .and_then(|v| v.parse::<u64>().ok())
            .map(|ms| UNIX_EPOCH + Duration::from_millis(ms)))
    }

    /// A random id given to the file when it is created, so a recovery file
    /// can tell this file from another one written to the same path.
    pub(crate) fn file_id(&self) -> Result<Option<String>> {
        self.meta("file_id")
    }

    /// Counts the saves made to this file; identifies a saved state.
    pub(crate) fn save_seq(&self) -> Result<u64> {
        Ok(self
            .meta("save_seq")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0))
    }

    pub(crate) fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }
}

/// Whether the project at `path` can be saved, judged from permission
/// bits alone so that opening never creates a file next to the project
/// (a sync client such as OneDrive would see every probe). The file must not
/// be marked read-only; on Unix its folder must also allow writing, because
/// every save creates the journal beside it. On Windows the read-only
/// attribute on a folder (set on Documents and Desktop) does not stop
/// writes, so only the file is checked there; a save that still fails is
/// reported by the write itself.
fn writable(path: &Path) -> Result<bool> {
    let file_ok = !std::fs::metadata(path)?.permissions().readonly();
    #[cfg(unix)]
    {
        if !file_ok {
            return Ok(false);
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            return Ok(!std::fs::metadata(dir)?.permissions().readonly());
        }
        Ok(true)
    }
    #[cfg(not(unix))]
    Ok(file_ok)
}

fn ensure_exists(path: &Path) -> Result<()> {
    // Before anything touches it: opening a device name such as CON can wait
    // for input forever, and an empty file is no project (SQLite would turn
    // it into an empty database, changing the file).
    if crate::reserved_device_name(path) {
        return Err(StorageError::ReservedName(path.to_owned()));
    }
    if std::fs::metadata(path).is_ok_and(|m| m.is_dir()) {
        return Err(StorageError::IsAFolder(path.to_owned()));
    }
    if std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == 0) {
        return Err(StorageError::NotAProject(path.to_owned()));
    }
    if path.exists() {
        return Ok(());
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!("{} does not exist", path.display()),
    )
    .into())
}

/// A private folder for [`ProjectFile::read_held`], removed when dropped.
struct HeldCopy(PathBuf);

impl HeldCopy {
    fn new() -> Result<HeldCopy> {
        let dir = std::env::temp_dir().join(format!("kopercad-read-{}", new_file_id()));
        std::fs::create_dir(&dir)?;
        Ok(HeldCopy(dir))
    }
}

impl Drop for HeldCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Size and time of the last write, to see that a file did not change.
fn stamp(path: &Path) -> Result<(u64, Option<SystemTime>)> {
    let meta = std::fs::metadata(path)?;
    Ok((meta.len(), meta.modified().ok()))
}

fn is_autosave(path: &Path) -> bool {
    path.as_os_str()
        .to_string_lossy()
        .ends_with(AUTOSAVE_SUFFIX)
}

/// Checks an existing database is a project file this version can read.
/// Returns its schema version.
fn check_existing(conn: &Connection, path: &Path, supported: u32) -> Result<u32> {
    let app_id = schema::application_id(conn).map_err(|e| classify(e, path))?;
    let version = schema::user_version(conn)?;
    if app_id != APPLICATION_ID || version == 0 {
        return Err(StorageError::NotAProject(path.to_owned()));
    }
    if version > supported {
        return Err(StorageError::NewerFormat {
            path: path.to_owned(),
            found: version,
            supported,
        });
    }
    for table in ["meta", "records"] {
        let found: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |r| r.get(0),
        )?;
        if found == 0 {
            return Err(StorageError::Corrupt {
                path: path.to_owned(),
                reason: format!("the {table} table is missing"),
            });
        }
    }
    let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        // SQLite's own report ("Tree 4 page 4: btreeInitPage() returns error
        // code 11") means nothing to the person; say what it amounts to.
        return Err(StorageError::Corrupt {
            path: path.to_owned(),
            reason: DAMAGED_PAGES.into(),
        });
    }
    Ok(version)
}

/// Whether the file at `path` holds anything (an empty file, as a program
/// that reserved the name leaves, may be replaced).
fn file_has_content(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

/// Takes the exclusive lock on an existing file before it is replaced.
/// `Locked` if another connection holds it; `None` if there is no file or
/// it is not a SQLite database (so nothing can hold a SQLite lock on it).
fn lock_existing(path: &Path, guard_project: bool) -> Result<Option<Connection>> {
    if !path.exists() {
        return Ok(None);
    }
    // Asked before SQLite touches the file: on Windows opening an empty file
    // already writes a header into it.
    let had_content = file_has_content(path);
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    let locked = conn.execute_batch(
        "PRAGMA locking_mode = EXCLUSIVE;
         BEGIN EXCLUSIVE; COMMIT;",
    );
    match locked {
        Ok(()) => {
            // A project from a newer build is never replaced, even when the
            // caller means to overwrite it: an older build cannot know what
            // it would be throwing away.
            let app_id = schema::application_id(&conn)?;
            let version = schema::user_version(&conn)?;
            if app_id == APPLICATION_ID && version > schema::SCHEMA_VERSION {
                return Err(StorageError::NewerFormat {
                    path: path.to_owned(),
                    found: version,
                    supported: schema::SCHEMA_VERSION,
                });
            }
            // A damaged project (or another program's database) under the
            // chosen name may be the only copy of someone's work, or may be
            // recoverable: Save as does not silently replace it. A plain
            // file that is not a database at all is replaced as before.
            if guard_project {
                match check_existing(&conn, path, schema::SCHEMA_VERSION) {
                    Err(StorageError::Corrupt { .. }) => {
                        return Err(StorageError::CannotSave {
                            path: path.to_owned(),
                            why: "a damaged project file is already there, so it was not replaced. Open it to salvage what is in it, or pick another name",
                        });
                    }
                    Err(StorageError::NotAProject(_)) if had_content => {
                        return Err(StorageError::CannotSave {
                            path: path.to_owned(),
                            why: "a database that is not a KoperCAD project is already there, so it was not replaced. Pick another name",
                        });
                    }
                    _ => {}
                }
            }
            Ok(Some(conn))
        }
        Err(e) if is_not_a_database(&e) => Ok(None),
        Err(e) => Err(classify(e, path)),
    }
}

/// Moves the finished `temp` file over `path` without a moment in which
/// another program could open the old file and then lose it to the rename.
///
/// On Unix a file can be renamed over while open, so the target's lock is
/// held until the new file is in place: anyone trying to open the old file
/// meanwhile gets `Locked`. On Windows a file open in another program cannot
/// be replaced, so the lock is released first; if something opens the
/// target in that instant, the rename fails and nothing is replaced.
fn replace(temp: &Path, path: &Path, lock: Option<Connection>) -> Result<()> {
    let release = |lock: Option<Connection>| -> Result<()> {
        if let Some(lock) = lock {
            lock.close().map_err(|(_, e)| StorageError::from(e))?;
        }
        Ok(())
    };
    if cfg!(windows) {
        release(lock)?;
        std::fs::rename(temp, path)?;
    } else {
        std::fs::rename(temp, path)?;
        // The lock now refers to the replaced file; closing it releases it.
        let _ = release(lock);
    }
    Ok(())
}

/// What to tell the person when a save target cannot be written.
const UNWRITABLE: &str =
    "the folder is write-protected or not allowed to be written. Pick another location";

/// A file that exists but cannot even be opened for reading is held by
/// another program (a Windows sharing violation) or denies this account; say
/// so instead of calling it write-protected.
fn blocked_by_other(err: &rusqlite::Error, path: &Path) -> Option<StorageError> {
    if err.sqlite_error_code() != Some(rusqlite::ErrorCode::CannotOpen) || !path.is_file() {
        return None;
    }
    match std::fs::File::open(path) {
        Ok(_) => None,
        Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) && cfg!(windows) => {
            Some(StorageError::Locked(path.to_owned()))
        }
        Err(e) => Some(StorageError::Io(e)),
    }
}

fn classify(err: rusqlite::Error, path: &Path) -> StorageError {
    if let Some(blocked) = blocked_by_other(&err, path) {
        blocked
    } else if is_busy(&err) {
        StorageError::Locked(path.to_owned())
    } else if is_not_a_database(&err) {
        StorageError::NotAProject(path.to_owned())
    } else if is_read_only(&err, path) {
        if crate::error::has_hot_journal(path) {
            StorageError::NeedsRecovery(path.to_owned())
        } else {
            StorageError::ReadOnly(path.to_owned())
        }
    } else {
        err.into()
    }
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
        params![key, value],
    )?;
    Ok(())
}

fn write_all(tx: &Transaction<'_>, project: &Project) -> Result<()> {
    set_meta(tx, "record_format", &JSON_FORMAT_VERSION.to_string())?;
    set_meta(tx, "model_version", &novo_core::MODEL_VERSION.to_string())?;
    set_meta(tx, "info", &to_json(project.info()))?;
    set_meta(tx, "next_id", &project.next_id().to_string())?;
    let mut insert = tx.prepare_cached(
        "INSERT OR REPLACE INTO records (id, kind, page, data) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for record in project.records() {
        write_record(&mut insert, &record)?;
    }
    Ok(())
}

fn write_record(stmt: &mut rusqlite::CachedStatement<'_>, record: &Record) -> Result<()> {
    stmt.execute(params![
        raw(record.id()),
        kind_name(record.kind()),
        record.page().map(|p| p.raw() as i64),
        encode(record),
    ])?;
    Ok(())
}

/// The record in the model's own JSON form (tagged with `"record"`).
fn encode(record: &Record) -> String {
    to_json(record)
}

/// Parses a stored record and checks it matches its `kind` column.
pub(crate) fn decode(kind: &str, data: &str) -> std::result::Result<Record, DecodeError> {
    let record: Record = serde_json::from_str(data).map_err(|e| {
        // serde names the tag value it could not place; a kind this build
        // lacks is a newer file, anything else is damage.
        let text = e.to_string();
        if text.starts_with("unknown variant") {
            DecodeError::UnknownKind
        } else {
            DecodeError::Damaged(text)
        }
    })?;
    if kind_name(record.kind()) != kind {
        return Err(DecodeError::Damaged(format!(
            "stored as {kind:?} but holds a {}",
            kind_name(record.kind())
        )));
    }
    Ok(record)
}

pub(crate) enum DecodeError {
    /// The record's tag names a kind of object this build does not have.
    UnknownKind,
    Damaged(String),
}

fn finish_save(tx: &Transaction<'_>) -> Result<()> {
    let seq: u64 = tx
        .query_row("SELECT value FROM meta WHERE key = 'save_seq'", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    set_meta(tx, "save_seq", &(seq + 1).to_string())?;
    set_meta(tx, "saved_at", &now_millis().to_string())?;
    set_meta(
        tx,
        "writer",
        concat!("KoperCAD ", env!("CARGO_PKG_VERSION")),
    )?;
    Ok(())
}

fn raw(id: AnyId) -> i64 {
    // Ids come from a counter starting at 1 and stay far below i64::MAX.
    id.raw() as i64
}

fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("model values serialize to JSON")
}

pub(crate) fn kind_name(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Page => "page",
        EntityKind::Device => "device",
        EntityKind::Symbol => "symbol",
        EntityKind::Junction => "junction",
        EntityKind::Wire => "wire",
        EntityKind::Potential => "potential",
        EntityKind::Terminal => "terminal",
        EntityKind::Cable => "cable",
        EntityKind::Part => "part",
        EntityKind::Text => "text",
        EntityKind::PotentialSystem => "potential_system",
        EntityKind::Structure => "structure",
        EntityKind::Dismissal => "dismissal",
        EntityKind::BlockDefinition => "block_definition",
        EntityKind::BlockInstance => "block_instance",
        EntityKind::Revision => "revision",
        EntityKind::Rail => "rail",
        EntityKind::CabinetPlacement => "cabinet_placement",
    }
}

fn new_file_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    // RandomState is seeded randomly per process; mixing in the time and a
    // counter keeps ids distinct within a process as well.
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    hasher.write_u32(std::process::id());
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    format!("{:016x}", hasher.finish())
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// `path` with `suffix` appended to its file name.
pub(crate) fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

pub(crate) fn remove_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version after the newest, for steps made up by these tests.
    const NEXT: u32 = schema::SCHEMA_VERSION + 1;

    /// Every real step plus `step` as the next one.
    fn with(step: fn(&Transaction<'_>) -> rusqlite::Result<()>) -> Vec<Migration> {
        let mut chain = MIGRATIONS.to_vec();
        chain.push(Migration {
            to: NEXT,
            run: step,
        });
        chain
    }

    /// A future step: adds a column and fills it from the record JSON.
    fn future(tx: &Transaction<'_>) -> rusqlite::Result<()> {
        tx.execute_batch(
            "ALTER TABLE records ADD COLUMN name TEXT;
             UPDATE records SET name = json_extract(data, '$.name');",
        )
    }

    #[test]
    fn save_as_that_cannot_copy_everything_leaves_the_target_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (source, target) = (dir.path().join("a.novo"), dir.path().join("b.novo"));
        let project = Project::new("Old");
        for path in [&source, &target] {
            ProjectFile::create(path, &project)
                .unwrap()
                .close()
                .unwrap();
        }
        let broken = ProjectFile::read_to_memory(&source).unwrap();
        broken.conn.execute_batch("DROP TABLE sidecar").unwrap();

        let new = Project::new("New");
        assert!(ProjectFile::create_keeping(&target, &new, &broken).is_err());
        assert_eq!(ProjectFile::read(&target).unwrap().info().name, "Old");
    }

    #[test]
    fn older_files_are_upgraded_with_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.novo");
        let mut project = Project::new("Old");
        project.transact("Page", |tx| tx.add_page("1")).unwrap();
        ProjectFile::create(&path, &project)
            .unwrap()
            .close()
            .unwrap();

        let chain = with(future);
        let file = ProjectFile::connect(&path, false, &chain).unwrap();
        assert_eq!(schema::user_version(&file.conn).unwrap(), NEXT);
        let name: String = file
            .conn
            .query_row("SELECT name FROM records WHERE kind = 'page'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(name, "1");
        assert_eq!(file.load().unwrap().to_json(), project.to_json());
        file.close().unwrap();

        // The pre-upgrade copy is still a readable file of the old version.
        let backup = dir
            .path()
            .join(format!("old.novo.v{}.bak", schema::SCHEMA_VERSION));
        let old = ProjectFile::open_as(&backup, Role::Project).unwrap();
        assert_eq!(old.load().unwrap().to_json(), project.to_json());

        // Opened again, nothing is left to do.
        let file = ProjectFile::connect(&path, false, &chain).unwrap();
        assert_eq!(schema::user_version(&file.conn).unwrap(), NEXT);
    }

    #[test]
    fn version_1_files_gain_an_empty_snapshot_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v1.novo");
        let mut project = Project::new("Old");
        project.transact("Page", |tx| tx.add_page("1")).unwrap();
        // A version 1 file is a current one without the snapshot table.
        let file = ProjectFile::create(&path, &project).unwrap();
        file.conn
            .execute_batch("DROP TABLE snapshots; DROP TABLE sidecar; PRAGMA user_version = 1;")
            .unwrap();
        file.close().unwrap();

        assert_eq!(
            ProjectFile::read(&path).unwrap().to_json(),
            project.to_json()
        );
        let file = ProjectFile::open(&path).unwrap();
        assert_eq!(
            schema::user_version(&file.conn).unwrap(),
            schema::SCHEMA_VERSION
        );
        assert_eq!(file.load().unwrap().to_json(), project.to_json());
        assert!(file.snapshot_revisions().unwrap().is_empty());
        assert_eq!(file.sidecar("commissioning").unwrap(), None);
    }

    #[test]
    fn a_failed_upgrade_leaves_the_file_untouched() {
        fn broken(tx: &Transaction<'_>) -> rusqlite::Result<()> {
            tx.execute_batch("ALTER TABLE records ADD COLUMN x TEXT; SELECT * FROM missing;")
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.novo");
        let project = Project::new("Old");
        ProjectFile::create(&path, &project)
            .unwrap()
            .close()
            .unwrap();

        assert!(ProjectFile::connect(&path, false, &with(broken)).is_err());
        let file = ProjectFile::open(&path).unwrap();
        assert_eq!(
            schema::user_version(&file.conn).unwrap(),
            schema::SCHEMA_VERSION
        );
        assert_eq!(file.load().unwrap().to_json(), project.to_json());
    }
}
