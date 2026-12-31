//! Plate drawing export: the mounting plate (and door sheet) of the
//! enclosure shown in the Cabinet canvas, as one PDF with the drill table
//! (novo-layout `plate_documents`, novo-pdf `export_plate_pdf`). It goes
//! next to the project file as `<project> <enclosure> plate.pdf`, or into
//! `<Documents>\KoperCAD` for a project with no file yet, and follows the
//! same replace rules as the project PDF.

use std::path::PathBuf;

use novo_layout::model::{drill_plan, plate_documents};
use novo_layout::plate_drawing::PlateDocument;

use super::pdf::{replaceable_dxf_path, replaceable_path, write_replacing};
use super::{Level, NovoApp, projects_dir};

impl NovoApp {
    /// Exports the plate drawing of the enclosure selected in the Cabinet
    /// canvas. Says why when there is nothing to export.
    fn plate_sheets(&mut self) -> Option<(String, String, Vec<PlateDocument>)> {
        let (name, location) = self.plate_enclosure()?;
        let docs = {
            // The plate of the machine as the current choice is drilled.
            let project = self.machine()?;
            novo_layout::model::panel_enclosure(&project, &location)
                .and_then(|s| plate_documents(&project, s.id))
        };
        let Some((docs, _table)) = docs else {
            self.message(
                Level::Warning,
                format!("{location} has no mounting plate yet; set its size in the Cabinet"),
            );
            return None;
        };
        Some((name, location.to_string(), docs))
    }

    /// The project name and the tag of the enclosure whose plate is exported:
    /// the one shown in the Cabinet, else the only one with a plate. Says why
    /// when there is none.
    fn plate_enclosure(&mut self) -> Option<(String, novo_core::DeviceTag)> {
        let name = self.project_name()?;
        let location = match self.cabinet.location.clone() {
            Some(location) => location,
            None => {
                // Not in the Cabinet: take the only enclosure that has a plate,
                // as the command line does.
                let only = self.backend.document().and_then(|doc| {
                    let mut with_plate = doc
                        .project()
                        .structures()
                        .filter(|s| s.enclosure && s.plate.is_some());
                    let first = with_plate.next()?;
                    with_plate
                        .next()
                        .is_none()
                        .then(|| novo_layout::model::panel_of(&first.tag))
                });
                let Some(only) = only else {
                    self.message(
                        Level::Warning,
                        "Open the Cabinet and pick an enclosure first",
                    );
                    return None;
                };
                only
            }
        };
        Some((name, location))
    }

    /// Exports the plate drawing of the enclosure selected in the Cabinet
    /// canvas. Says why when there is nothing to export.
    pub(super) fn export_plate_pdf(&mut self) -> Option<PathBuf> {
        let (name, location, docs) = self.plate_sheets()?;
        let file_name = super::workshop::clean(&format!("{name} {location} plate.pdf"));
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let dir = match file.as_ref().and_then(|f| f.parent()) {
            Some(dir) => dir.to_owned(),
            None => {
                let Some(dir) = projects_dir() else {
                    self.message(Level::Error, "Could not find the Documents folder");
                    return None;
                };
                dir
            }
        };
        let path = replaceable_path(&dir.join(file_name));
        let replaced = path.exists();
        let bytes = novo_pdf::plate::export_plate_pdf(&docs, &name);
        match write_replacing(&path, &bytes) {
            Ok(()) => {
                let verb = if replaced { "Replaced" } else { "Exported" };
                self.message_file(format!("{verb} {}", path.display()), &path);
                self.wb.exports.last = Some(path.clone());
                Some(path)
            }
            Err(e) => {
                self.message(
                    Level::Error,
                    format!("Could not export the plate drawing: {e}"),
                );
                None
            }
        }
    }

