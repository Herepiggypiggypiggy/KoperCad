//! Spreadsheet export in the app (novo-interop `sheets`): File > Export
//! spreadsheet writes the devices, terminals, wires and cables to one
//! `.xlsx` next to the project; the CSV variant writes one file per table.
//! Edit in Excel, then bring it back with the import dialog.
//!
//! Like the PDF, a saved project's export goes next to its file and takes
//! its name (`Plant 2.novo` gives `Plant 2 sheets.xlsx`). Only a file this
//! export wrote is replaced (an `.xlsx` that reads back as an export, a CSV
//! that starts with the `Id` column); anything else takes the next free
//! name, so the user's own files are never overwritten.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use novo_interop::sheets::{CsvOptions, export_project, to_csv, xlsx_bytes};

use super::pdf::write_replacing;
use super::{Level, NovoApp};

impl NovoApp {
    /// Directory and file stem for exports of the open project.
    pub(super) fn export_base(&mut self) -> Option<(PathBuf, String)> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        match file {
            Some(file) if self.chosen_output_folder().is_some() => {
                let stem = file
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Some((self.chosen_output_folder()?, stem))
            }
            Some(file) => {
                let stem = file
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Some((file.parent()?.to_owned(), stem))
            }
            None => {
                let Some(dir) = self.default_output_dir() else {
                    self.job_fail(
                        "export.spreadsheet",
                        "Spreadsheet export failed",
                        Level::Error,
                        "Could not find the Documents folder",
                    );
                    return None;
                };
                let stem = Path::new(&super::project_file_name(&name))
                    .with_extension("")
                    .to_string_lossy()
                    .into_owned();
                Some((dir, stem))
            }
        }
    }

    /// Exports the devices, terminals, wires and cables to one `.xlsx`.
    pub(super) fn export_spreadsheet(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let path = ours_or_free(
            &dir,
            &format!("{stem} sheets"),
            "xlsx",
            &self.wb.exports.sheets,
        );
        self.export_spreadsheet_to(&path)
    }

    /// Exports to `path`.
    pub fn export_spreadsheet_to(&mut self, path: &Path) -> Option<PathBuf> {
        let replaced = path.exists();
        let book = export_project(self.backend.document()?.project());
        let result = xlsx_bytes(&book)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                write_replacing(path, &bytes).map_err(|e| e.to_string())?;
                Ok(hash(&bytes))
            });
        match result {
            Ok(h) => {
                self.wb.exports.sheets.insert(path.to_owned(), h);
                let verb = if replaced { "Replaced" } else { "Exported" };
                self.job_ok("export.spreadsheet");
                self.message_file(format!("{verb} {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail(
                    "export.spreadsheet",
                    "Spreadsheet export failed",
                    Level::Error,
                    format!("Could not export the spreadsheet: {e}"),
                );
                None
            }
        }
    }

    /// Exports each table as its own CSV file (`<stem> Devices.csv`, ...),
    /// semicolon separated with a byte order mark, as Excel in a decimal
    /// comma locale opens them.
    pub(super) fn export_spreadsheet_csv(&mut self) -> Vec<PathBuf> {
        let Some((dir, stem)) = self.export_base() else {
            return Vec::new();
        };
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let book = export_project(doc.project());
        let options = CsvOptions {
            delimiter: ';',
            ..CsvOptions::default()
        };
        let mut written = Vec::new();
        for table in &book.tables {
            let name = format!("{stem} {}", table.kind.name());
            let path = ours_or_free(&dir, &name, "csv", &self.wb.exports.sheets);
            let text = to_csv(table, &options);
            match write_replacing(&path, text.as_bytes()) {
                Ok(()) => {
                    self.wb
                        .exports
                        .sheets
                        .insert(path.clone(), hash(text.as_bytes()));
                    written.push(path);
                }
                Err(e) => {
                    self.job_fail_at(
                        "export.spreadsheet",
                        "Spreadsheet export failed",
                        Level::Error,
                        format!("Could not write {}: {e}", path.display()),
                        &path,
                    );
                    return written;
                }
            }
        }
        if let Some(last) = written.last() {
            self.message_file(
                format!(
                    "Exported {} CSV files to {}",
                    written.len(),
                    last.parent().unwrap_or(&dir).display()
                ),
                last,
            );
            self.wb.exports.last = Some(last.clone());
        }
        written
    }
}

pub(super) fn hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// `<dir>/<base>.<ext>` when free or still exactly what we wrote, else the
/// first such of `<base> 2.<ext>`, `<base> 3.<ext>`...
pub(super) fn ours_or_free(
    dir: &Path,
    base: &str,
    ext: &str,
    written: &BTreeMap<PathBuf, u64>,
) -> PathBuf {
    let mut n = 1;
    loop {
        let name = if n == 1 {
            format!("{base}.{ext}")
        } else {
            format!("{base} {n}.{ext}")
        };
        let path = dir.join(name);
        let untouched = written
            .get(&path)
            .is_some_and(|h| std::fs::read(&path).is_ok_and(|b| hash(&b) == *h));
        if !path.exists() || untouched {
            return path;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_export_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let mut written = BTreeMap::new();
        let first = dir.path().join("Plant sheets.xlsx");
        // Not ours (or from an earlier session): keep it, take the next name.
        std::fs::write(&first, b"someone's file").unwrap();
        let next = ours_or_free(dir.path(), "Plant sheets", "xlsx", &written);
        assert_eq!(next, dir.path().join("Plant sheets 2.xlsx"));
        // Ours and untouched: replaced.
        std::fs::write(&next, b"export").unwrap();
        written.insert(next.clone(), hash(b"export"));
        assert_eq!(
            ours_or_free(dir.path(), "Plant sheets", "xlsx", &written),
            next
        );
        // The user edits and saves it: the next export goes beside it.
        std::fs::write(&next, b"export, edited").unwrap();
        assert_eq!(
            ours_or_free(dir.path(), "Plant sheets", "xlsx", &written),
            dir.path().join("Plant sheets 3.xlsx")
        );
    }
}
