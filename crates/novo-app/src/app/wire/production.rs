//! Wire production in the app (novo-reports `wirecut`): the cut list a wire
//! machine or a wireman works from, written next to the project.
//!
//! Cabinet > Routes > Export wire cut, File > Export production, or Ctrl+K "export wire
//! cut". The CSV is the generic job file (one row per wire: cut length,
//! cross-section, colour, strip lengths, ferrules, labels), semicolon
//! separated with a byte order mark as Excel in a decimal comma locale opens
//! it. The workbook also holds the wire stock, the ferrules to order and the
//! duct fill. Only a file this export wrote is replaced; anything else
//! takes the next free name.

use std::path::{Path, PathBuf};

use novo_core::StructureId;
use novo_interop::dxf::write_dxf;
use novo_reports::{CsvOptions, Report, WireCut, wire_cut_csv, wire_cut_jobs};

use crate::app::Level;
use crate::app::NovoApp;
use crate::app::flags::wiring::{JobRetry, job};
use crate::app::pdf::write_replacing;
use crate::app::sheets::{hash, ours_or_free};

impl NovoApp {
    /// Writes the wire-cut job file (CSV) next to the project.
    pub(in crate::app) fn export_wire_cut(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let path = ours_or_free(
            &dir,
            &format!("{stem} wire cut"),
            "csv",
            &self.wb.exports.sheets,
        );
        self.export_wire_cut_to(&path)
    }

    /// Writes the job file to `path`.
    pub fn export_wire_cut_to(&mut self, path: &Path) -> Option<PathBuf> {
        let project = self.machine()?;
        let jobs = wire_cut_jobs(&project);
        if jobs.is_empty() {
            self.message(Level::Info, "No wires to cut yet: connect two device pins");
            return None;
        }
        let options = CsvOptions {
            delimiter: ';',
            ..CsvOptions::default()
        };
        let text = wire_cut_csv(&jobs, &options);
        let written = self.write_production(
            path,
            text.as_bytes(),
            &format!("{} wires", novo_reports::wire_pieces(&jobs)),
            (job::WIRE_CUT, JobRetry::WireCut),
        );
        if written.is_some() {
            self.learn_signal("wire_cut_exported");
        }
        written
    }

    /// Writes the whole wire production report as a workbook.
    pub(in crate::app) fn export_wire_production(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let path = ours_or_free(
            &dir,
            &format!("{stem} wire production"),
            "xlsx",
            &self.wb.exports.sheets,
        );
        self.export_wire_production_to(&path)
    }

    /// Writes the workbook to `path`.
    pub fn export_wire_production_to(&mut self, path: &Path) -> Option<PathBuf> {
        let project = self.machine()?;
        let report = WireCut.generate(&project);
        if report.sections.is_empty() {
            self.message(Level::Info, "No wires to cut yet: connect two device pins");
            return None;
        }
        let report = novo_reports::i18n::translate_output(&report, &self.report_translator());
        match novo_reports::xlsx_bytes(&[&report]) {
            Ok(bytes) => self.write_production(
                path,
                &bytes,
                "wire production",
                (job::WIRE_PRODUCTION, JobRetry::WireProduction),
            ),
            Err(e) => {
                self.wiring_job_flag(
                    job::WIRE_PRODUCTION,
                    true,
                    "Wire production not exported",
                    &e.to_string(),
                    JobRetry::WireProduction,
                );
                None
            }
        }
    }

