//! Export of the IEC 61439 assembly sheet as a PDF beside the project file.

use novo_checks::assembly::analysis::{analyse, routine_rows};
use novo_checks::assembly::store;
use novo_pdf::{ReportFileFormat, ReportPdfOptions};
use novo_reports::assembly_doc::{UnitRoutine, assembly_report};

use crate::app::commissioning::report_path_for;
use crate::app::pdf::write_replacing;
use crate::app::{Level, NovoApp, projects_dir};

impl NovoApp {
    /// Writes the assembly sheet: every unit with a routine record, or the
    /// unit named in the window when none has one yet.
    pub(in crate::app) fn export_assembly_doc(&mut self, unit: &str) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "assembly 61439",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return None;
        };
        self.write_assembly_doc(&path, unit)
    }

    pub(in crate::app) fn write_assembly_doc(
        &mut self,
        path: &std::path::Path,
        unit: &str,
    ) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let project = self.backend.document()?.project();
        let heat_now = super::heat_now(self.wb.engineering.calculations.as_ref(), project);
        let a = analyse(project, heat_now.as_deref());
        let mut names = store::routine_units(project);
        if names.is_empty() && !unit.trim().is_empty() {
            names.push(unit.trim().to_owned());
        }
        let units: Vec<UnitRoutine<'_>> = names
            .iter()
            .map(|u| UnitRoutine {
                unit: u.clone(),
                rows: routine_rows(project, u),
                un_v: a.ratings.number("un"),
                ina_a: a.ratings.number("ina"),
                project_name: &name,
            })
            .collect();
        let report = assembly_report(&a, &units);
        let language = self.report_translator();
        let options = ReportPdfOptions {
            title: format!("{name}, {}", language.tr("IEC 61439 assembly documents")),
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
                self.message(Level::Error, format!("Could not export the sheet: {e}"));
                None
            }
        }
    }
}
