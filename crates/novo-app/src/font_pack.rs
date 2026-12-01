//! The optional font pack: fonts for Chinese, Japanese, Korean and other scripts the bundled
//! Inter lacks, loaded from the person's own folder instead of being built into the program
//! (a CJK font is ten megabytes or more, and the program is near its size limit).
//!
//! Put `.ttf`, `.otf` or `.ttc` files in `%APPDATA%\KoperCAD\fonts` (no admin rights);
//! `scripts/install-font-pack.ps1` fetches Noto Sans SC (SIL Open Font License) there when the
//! person runs it. The program itself never downloads a font. Files that are not fonts are
//! skipped, and with no folder or no files nothing changes.

use novo_theme::fonts::PackFont;
use std::path::{Path, PathBuf};

/// Most files read, and the largest one, so a stray folder cannot fill memory.
const MAX_FILES: usize = 8;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// `%APPDATA%\KoperCAD\fonts`.
pub fn dir() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join("fonts"),
    )
}

/// The fonts in the pack folder, in file name order.
pub fn load() -> Vec<PackFont> {
    dir().map(|d| load_from(&d)).unwrap_or_default()
}

/// The fonts in `folder` (`.ttf`, `.otf`, `.ttc`; at most eight, each under 64 MB).
pub fn load_from(folder: &Path) -> Vec<PackFont> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"))
        })
        .collect();
    files.sort();
    let mut out = Vec::new();
    for path in files {
        if out.len() >= MAX_FILES {
            break;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_BYTES {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if !novo_theme::fonts::is_usable_font(&bytes) {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push(PackFont { name, bytes });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_font_files_are_loaded_in_name_order() {
        let dir = tempfile::tempdir().unwrap();
        let inter = include_bytes!("../../novo-theme/assets/fonts/Inter-Regular.ttf");
        std::fs::write(dir.path().join("b.ttf"), inter).unwrap();
        std::fs::write(dir.path().join("a.OTF"), inter).unwrap();
        std::fs::write(dir.path().join("broken.ttf"), b"nope").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"hello").unwrap();
        let fonts = load_from(dir.path());
        let names: Vec<_> = fonts.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["a.OTF", "b.ttf"]);
        assert!(load_from(&dir.path().join("missing")).is_empty());
    }
}