    /// Writes the wiring plan of a panel's plate as DXF next to the project:
    /// plate, ducts with their fill, devices, every route and the wire table.
    pub(in crate::app) fn export_wiring_dxf(&mut self, structure: StructureId) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let project = self.backend.document()?.project();
        let tag = project
            .get::<novo_core::Structure>(structure)
            .map(|s| s.tag.to_string())
            .unwrap_or_default();
        let Some(drawing) = novo_interop::wiring::wiring_dxf(project, structure) else {
            self.message(Level::Info, "Set the size of the mounting plate first");
            return None;
        };
        let path = ours_or_free(
            &dir,
            &format!("{stem} wiring {}", tag.trim_start_matches('+')),
            "dxf",
            &self.wb.exports.sheets,
        );
        let text = write_dxf(&drawing);
        self.write_production(
            &path,
            text.as_bytes(),
            "wiring plan",
            (job::WIRING_DXF, JobRetry::WiringDxf(structure)),
        )
    }

    /// Writes the front elevation of a multi-section cabinet as DXF next to the project: the
    /// sections side by side with their tags, sizes and a dimension chain.
    pub(in crate::app) fn export_lineup_dxf(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let project = self.backend.document()?.project();
        let Some(drawing) = novo_interop::elevation::lineup_elevation_dxf(project) else {
            self.message(
                Level::Info,
                "A lineup needs two or more cabinet sections with a mounting plate",
            );
            return None;
        };
        let path = ours_or_free(
            &dir,
            &format!("{stem} lineup front"),
            "dxf",
            &self.wb.exports.sheets,
        );
        let text = write_dxf(&drawing);
        self.write_production(
            &path,
            text.as_bytes(),
            "lineup front view",
            (job::LINEUP_DXF, JobRetry::LineupDxf),
        )
    }

    /// Writes the front elevation of a multi-section cabinet as one A3 PDF sheet next to the
    /// project, at a standard scale.
    /// The front elevation PDF of the open project's lineup, `None` when it has fewer than two
    /// cabinet sections with a mounting plate.
    pub(in crate::app) fn lineup_front_pdf(&self, stem: &str) -> Option<Vec<u8>> {
        let project = self.backend.document()?.project();
        let sections = novo_interop::elevation::sections(project)?;
        let sections: Vec<_> = sections
            .into_iter()
            .map(|s| novo_pdf::lineup::LineupSection {
                tag: s.tag,
                width: s.width,
                height: s.height,
                from_plate: s.from_plate,
                has_door: s.has_door,
                door_devices: s
                    .door_devices
                    .into_iter()
                    .map(|d| novo_pdf::lineup::LineupDoorDevice {
                        label: d.label,
                        x: d.x,
                        y: d.y,
                        w: d.w,
                        h: d.h,
                    })
                    .collect(),
            })
            .collect();
        Some(novo_pdf::lineup::export_lineup_pdf(&sections, stem))
    }

    pub(in crate::app) fn export_lineup_pdf(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.export_base()?;
        let Some(bytes) = self.lineup_front_pdf(&stem) else {
            self.message(
                Level::Info,
                "A lineup needs two or more cabinet sections with a mounting plate",
            );
            return None;
        };
        let path = ours_or_free(
            &dir,
            &format!("{stem} lineup front"),
            "pdf",
            &self.wb.exports.sheets,
        );
        self.write_production(
            &path,
            &bytes,
            "lineup front view",
            (job::LINEUP_PDF, JobRetry::LineupPdf),
        )
    }

    /// The wiring plan of the panel the Cabinet shows (Ctrl+K).
    pub(in crate::app) fn export_wiring_dxf_of_panel(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let structure = self
            .cabinet
            .location
            .as_ref()
            .and_then(|l| novo_layout::model::panel_enclosure(project, l))
            .map(|s| s.id);
        match structure {
            Some(s) => {
                self.export_wiring_dxf(s);
            }
            None => self.message(Level::Info, "Open a cabinet in the Cabinet view first"),
        }
    }

    /// Adds the wire production page, so the PDF export prints the cut
    /// list, wire stock, ferrules and duct fill with the drawing.
    pub(in crate::app) fn add_wire_production_page(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let spec = match novo_reports::generated_page_spec(doc.project(), WireCut::ID) {
            Ok(spec) => spec,
            Err(why) => {
                self.message(Level::Info, why);
                return;
            }
        };
        match doc.transact("Wire production page", |tx| {
            novo_reports::add_generated_pages(tx, std::slice::from_ref(&spec))
        }) {
            Ok(((), changes)) => {
                self.job_clear(job::PRODUCTION_PAGE);
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("Added page {} {}", spec.name, spec.title),
                );
            }
            Err(e) => self.wiring_job_flag(
                job::PRODUCTION_PAGE,
                true,
                "Wire production page not added",
                &e.to_string(),
                JobRetry::ProductionPage,
            ),
        }
    }

    fn write_production(
        &mut self,
        path: &Path,
        bytes: &[u8],
        what: &str,
        job: (&'static str, JobRetry),
    ) -> Option<PathBuf> {
        let replaced = path.exists();
        match write_replacing(path, bytes) {
            Ok(()) => {
                self.job_clear(job.0);
                self.wb.exports.sheets.insert(path.to_owned(), hash(bytes));
                let verb = if replaced { "Replaced" } else { "Exported" };
                self.message_file(format!("{verb} {what}: {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.wiring_job_flag(
                    job.0,
                    true,
                    "File not written",
                    &format!("{}: {e}", path.display()),
                    job.1,
                );
                None
            }
        }
    }
}
