//! Backups: a whole copy of the project file as it stood after a save, kept
//! under the person's own profile folder. Each backup is an ordinary project
//! file with its revisions and their kept copies.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{PROJECT_EXTENSION, Result, Session};

/// How many of the newest backups of one project are kept.
pub const KEEP: usize = 30;

/// How many older days keep one backup each, beyond the newest [`KEEP`].
pub const KEEP_DAYS: usize = 30;

/// Saves closer together than this share one backup.
pub const SPACING: Duration = Duration::from_secs(120);

/// One kept backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    /// When it was made, seconds since 1970 (UTC), from the file name.
    pub made: u64,
    pub bytes: u64,
}

/// The folder for the backups of the project file at `project`, under `base`.
/// It is named after the file, plus a short hash of the whole path so two
/// files of the same name keep their own.
pub fn backup_dir(base: &Path, project: &Path) -> PathBuf {
    let name: String = project
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(40)
        .collect();
    // FNV-1a: stable between versions, unlike the std hasher.
    let hash = project
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    base.join(format!("{name}-{:08x}", hash as u32))
}

/// The backups in `dir`, newest first. A missing folder has none.
pub fn list_backups(dir: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut backups: Vec<Backup> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            let path = e.path();
            if path.extension()? != PROJECT_EXTENSION {
                return None;
            }
            let made = path.file_stem()?.to_str()?.parse().ok()?;
            let bytes = e.metadata().ok()?.len();
            Some(Backup { path, made, bytes })
        })
        .collect();
    backups.sort_by_key(|b| std::cmp::Reverse(b.made));
    backups
}

/// Makes `path` by writing a file beside it and renaming that when it is
/// complete. When anything fails nothing is left at `path`, and a file that was
/// already there is untouched.
fn write_whole(path: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = std::fs::remove_file(&part);
    let done = write(&part).and_then(|()| Ok(std::fs::rename(&part, path)?));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// Writes `bytes` as the file at `to`, all of it or nothing.
pub fn write_copy(to: &Path, bytes: &[u8]) -> Result<()> {
    write_whole(to, |part| {
        std::fs::write(part, bytes)?;
        Ok(())
    })
}

/// Copies the file at `from` to `to`, all of it or nothing.
pub fn copy_whole(from: &Path, to: &Path) -> Result<()> {
    write_whole(to, |part| {
        std::fs::copy(from, part)?;
        Ok(())
    })
}

impl Session {
    /// Keeps a copy of the file as it is saved now in `dir`, unless the
    /// newest one is less than [`SPACING`] old. Returns the copy made.
    pub fn back_up(&mut self, dir: &Path, now: SystemTime) -> Result<Option<PathBuf>> {
        let now = now
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        // Backups dated after now (the clock was wrong once) neither space the new one nor
        // take up places: they are left alone, and the rules below see only the past.
        let kept: Vec<Backup> = list_backups(dir)
            .into_iter()
            .filter(|b| b.made <= now)
            .collect();
        if kept
            .first()
            .is_some_and(|b| now - b.made < SPACING.as_secs())
        {
            return Ok(None);
        }
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{now}.{PROJECT_EXTENSION}"));
        // Written under another name first: a full disk or a crash must not leave half a
        // file that is listed as a backup and pushes a good one out.
        write_whole(&path, |part| self.copy_saved_to(part))?;
        // The newest KEEP stay; from before those, the newest of each day that has none yet.
        let day = |secs: u64| secs / 86_400;
        let mut days: Vec<u64> = std::iter::once(day(now))
            .chain(kept.iter().take(KEEP - 1).map(|b| day(b.made)))
            .collect();
        let mut daily = 0;
        for old in kept.iter().skip(KEEP - 1) {
            if daily < KEEP_DAYS && !days.contains(&day(old.made)) {
                days.push(day(old.made));
                daily += 1;
            } else {
                let _ = std::fs::remove_file(&old.path);
            }
        }
        Ok(Some(path))
    }
}
