//! Where parts are used: every part of the project with the devices and cables that carry it,
//! a click to any of them, and the way to its alternatives.
//!
//! Where the user finds it: Edit > Part tools > Where parts are used, or Ctrl+K "where parts
//! are used".

use eframe::egui;
use novo_core::DeviceId;
use novo_parts::{PartKey, PartUse, where_used};

use super::{Level, NovoApp};

/// The window while it is open.
#[derive(Default)]
pub(crate) struct PartsUsed {
    filter: String,
}

/// What the person asked for in the window this frame.
enum Ask {
    Show(DeviceId),
    Alternatives(PartKey),
}

impl NovoApp {
    pub(super) fn open_parts_used(&mut self) {
        self.wb.parts_used = Some(PartsUsed::default());
    }

    pub(super) fn parts_used_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.parts_used.take() else {
            return;
        };
        let parts = self
            .backend
            .document()
            .map(|d| where_used(d.project()))
            .unwrap_or_default();
        let mut ask = None;
        let modal = super::panel::modal_fill(
            ctx,
            "parts_used",
            "Where parts are used",
            [720.0, 540.0],
            |ui| body(ui, &mut win, &parts, &mut ask),
        );
        match ask {
            Some(Ask::Show(device)) => match self.device_main(device) {
                Some(place) => self.jump(place, true),
                None => {
                    self.message(Level::Info, "This device is not drawn on a page yet.");
                    self.wb.parts_used = Some(win);
                }
            },
            Some(Ask::Alternatives(key)) => {
                self.open_parts_alternatives();
                if let Some(window) = &mut self.wb.parts_alternatives {
                    window.part = Some(key);
                }
            }
            None if !modal.should_close() => self.wb.parts_used = Some(win),
            None => {}
        }
    }
}

fn matches(part: &PartUse, filter: &str) -> bool {
    let mut text = format!(
        "{} {} {}",
        part.manufacturer, part.order_number, part.description
    );
    for tag in part
        .devices
        .iter()
        .map(|d| &d.1)
        .chain(part.cables.iter().map(|c| &c.1))
    {
        text.push(' ');
        text.push_str(tag);
    }
    let text = text.to_lowercase();
    filter
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

fn body(ui: &mut egui::Ui, win: &mut PartsUsed, parts: &[PartUse], ask: &mut Option<Ask>) {
    if parts.is_empty() {
        ui.label("No device in this project has a part yet.");
        ui.weak("Give devices a part with Assign parts, then they are listed here.");
        return;
    }
    ui.add(
        egui::TextEdit::singleline(&mut win.filter)
            .hint_text("Filter by maker, order number, description or tag")
            .desired_width(420.0),
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for part in parts.iter().filter(|p| matches(p, &win.filter)) {
                ui.strong(format!(
                    "{} {}  {}",
                    part.manufacturer, part.order_number, part.description
                ));
                ui.horizontal_wrapped(|ui| {
                    ui.weak(match part.count() {
                        0 => "Not used".to_owned(),
                        n => format!("Used {n}×"),
                    });
                    for (id, tag) in &part.devices {
                        if ui.button(tag).clicked() {
                            *ask = Some(Ask::Show(*id));
                        }
                    }
                    for (_, tag) in &part.cables {
                        ui.label(format!("cable {tag}"));
                    }
                    if ui
                        .button(format!("Alternatives to {}", part.order_number))
                        .clicked()
                    {
                        *ask = Some(Ask::Alternatives(PartKey::new(
                            &part.manufacturer,
                            &part.order_number,
                        )));
                    }
                });
                ui.separator();
            }
        });
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_command_opens_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::actions::Action::NewProject);
        d.frame();
        assert!(crate::app::workbench::app_runs("parts.where_used"));
        d.app.run_command(&ctx, "parts.where_used", None);
        assert!(d.app.wb.parts_used.is_some(), "the window opens");
        d.frame();
    }
}
