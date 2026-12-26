//! The device table: the `parts.table` command. Every device as a row (tag, description, maker,
//! order number, type number and its properties) in a text box that copies to and pastes from
//! Excel. Apply puts the edited text back as one undo step.
//!
//! Where the user finds it: Edit > Part tools > Device table, or Ctrl+K "device table".

use eframe::egui;
use novo_parts::{BulkTable, Catalog, apply_table};

use super::{Level, NovoApp};

/// The window while it is open.
pub(crate) struct DeviceTable {
    /// The text shown and edited.
    pub(crate) text: String,
    /// What the last Apply said.
    status: Option<(Level, String)>,
}

impl NovoApp {
    pub(super) fn open_device_table(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let text = BulkTable::devices(project, None).to_tsv();
        self.wb.device_table = Some(DeviceTable { text, status: None });
    }

    /// Applies the text as one undo step; the answer says how many devices changed and which rows
    /// were left out.
    pub(crate) fn apply_device_table(&mut self, text: &str) -> (Level, String) {
        let catalog = self.wb.parts_ui.catalog.get().cloned().unwrap_or_default();
        let catalog: Catalog = if catalog.is_empty() {
            Catalog::load_default().unwrap_or_default()
        } else {
            catalog
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return (Level::Error, "No project is open".into());
        };
        let outcome = match apply_table(project, &catalog, text) {
            Ok(outcome) => outcome,
            Err(e) => return (Level::Error, e.to_string()),
        };
        let changed = outcome.changed;
        let mut note = String::new();
        let left_out = outcome.skipped.len() + outcome.ignored.len();
        if left_out > 0 {
            let first = outcome
                .skipped
                .iter()
                .chain(&outcome.ignored)
                .map(|(line, why)| format!("line {line}: {why}"))
                .next()
                .unwrap_or_default();
            note = format!("; {left_out} left out ({first})");
        }
        let Some(command) = outcome.command else {
            return (Level::Info, format!("Nothing changed{note}"));
        };
        match self.execute(command) {
            Some(Ok(_)) => (
                Level::Info,
                format!(
                    "{changed} device{} changed{note}",
                    if changed == 1 { "" } else { "s" }
                ),
            ),
            Some(Err(e)) => (Level::Error, e.to_string()),
            None => (Level::Info, "Nothing changed".into()),
        }
    }

    pub(super) fn device_table_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.device_table.take() else {
            return;
        };
        let mut apply = false;
        let mut reload = false;
        let mut close = false;
        let modal = super::panel::modal_fill(
            ctx,
            "device_table",
            "Device table",
            [820.0, 520.0],
            |ui| {
                super::window_help::add(
                    ui.ctx(),
                    "One row per device. Edit here or paste from Excel, then Apply: one undo step. The Tag column only names the row.",
                );
                ui.add_space(6.0);
                super::panel::fill_above(ui, 70.0, |ui| {
                    // One row per line: no wrapping, the area scrolls sideways instead.
                    let font = egui::TextStyle::Monospace.resolve(ui.style());
                    let color = ui.visuals().text_color();
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                        let job = egui::text::LayoutJob::simple(
                            text.as_str().to_owned(),
                            font.clone(),
                            color,
                            f32::INFINITY,
                        );
                        ui.fonts_mut(|f| f.layout_job(job))
                    };
                    ui.add(
                        egui::TextEdit::multiline(&mut win.text)
                            .font(egui::TextStyle::Monospace)
                            .code_editor()
                            .layouter(&mut layouter)
                            .desired_width(f32::INFINITY)
                            .desired_rows(14),
                    );
                });
                if let Some((level, text)) = &win.status {
                    let level = if *level == Level::Error {
                        novo_theme::widgets::Level::Error
                    } else {
                        novo_theme::widgets::Level::Info
                    };
                    novo_theme::widgets::banner(ui, level, text, |_| {});
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if novo_theme::widgets::primary_button(ui, "Apply").clicked() {
                        apply = true;
                    }
                    if ui.button("Copy").clicked() {
                        ui.ctx().copy_text(win.text.clone());
                    }
                    if ui.button("Reload").clicked() {
                        reload = true;
                    }
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            },
        );
        if modal.should_close() || close {
            return;
        }
        if apply {
            let text = win.text.clone();
            win.status = Some(self.apply_device_table(&text));
            reload = matches!(win.status, Some((Level::Info, _)));
        }
        if reload && let Some(project) = self.backend.document().map(|d| d.project()) {
            win.text = BulkTable::devices(project, None).to_tsv();
        }
        self.wb.device_table = Some(win);
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_table_opens_from_the_command_and_applies_as_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::actions::Action::NewProject);
        d.frame();
        d.place("mcb3", 80.0, 48.0);
        d.frame();
        assert!(crate::app::workbench::app_runs("parts.table"));
        d.app.run_command(&ctx, "parts.table", None);
        let table = d.app.wb.device_table.as_ref().expect("the window opens");
        assert!(table.text.starts_with("Tag\t"), "{}", table.text);
        // Row 2 is the device: give it a description (the second column).
        let mut lines: Vec<String> = table.text.lines().map(str::to_owned).collect();
        let mut cells: Vec<String> = lines[1].split('\t').map(str::to_owned).collect();
        cells[1] = "Main breaker".into();
        lines[1] = cells.join("\t");
        let edited = lines.join("\n");
        let depth = d.doc().undo_depth();
        let (level, said) = d.app.apply_device_table(&edited);
        assert!(said.contains("1 device changed"), "{said} in {edited:?}");
        assert!(matches!(level, crate::app::Level::Info));
        assert_eq!(d.doc().undo_depth(), depth + 1);
        let device = d.doc().project().devices().next().unwrap();
        assert_eq!(device.description, "Main breaker");
        // A table without a Tag column is refused in words and changes nothing.
        let (level, said) = d.app.apply_device_table("Description\nx");
        assert!(matches!(level, crate::app::Level::Error), "{said}");
        assert!(said.contains("Tag column"), "{said}");
    }
}
