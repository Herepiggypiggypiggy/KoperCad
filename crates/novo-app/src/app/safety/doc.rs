//! The safety documentation pack, exported from Check > Safety functions:
//! the PDF pack (printed in the project's language, also written into the
//! handover package as file 12) and the KoperCAD safety exchange CSV
//! (export, import, parts data).
//!
//! Calculation aid and record keeping, never a certification. Risk
//! assessment, requirements and validation records are added to the pack
//! by their own lanes (`novo_checks::safety_doc::pack` is the place).

use novo_checks::safety::functions;
use novo_checks::safety_doc::exchange;
use novo_pdf::{ReportFileFormat, ReportPdfOptions};
use novo_reports::safety_doc::safety_doc_report;

use crate::app::commissioning::report_path_for;
use crate::app::pdf::write_replacing;
use crate::app::{Level, NovoApp, projects_dir};

impl NovoApp {
    /// Writes the pack as a PDF next to the project file.
    pub(in crate::app) fn export_safety_doc(&mut self) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "safety documentation",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return None;
        };
        self.write_safety_doc(&path)
    }

    pub(in crate::app) fn write_safety_doc(
        &mut self,
        path: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let project = self.backend.document()?.project();
        let pack = novo_checks::safety_doc::pack::read_pack(project);
        let report = safety_doc_report(&name, &pack);
        let language = self.report_translator();
        let options = ReportPdfOptions {
            title: format!("{name}, {}", language.tr("Safety documentation")),
            language,
            ..ReportPdfOptions::default()
        };
        let result = novo_pdf::report_bytes(&report, ReportFileFormat::Pdf, &options)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_replacing(path, &bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.message(Level::Error, format!("Could not export the pack: {e}"));
                None
            }
        }
    }

    pub(in crate::app) fn export_safety_exchange(&mut self) {
        let Some(name) = self.project_name() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let text = exchange::export(&functions(project));
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "safety exchange",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "csv",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return;
        };
        match write_replacing(&path, text.as_bytes()) {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), &path);
                self.wb.exports.last = Some(path);
            }
            Err(e) => self.message(Level::Error, format!("Could not export: {e}")),
        }
    }

    /// Reads an exchange file (replacing the functions it names, keeping the
    /// others) or a parts data file (setting values on matching parts).
    pub(in crate::app) fn import_safety_exchange(&mut self, parts: bool) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .set_title(if parts {
                "Parts data (CSV)"
            } else {
                "Safety exchange file (CSV)"
            })
            .add_filter("CSV", &["csv"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.message(Level::Error, format!("Could not read the file: {e}"));
                return;
            }
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let mut list = functions(project);
        let summary = if parts {
            match exchange::apply_parts_data(&mut list, &text) {
                Ok(done) if done.updated == 0 => {
                    self.message(Level::Warning, "No part matched the file; nothing changed");
                    return;
                }
                Ok(done) => format!(
                    "Set the values of {} parts{}",
                    done.updated,
                    if done.unmatched.is_empty() {
                        String::new()
                    } else {
                        format!("; no part for {}", done.unmatched.join(", "))
                    }
                ),
                Err(e) => {
                    self.message(Level::Error, e);
                    return;
                }
            }
        } else {
            match exchange::import(&text) {
                Ok(got) if got.functions.is_empty() => {
                    self.message(Level::Warning, got.problems.join("; "));
                    return;
                }
                Ok(got) => {
                    let n = got.functions.len();
                    for f in got.functions {
                        match list.iter_mut().find(|x| x.name == f.name) {
                            Some(slot) => {
                                // The exchange file carries no requirement text.
                                let spec = slot.spec.take();
                                *slot = f;
                                slot.spec = spec;
                            }
                            None => list.push(f),
                        }
                    }
                    format!(
                        "Imported {n} safety functions{}",
                        if got.problems.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; {} rows skipped ({})",
                                got.problems.len(),
                                got.problems[0]
                            )
                        }
                    )
                }
                Err(e) => {
                    self.message(Level::Error, e);
                    return;
                }
            }
        };
        if self.store_safety_functions(&list) {
            self.message(Level::Info, summary);
        }
        if let Some(w) = self.wb.engineering.safety.as_mut() {
            w.bound.dirty = false;
        }
    }
}
