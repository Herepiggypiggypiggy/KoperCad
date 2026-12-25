//! Files dropped on the drawing. What is done with one follows from its kind: a picture goes in
//! hand to be placed, a DXF drawing goes behind the page, a CSV file becomes a table on the page,
//! and a KoperCAD project offers its pages (or opens, when no project is open).
//!
//! Where the user finds it: drag a file from the file manager onto the drawing; while it is over
//! the window, a line says what will happen with it.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_symbols::page_table::Cells;

use super::workspace::Workspace;
use super::{Level, NovoApp};

/// What a dropped file is for the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Picture,
    Dxf,
    Table,
    Project,
}

/// The largest table file that is read: far more than fits on a sheet.
const MOST_TABLE: u64 = 1_000_000;

impl Kind {
    fn of(path: &Path) -> Option<Kind> {
        let extension = path.extension()?.to_str()?.to_lowercase();
        Some(match extension.as_str() {
            "png" | "jpg" | "jpeg" => Kind::Picture,
            "dxf" => Kind::Dxf,
            "csv" | "tsv" => Kind::Table,
            "kopercad" => Kind::Project,
            _ => return None,
        })
    }

    fn promise(self, open: bool) -> &'static str {
        match self {
            Kind::Picture => "Drop to place this picture on the page",
            Kind::Dxf => "Drop to put this DXF drawing behind the page",
            Kind::Table => "Drop to make a table on the page of this file",
            Kind::Project if open => "Drop to choose pages of this project to insert",
            Kind::Project => "Drop to open this project",
        }
    }
}

fn cells_of(path: &Path) -> Result<Cells, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MOST_TABLE {
        return Err("the file is too large for a table on a page".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    // A spreadsheet in Windows writes one byte for each letter unless it is asked for UTF-8.
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|e| e.as_bytes().iter().map(|&b| char::from(b)).collect());
    let rows = novo_workflow::generate::csv_rows(&text);
    let cells = Cells::from_rows(rows);
    if cells.is_blank() {
        return Err("the file has no cells with something in them".into());
    }
    Ok(cells)
}

impl NovoApp {
    /// Whether a dropped file is for the drawing: a window that takes files of its own (parts,
    /// add-ons, a new cabinet) goes first.
    fn drawing_takes_files(&self) -> bool {
        !self.modal_open()
            && self.wb.parts_ui.window.is_none()
            && self.wb.addons.manager.is_none()
            && (!self.is_open() || self.workspace() == Workspace::Schematic)
    }

    pub(super) fn dropped_on_drawing(&mut self, ctx: &egui::Context) {
        let (over, dropped): (Option<PathBuf>, Option<PathBuf>) = ctx.input(|i| {
            let over = i.raw.hovered_files.iter().find_map(|f| f.path.clone());
            let dropped = (i.raw.dropped_files.iter())
                .map(|f| f.path().to_path_buf())
                .find(|p| Kind::of(p).is_some());
            (over, dropped)
        });
        if (over.is_none() && dropped.is_none()) || !self.drawing_takes_files() {
            return;
        }
        if let Some(kind) = over.as_deref().and_then(Kind::of) {
            let words = kind.promise(self.is_open());
            egui::Area::new(egui::Id::new("drop_file_hint"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.strong(words));
                });
        }
        if let Some(path) = dropped {
            self.take_file(&path);
        }
    }

    /// Does with the file at `path` what its kind asks for.
    pub(super) fn take_file(&mut self, path: &Path) {
        let open = self.is_open();
        match Kind::of(path) {
            Some(Kind::Project) if !open => self.open_path(path),
            None => {}
            Some(_) if !open => {
                self.message(
                    Level::Info,
                    "Open or make a project first, then drop the file",
                );
            }
            Some(_) if self.backend.is_read_only() => {
                self.message(Level::Info, "This project is open read-only");
            }
            Some(Kind::Project) => {
                self.insert_pages_from(path);
            }
            Some(Kind::Picture) => {
                self.insert_picture_from(path);
            }
            Some(Kind::Dxf) => {
                self.import_dxf_background_from(path);
            }
            Some(Kind::Table) => match cells_of(path) {
                Ok(cells) => self.open_table_with(cells),
                Err(why) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.refuse(Level::Error, format!("{name}: {why}"));
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn each_kind_of_file_goes_where_it_belongs() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        let csv = dir.path().join("motors.csv");
        std::fs::write(&csv, "Motor;kW\n-M1;5,5\n\"-M2; spare\";11\n").unwrap();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.take_file(&csv);
        d.frame();
        let win = d.app.wb.engineering.table.as_ref().unwrap();
        assert_eq!(win.table.cells.rows.len(), 3);
        assert_eq!(win.table.cells.rows[2], ["-M2; spare", "11"]);

        let picture = dir.path().join("Motor.PNG");
        image::RgbImage::new(20, 10).save(&picture).unwrap();
        d.app.take_file(&picture);
        let view = d.app.canvas.schematic_ref().unwrap();
        assert!(
            view.editor
                .drawing_shape()
                .is_some_and(|s| s.picture.is_some())
        );

        assert_eq!(Kind::of(Path::new("a/notes.txt")), None);
        assert_eq!(Kind::of(Path::new("Plant.kopercad")), Some(Kind::Project));
    }
}
