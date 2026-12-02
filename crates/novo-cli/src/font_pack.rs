//! The optional font pack for PDFs: the `.ttf`, `.otf` and `.ttc` files in
//! `<data folder>/KoperCAD/fonts`, the folder the app reads (installed with
//! `scripts/install-font-pack.ps1`, no admin rights). With the pack, a PDF line
//! that the bundled Inter lacks (Chinese, Japanese, Korean) is set in a pack
//! font, as in the app. With no folder or no files nothing changes.

use std::path::{Path, PathBuf};
use std::sync::Once;

/// Same limits as the app: at most eight files, each under 64 MB.
const MAX_FILES: usize = 8;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The data folder name; the app's `DATA_DIR_NAME`.
const DATA_DIR_NAME: &str = "KoperCAD";

/// `<data folder>/KoperCAD/fonts`.
pub(crate) fn dir() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(DATA_DIR_NAME)
            .join("fonts"),
    )
}

/// The font files in `folder`, in file name order.
pub(crate) fn read(folder: &Path) -> Vec<Vec<u8>> {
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
    files
        .into_iter()
        .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES))
        .filter_map(|p| std::fs::read(p).ok())
        .take(MAX_FILES)
        .collect()
}

/// Hands the pack to the PDF writer, once per run.
pub(crate) fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Some(folder) = dir() {
            let fonts = read(&folder);
            if !fonts.is_empty() {
                novo_pdf::set_fallback_fonts(fonts);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_font_files_are_read_in_name_order_and_a_missing_folder_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("b.ttf"), b"two").unwrap();
        std::fs::write(dir.path().join("a.OTF"), b"one").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"no").unwrap();
        let fonts = read(dir.path());
        assert_eq!(fonts, vec![b"one".to_vec(), b"two".to_vec()]);
        assert!(read(&dir.path().join("missing")).is_empty());
    }
}