    /// The same plate drawing as DXF for a CNC or the panel builder's CAD:
    /// `<project> <enclosure> plate.dxf`, then `... plate 2.dxf` for the
    /// next sheet (the door). An earlier DXF of ours is replaced; one a CAD
    /// program saved since is kept and the new file gets `(2)`. Returns the
    /// first file.
    pub(super) fn export_plate_dxf(&mut self) -> Option<PathBuf> {
        let (name, location, docs) = self.plate_sheets()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let dir = match file.as_ref().and_then(|f| f.parent()) {
            Some(dir) => dir.to_owned(),
            None => {
                let Some(dir) = projects_dir() else {
                    self.message(Level::Error, "Could not find the Documents folder");
                    return None;
                };
                dir
            }
        };
        // What was written, for one message naming every sheet: the last of two messages
        // alone named the second sheet, which is not the mounting plate (CHW-135).
        let mut written: Vec<(PathBuf, &str)> = Vec::new();
        let mut all_replaced = true;
        let mut failed = None;
        for (n, doc) in docs.iter().enumerate() {
            let suffix = if n == 0 {
                String::new()
            } else {
                format!(" {}", n + 1)
            };
            let file_name = super::workshop::clean(&format!("{name} {location} plate{suffix}.dxf"));
            let path = replaceable_dxf_path(&dir.join(file_name));
            let replaced = path.exists();
            let text = novo_interop::dxf::write_dxf(&novo_interop::plate::plate_dxf(doc));
            if let Err(e) = write_replacing(&path, text.as_bytes()) {
                failed = Some(e);
                break;
            }
            all_replaced &= replaced;
            written.push((path, &doc.surface));
        }
        let error = failed.map(|e| format!("Could not export the plate DXF: {e}"));
        let Some((first, _)) = written.first() else {
            self.message(Level::Error, error?);
            return None;
        };
        let first = first.clone();
        // "Replaced" only when every sheet written took the place of an earlier one.
        let verb = if all_replaced { "Replaced" } else { "Exported" };
        let text = match written.as_slice() {
            [(one, _)] => format!("{verb} {}", one.display()),
            sheets => {
                let names: Vec<String> = sheets
                    .iter()
                    .map(|(path, surface)| {
                        let file = path.file_name().unwrap_or_default().to_string_lossy();
                        format!("{file} ({})", surface.to_lowercase())
                    })
                    .collect();
                let folder = first.parent().unwrap_or(&first).display().to_string();
                format!("{verb} {} in {folder}", names.join(" and "))
            }
        };
        for (path, _) in written.iter().skip(1) {
            self.record_output(path, &text);
        }
        self.message_file(text, &first);
        // After the success line, so the status ends on the sheet that is missing.
        if let Some(error) = error {
            self.message(Level::Error, error);
        }
        self.wb.exports.last = Some(first.clone());
        Some(first)
    }

    /// The hand drilling plan of the shown enclosure as an A4 PDF for the
    /// bench: `<project> <enclosure> drill plan.pdf`, next to the project
    /// file. Says why when there is nothing to drill.
    pub(super) fn export_drill_plan_pdf(&mut self) -> Option<PathBuf> {
        let (name, location) = self.plate_enclosure()?;
        let plan = {
            let project = self.machine()?;
            novo_layout::model::panel_enclosure(&project, &location)
                .and_then(|s| drill_plan(&project, s.id, &name))
        };
        let Some(plan) = plan else {
            self.message(
                Level::Warning,
                format!("{location} has no mounting plate yet; set its size in the Cabinet"),
            );
            return None;
        };
        if plan.sheets.is_empty() {
            self.message(
                Level::Warning,
                format!(
                    "Nothing to drill on {location} yet: place devices that have a hole pattern, or add a rail"
                ),
            );
            return None;
        }
        // The chosen enclosure's article is part of the name, so plans of
        // different enclosures never overwrite each other.
        let article = {
            let project = self.machine()?;
            novo_layout::model::panel_enclosure(&project, &location)
                .map(|s| novo_layout::spec::EnclosureSpec::read(&s.properties).article)
                .unwrap_or_default()
        };
        let file_name = super::workshop::clean(&if article.is_empty() {
            format!("{name} {location} drill plan.pdf")
        } else {
            format!("{name} {location} {article} drill plan.pdf")
        });
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let dir = match file.as_ref().and_then(|f| f.parent()) {
            Some(dir) => dir.to_owned(),
            None => {
                let Some(dir) = projects_dir() else {
                    self.message(Level::Error, "Could not find the Documents folder");
                    return None;
                };
                dir
            }
        };
        let path = replaceable_path(&dir.join(file_name));
        let replaced = path.exists();
        let bytes = novo_pdf::drill_plan::export_drill_plan_pdf(&plan);
        match write_replacing(&path, &bytes) {
            Ok(()) => {
                let verb = if replaced { "Replaced" } else { "Exported" };
                self.message_file(format!("{verb} {}", path.display()), &path);
                self.wb.exports.last = Some(path.clone());
                Some(path)
            }
            Err(e) => {
                self.message(
                    Level::Error,
                    format!("Could not export the drill plan: {e}"),
                );
                None
            }
        }
    }
}
