//! Part numbers written on the schematic: a text record on the device's
//! symbol that shows the maker and type of its part. The panel builder reads
//! the drawing, so the part sits beside the tag by default; a device turns it
//! off in the Inspector, or a selected text is deleted like any other.

use novo_canvas::model::{part_number_placement, part_number_symbol};
use novo_core::{AnyId, DeviceId, Project, TextContent};

use super::{Level, NovoApp};

/// The part number text records of a device, on any of its symbols.
fn texts_of_device(project: &Project, device: DeviceId) -> Vec<novo_core::TextId> {
    project
        .symbols_of_device(device)
        .into_iter()
        .flat_map(|s| project.texts_of(s.id))
        .filter(|t| {
            project
                .text(*t)
                .is_some_and(|t| t.content == TextContent::PartNumber)
        })
        .collect()
}

/// Whether the part of `device` is written on the drawing: `None` when the
/// device has no named part or no symbol to carry the text.
pub(super) fn on_drawing(project: &Project, device: DeviceId) -> Option<bool> {
    project.part_number_text(device)?;
    part_number_symbol(project, device)?;
    Some(!texts_of_device(project, device).is_empty())
}

impl NovoApp {
    /// Writes the part of each device on the drawing (`on`) or removes the
    /// text again: one undo step.
    pub(super) fn set_part_numbers(&mut self, devices: &[DeviceId], on: bool) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let label = if on {
            "Write part numbers on the drawing"
        } else {
            "Remove part numbers from the drawing"
        };
        let result = doc.transact(label.to_owned(), |tx| {
            let mut count = 0;
            for &device in devices {
                let have = texts_of_device(tx.project(), device);
                if on {
                    if !have.is_empty() || tx.project().part_number_text(device).is_none() {
                        continue;
                    }
                    let Some(symbol) = part_number_symbol(tx.project(), device) else {
                        continue;
                    };
                    let Some(page) = tx.project().symbol(symbol).map(|s| s.page) else {
                        continue;
                    };
                    let placement = part_number_placement(tx.project(), symbol);
                    tx.add_text(
                        page,
                        TextContent::PartNumber,
                        placement,
                        Some(AnyId::Symbol(symbol)),
                    )?;
                    count += 1;
                } else {
                    for t in have {
                        tx.remove(AnyId::Text(t))?;
                        count += 1;
                    }
                }
            }
            Ok(count)
        });
        match result {
            Ok((_, changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.refuse(
                Level::Error,
                format!("Could not change the part numbers: {e}"),
            ),
        }
    }

    /// After a part is assigned: writes it on the drawing unless the user
    /// set the default to off (Preferences).
    pub(super) fn write_new_part_numbers(&mut self, devices: &[DeviceId]) {
        if !self.settings.part_numbers_off {
            self.set_part_numbers(devices, true);
        }
    }
}
