//! The practice CAD file of the "Find a part" lesson: a plain box we made, so
//! the import can be learned with no maker account and no internet.

use std::path::PathBuf;

use novo_parts::PartKey;

use super::{PartsWindow, Waiting};

/// The lesson that offers the file.
pub(super) const LESSON: &str = "parts-library";
/// The part the file is for. The name carries the order number, so it passes
/// the same check as a download.
const ORDER_NUMBER: &str = "3RT2016-1AP01";
const FILE_NAME: &str = "3RT2016-1AP01-practice.stp";
const FILE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/lessons/parts-library/3RT2016-1AP01-practice.stp"
));

impl PartsWindow {
    /// Only in the lesson, and never over a file the part already has.
    pub(super) fn offers_practice_file(&self, key: &PartKey) -> bool {
        self.practice
            && !self.in_library(key)
            && self
                .catalog
                .get(key)
                .is_some_and(|p| p.order_number == ORDER_NUMBER)
    }

    /// Writes the file beside the user's parts catalog (a profile folder, no
    /// admin rights) and takes it in as a dropped file.
    pub(super) fn use_practice_file(&mut self, key: &PartKey) -> Result<(), String> {
        let path = self.write_practice_file()?;
        self.selected = Some(key.clone());
        self.import = None;
        self.wait_for(Waiting::Dropped(vec![path]));
        Ok(())
    }

    fn write_practice_file(&self) -> Result<PathBuf, String> {
        let dir = self
            .catalog_path
            .as_ref()
            .and_then(|p| p.parent())
            .ok_or("there is no profile folder to write the practice file in")?
            .join("lesson-files");
        let path = dir.join(FILE_NAME);
        std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&path, FILE))
            .map_err(|e| format!("Could not write the practice file: {e}"))?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use novo_parts::{Catalog, LocalLibrary, SourceTable};

    use super::*;

    #[test]
    fn the_practice_file_is_offered_in_the_lesson_and_imports_without_a_maker_account() {
        let dir = tempfile::tempdir().unwrap();
        let mut win = PartsWindow::new(
            Catalog::starter(),
            Some(LocalLibrary::at(dir.path().join("lib"))),
            SourceTable::builtin(),
        );
        win.downloads = None;
        win.catalog_path = Some(dir.path().join("parts.json"));
        let key = win
            .catalog
            .parts()
            .iter()
            .find(|p| p.order_number == ORDER_NUMBER)
            .unwrap()
            .key();
        assert!(!win.offers_practice_file(&key), "not outside the lesson");
        win.practice = true;
        assert!(win.offers_practice_file(&key));

        win.selected = Some(key.clone());
        let file = win.write_practice_file().unwrap();
        win.drop_on_target(&file);
        let done = win
            .import
            .as_mut()
            .unwrap()
            .wait_read(std::time::Duration::from_secs(20));
        for p in done.into_iter().flat_map(|d| d.changed) {
            win.catalog.upsert(p);
        }
        let imp = win.import.as_ref().unwrap();
        assert!(
            matches!(imp.phase, super::super::import::Phase::Done(_)),
            "{:?}",
            imp.phase
        );
        assert!(win.in_library(&key));
        assert!(!win.offers_practice_file(&key), "not twice");
    }

    /// The box has the catalog size, so importing it changes no dimension.
    #[test]
    fn the_practice_box_has_the_size_of_the_contactor() {
        let text = std::str::from_utf8(FILE).unwrap();
        assert!(novo_interop::part3d::read_body(text).is_ok());
        let found = novo_interop::part3d::measure_step(text).unwrap();
        assert_eq!(found.size_mm, [75.0, 45.0, 55.0]);
    }
}
