//! Safety function report export (Check > Safety functions > Export report):
//! the rated project functions as a PDF beside the project file.

use novo_checks::safety::{functions, rate};
use novo_core::Project;
use novo_pdf::{ReportFileFormat, ReportPdfOptions};
use novo_reports::location_text;
use novo_reports::safety::{
    BlockRow, FunctionRow, SafetyReportInput, safety_report, safety_sheets,
};

use crate::app::commissioning::report_path_for;
use crate::app::pdf::write_replacing;
use crate::app::{Level, NovoApp, projects_dir};

/// The report input for the project's stored safety functions.
pub(in crate::app) fn report_input(project: &Project, name: &str) -> SafetyReportInput {
    let functions = functions(project)
        .iter()
        .map(|f| {
            let rating = rate(project, f);
            FunctionRow {
                name: f.name.clone(),
                required: rating.required.to_string(),
                achieved: rating.total.as_ref().map(|t| t.pl.to_string()),
                pfhd: rating.total.as_ref().map(|t| t.pfhd),
                met: rating.met(),
                risk: format!("{} {} {}", f.severity, f.frequency, f.avoidance),
                duty: format!(
                    "{} days, {} h per day, cycle {} s: {:.0} operations per year",
                    f.days,
                    f.hours,
                    f.cycle_s,
                    f.nop()
                ),
                blocks: rating
                    .blocks
                    .iter()
                    .zip(&f.blocks)
                    .map(|(b, block)| BlockRow {
                        dc_percent: block.dc_percent,
                        ccf: block.ccf,
                        drawn_at: b
                            .devices
                            .iter()
                            .flat_map(|&d| project.cross_references(d))
                            .map(|r| location_text(&r.location))
                            .fold(Vec::new(), |mut v, t| {
                                if !v.contains(&t) {
                                    v.push(t);
                                }
                                v
                            }),
                        sources: b.devices.iter().map(|&d| d.into()).collect(),
                        role: b.role.label().to_owned(),
                        name: b.name.clone(),
                        category: block.category.clone(),
                        devices: block
                            .channel1
                            .iter()
                            .chain(&block.channel2)
                            .filter_map(|p| p.device.clone())
                            .collect(),
                        mttfd_years: b.result.as_ref().map(|r| r.mttfd_years),
                        dc: b.result.as_ref().map(|r| format!("{:?}", r.dc)),
                        pfhd: b.result.as_ref().map(|r| r.pfhd),
                        pl: b.result.as_ref().map(|r| r.pl.to_string()),
                        notes: b.binding.clone(),
                    })
                    .collect(),
            }
        })
        .collect();
    SafetyReportInput {
        project_name: name.to_owned(),
        functions,
    }
}

impl NovoApp {
    /// Writes the safety report as a PDF next to the project file.
    pub(in crate::app) fn export_safety_report(&mut self) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        if self.refuse_empty_report("safety report") {
            return None;
        }
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "safety",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return None;
        };
        self.write_safety_report(&path)
    }

    /// Writes one sheet per safety function as a PDF next to the project file.
    pub(in crate::app) fn export_safety_sheets(&mut self) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        if self.refuse_empty_report("safety sheets file") {
            return None;
        }
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "safety sheets",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return None;
        };
        self.write_safety_pdf(&path, true)
    }

    pub(in crate::app) fn write_safety_report(
        &mut self,
        path: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        self.write_safety_pdf(path, false)
    }

    pub(in crate::app) fn write_safety_pdf(
        &mut self,
        path: &std::path::Path,
        sheets: bool,
    ) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let project = self.backend.document()?.project();
        let input = report_input(project, &name);
        let report = if sheets {
            safety_sheets(&input)
        } else {
            safety_report(&input)
        };
        let options = ReportPdfOptions {
            title: format!(
                "{name}, safety function {}",
                if sheets { "sheets" } else { "report" }
            ),
            language: self.report_translator(),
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
                self.message(Level::Error, format!("Could not export the report: {e}"));
                None
            }
        }
    }
}
