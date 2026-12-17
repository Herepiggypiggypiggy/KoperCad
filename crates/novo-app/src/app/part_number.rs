//! Part numbers on the schematic: a device with a part writes its maker and
//! type next to its tag, because the panel builder reads the drawing. The
//! text is drawn from the assigned part (it follows a part change). A device
//! can choose on or off (`show_part`); without a choice the Preferences
//! default applies, for old projects too.

use novo_canvas::model::{SHOW_PART_KEY, part_number_symbol, part_number_wanted};
use novo_core::{DeviceId, PageId, Project, Value};

use super::{Level, NovoApp};

/// Whether the part of `device` is written on the drawing: `None` when the
/// device has no named part or no symbol to carry the text.
pub(super) fn on_drawing(project: &Project, device: DeviceId, default: bool) -> Option<bool> {
    project.part_number_text(device)?;
    part_number_symbol(project, device)?;
    Some(part_number_wanted(project, device, default))
}

/// The devices with a part, drawn on `page` or on any page.
pub(super) fn devices_with_part(project: &Project, page: Option<PageId>) -> Vec<DeviceId> {
    let mut out: Vec<DeviceId> = project
        .devices()
        .filter(|d| project.part_number_text(d.id).is_some())
        .filter(|d| {
            page.is_none_or(|p| project.symbols_of_device(d.id).iter().any(|s| s.page == p))
        })
        .map(|d| d.id)
        .collect();
    out.sort();
    out
}

impl NovoApp {
    /// Whether a part is written by default (Preferences).
    pub(super) fn part_numbers_default(&self) -> bool {
        !self.settings.part_numbers_off
    }

    /// Sets the choice of each device: write its part on the drawing or not.
    /// One undo step; devices already as asked keep their record.
    pub(super) fn set_part_numbers(&mut self, devices: &[DeviceId], on: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let label = if on {
            "Write part numbers on the drawing"
        } else {
            "Hide part numbers on the drawing"
        };
        let result = doc.transact(label.to_owned(), |tx| {
            for &device in devices {
                if tx.project().device(device).is_some() {
                    tx.set_property(device, SHOW_PART_KEY, Some(Value::Bool(on)))?;
                }
            }
            Ok(())
        });
        match result {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(
                Level::Error,
                format!("Could not change the part numbers: {e}"),
            ),
        }
    }

    /// Show or hide the part numbers of every device with a part, on the
    /// current page or on the whole project.
    pub(super) fn set_all_part_numbers(&mut self, on: bool, this_page: bool) {
        let page = this_page.then_some(self.current_page).flatten();
        let devices = self
            .backend
            .document()
            .map(|d| devices_with_part(d.project(), page))
            .unwrap_or_default();
        if devices.is_empty() {
            self.message(Level::Info, "No device with a part to write on the drawing");
            return;
        }
        let count = devices.len();
        self.set_part_numbers(&devices, on);
        self.message(
            Level::Info,
            format!(
                "Part numbers {} on {count} devices",
                if on { "written" } else { "hidden" }
            ),
        );
    }
}
