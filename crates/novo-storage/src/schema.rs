//! The SQLite schema and its migrations.
//!
//! The schema version lives in SQLite's `user_version` header field and the
//! file is marked as ours through `application_id`. A new file is an empty
//! database migrated from version 0, so creating a file and upgrading an old
//! one run the same steps.
//!
//! # Adding a migration
//!
//! Append a [`Migration`] to [`MIGRATIONS`] with `to` one higher than the
//! last, and bump nothing else: [`SCHEMA_VERSION`] follows the list. A step
//! gets the open transaction and may run SQL or rewrite rows in Rust (for
//! example to reshape record JSON after a model change). All pending steps of
//! one open run in a single transaction, so a failed upgrade leaves the file
//! untouched, and the original is copied to a backup first.

use std::path::Path;

use rusqlite::{Connection, Transaction};

use crate::error::{Result, StorageError};

/// Marks a SQLite file as a KoperCAD project ("NVOE").
pub const APPLICATION_ID: i32 = 0x4E56_4F45;

/// The schema version this build writes, and the newest it can read.
pub const SCHEMA_VERSION: u32 = latest(MIGRATIONS);

/// One upgrade step, from `to - 1` to `to`.
#[derive(Clone, Copy)]
pub struct Migration {
    pub to: u32,
    pub run: fn(&Transaction<'_>) -> rusqlite::Result<()>,
}

/// Every schema step, oldest first.
pub const MIGRATIONS: &[Migration] = &[
    Migration { to: 1, run: v1 },
    Migration { to: 2, run: v2 },
    Migration { to: 3, run: v3 },
    Migration { to: 4, run: v4 },
];

pub(crate) const fn latest(migrations: &[Migration]) -> u32 {
    match migrations.last() {
        Some(m) => m.to,
        None => 0,
    }
}

/// Version 1: key/value metadata and one row per model record.
///
/// `records.data` is the record as JSON (the `novo_core::Record` serde
/// form). `kind` and `page` are copies kept for indexed queries, such as
/// loading a single page later on.
fn v1(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE meta (
             key   TEXT PRIMARY KEY,
             value TEXT NOT NULL
         ) WITHOUT ROWID;
         CREATE TABLE records (
             id   INTEGER PRIMARY KEY,
             kind TEXT NOT NULL,
             page INTEGER,
             data TEXT NOT NULL
         );
         CREATE INDEX records_kind ON records(kind);
         CREATE INDEX records_page ON records(page) WHERE page IS NOT NULL;",
    )
}

/// Version 2: the project as it was when each revision was issued
/// (DESIGN §7, Revisions), keyed by the revision's id.
///
/// `data` is the project JSON (`Project::to_json`), zlib-compressed;
/// `format` is the record format it was written with, so a later format
/// change can migrate snapshots along with the records.
fn v2(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(SNAPSHOTS_TABLE)
}

const SNAPSHOTS_TABLE: &str = "CREATE TABLE snapshots (
             revision INTEGER PRIMARY KEY,
             format   INTEGER NOT NULL,
             data     BLOB NOT NULL
         );";

const SIDECAR_TABLE: &str = "CREATE TABLE sidecar (
             key  TEXT PRIMARY KEY,
             data TEXT NOT NULL
         ) WITHOUT ROWID;";

/// Whether both side tables (snapshots, sidecar) exist. A file at the
/// current version should have them; one that lost them (a damaged copy, a
/// tool that rewrote the database) is still a usable drawing.
pub(crate) fn has_side_tables(conn: &Connection) -> rusqlite::Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('snapshots', 'sidecar')",
        [],
        |r| r.get(0),
    )?;
    Ok(n == 2)
}

/// Creates whichever side table is missing, empty.
pub(crate) fn restore_side_tables(conn: &Connection) -> rusqlite::Result<()> {
    for (name, ddl) in [("snapshots", SNAPSHOTS_TABLE), ("sidecar", SIDECAR_TABLE)] {
        let exists: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |r| r.get(0),
        )?;
        if exists == 0 {
            conn.execute_batch(ddl)?;
        }
    }
    Ok(())
}

/// Version 3: named documents kept beside the model, such as the
/// commissioning checks and punch list. `data` is JSON text owned by the
/// crate that writes it; storage does not interpret it. They are not model
/// records, so they are not undone with design edits and a save of the
/// project leaves them alone.
fn v3(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(SIDECAR_TABLE)
}

/// Version 4: the heat set-up of an enclosure (openings, door seal, fans
/// inside, shell) is a field of the structure record. The three `heat.*`
/// text properties it used to live in are read into it and removed; a text
/// that cannot be read is left alone.
fn v4(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let rows: Vec<(i64, String)> = {
        let mut stmt = tx.prepare("SELECT id, data FROM records WHERE kind = 'structure'")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (id, data) in rows {
        let Ok(mut record) = serde_json::from_str::<novo_core::Record>(&data) else {
            continue;
        };
        let novo_core::Record::Structure(s) = &mut record else {
            continue;
        };
        if !s.migrate_legacy_heat() {
            continue;
        }
        let json = serde_json::to_string(&record)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        tx.execute("UPDATE records SET data = ?1 WHERE id = ?2", (json, id))?;
    }
    Ok(())
}

pub(crate) fn user_version(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

pub(crate) fn application_id(conn: &Connection) -> rusqlite::Result<i32> {
    conn.query_row("PRAGMA application_id", [], |r| r.get(0))
}

/// Brings the file up to the newest version in `migrations`. With
/// `backup`, an existing file (version above 0) is first copied next to
/// itself as `<file>.v<old>.bak`.
pub(crate) fn migrate(
    conn: &mut Connection,
    path: &Path,
    migrations: &[Migration],
    backup: bool,
) -> Result<()> {
    let target = latest(migrations);
    let current = user_version(conn)?;
    if current > target {
        return Err(StorageError::NewerFormat {
            path: path.to_owned(),
            found: current,
            supported: target,
        });
    }
    if current == target {
        return Ok(());
    }
    if backup && current > 0 {
        let mut copy = path.as_os_str().to_owned();
        copy.push(format!(".v{current}.bak"));
        let copy = std::path::PathBuf::from(copy);
        let name = copy.to_str().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{} is not a valid UTF-8 path", copy.display()),
            )
        })?;
        if copy.exists() {
            std::fs::remove_file(&copy)?;
        }
        conn.execute("VACUUM INTO ?1", [name])?;
    }
    let tx = conn.transaction()?;
    for step in migrations.iter().filter(|m| m.to > current) {
        (step.run)(&tx)?;
        tx.pragma_update(None, "user_version", step.to)?;
    }
    tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    tx.commit()?;
    Ok(())
}
