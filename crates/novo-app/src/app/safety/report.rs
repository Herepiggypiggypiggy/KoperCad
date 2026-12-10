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

/// What a function states about stopping, one sentence; empty when it states
/// nothing (kind other and no category).
pub(in crate::app) fn stop_text(f: &novo_checks::safety::SafetyFunction) -> String {
    if f.kind == "other" && f.stop_category.is_none() {
        return String::new();
    }
    let kind = match f.kind.as_str() {
        "estop" => "Emergency stop",
        "protective" => "Protective stop",
        _ => "Stop",
    };
    let category = f
        .stop_category
        .map_or("stop category not stated".to_owned(), |c| {
            format!("stop category {c}")
        });
    let delay = f
        .stop_delay_s
        .map_or(String::new(), |d| format!(", delay {d} s"));
    format!(
        "{kind}, {category}{delay}, {} reset, {}{}",
        if f.reset == "auto" {
            "automatic"
        } else {
            "manual"
        },
        if f.latching {
            "latching"
        } else {
            "not latching"
        },
        if f.restart_on_reset {
            ", restarts on reset"
        } else {
            ""
        }
    )
}

/// The report input for the project's stored safety functions.
pub(in crate::app) fn report_input(project: &Project, name: &str) -> SafetyReportInput {
    let functions = functions(project)
        .iter()
        .map(|f| {
            let rating = rate(project, f);
            FunctionRow {
                name: f.name.clone(),
                required: if rating.sil_route {
                    rating.required_sil.to_string()
                } else {
                    rating.required.to_string()
                },
                achieved: if rating.sil_route {
                    rating.sil_total.as_ref().map(|t| t.sil.to_string())
                } else {
                    rating.total.as_ref().map(|t| t.pl.to_string())
                },
                pfhd: if rating.sil_route {
                    rating.sil_total.as_ref().map(|t| t.pfh)
                } else {
                    rating.total.as_ref().map(|t| t.pfhd)
                },
                sil_route: rating.sil_route,
                stop: stop_text(f),
                stop_notes: rating
                    .stop
                    .iter()
                    .cloned()
                    .chain(rating.limited_by.iter().map(|t| format!("Limited by: {t}")))
                    .collect(),
                spec: f
                    .spec
                    .as_ref()
                    .map(|spec| {
                        let mut lines = novo_checks::safety_spec::lines(spec);
                        let sum = novo_checks::safety_response::sum(project, f);
                        lines.push((
                            "Response time from parts".to_owned(),
                            match sum.total_ms {
                                Some(t) => format!("{t:.0} ms (estimate, makers' data)"),
                                None => format!("not complete, {:.0} ms known", sum.known_ms),
                            },
                        ));
                        lines
                    })
                    .unwrap_or_default(),
                spec_notes: novo_checks::safety_spec::findings(project, f, &rating)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|x| x.text)
                    .collect(),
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
                    .enumerate()
                    .map(|(i, (b, block))| BlockRow {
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
                        pfhd: if rating.sil_route {
                            rating
                                .sil_blocks
                                .get(i)
                                .and_then(|r| r.as_ref())
                                .map(|r| r.pfh)
                        } else {
                            b.result.as_ref().map(|r| r.pfhd)
                        },
                        pl: if rating.sil_route {
                            rating
                                .sil_blocks
                                .get(i)
                                .and_then(|r| r.as_ref())
                                .map(|r| r.sil.to_string())
                        } else {
                            b.result.as_ref().map(|r| r.pl.to_string())
                        },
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
    /// Where a safety PDF of this kind goes: next to the project file, or in the projects folder.
    /// `None` when the project is empty or no folder is found (the person is told).
    pub(in crate::app) fn safety_export_path(
        &mut self,
        kind: &str,
        what: &str,
    ) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        if self.refuse_empty_report(what) {
            return None;
        }
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let path = report_path_for(
            kind,
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        );
        if path.is_none() {
            self.message(Level::Error, "Could not find the Documents folder");
        }
        path
    }

    /// Writes the safety report as a PDF next to the project file.
    pub(in crate::app) fn export_safety_report(&mut self) -> Option<std::path::PathBuf> {
        let path = self.safety_export_path("safety", "safety report")?;
        self.write_safety_report(&path)
    }

    /// Writes one sheet per safety function as a PDF next to the project file.
    pub(in crate::app) fn export_safety_sheets(&mut self) -> Option<std::path::PathBuf> {
        let path = self.safety_export_path("safety sheets", "safety sheets file")?;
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
        let title = format!(
            "{name}, safety function {}",
            if sheets { "sheets" } else { "report" }
        );
        self.write_report_output(path, &report, title, "the report")
    }

    /// Writes `report` as a PDF at `path` and tells the person.
    pub(in crate::app) fn write_report_output(
        &mut self,
        path: &std::path::Path,
        report: &novo_reports::ReportOutput,
        title: String,
        what: &str,
    ) -> Option<std::path::PathBuf> {
        let options = ReportPdfOptions {
            title,
            language: self.report_translator(),
            ..ReportPdfOptions::default()
        };
        let result = novo_pdf::report_bytes(report, ReportFileFormat::Pdf, &options)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_replacing(path, &bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.message(Level::Error, format!("Could not export {what}: {e}"));
                None
            }
        }
    }
}
