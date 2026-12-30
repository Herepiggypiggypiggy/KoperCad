//! The shared property sheet of a selection: several devices at once.
//!
//! With two or more devices selected the inspector shows one sheet for all
//! of them (`novo_parts::PropertySheet`): a field every device has the same
//! value for shows that value, a field they differ in says "multiple
//! values", and typing a value applies it to every selected device as one
//! undo step. The Part row assigns one catalog part to the whole selection.
//!
//! Where the user finds it: select two or more devices on the drawing and
//! the Inspector opens with the shared sheet; Edit > Properties of the
//! selection (or Ctrl+K "properties") opens the same sheet in a window, for
//! any selection (a single device, terminals, cables).

use std::collections::BTreeMap;

use eframe::egui;
use novo_core::{AnyId, DeviceId};
use novo_parts::{PartKey, PropertySheet, Row, RowKey, RowValue, resolve_selection};

use super::inspector::{INSPECTOR_WIDTH, committed};
use super::part_picker::{
    Candidate, PartPicker, assign_devices_command, device_candidates, picker_ui, selected_devices,
};
use super::{Level, NovoApp};

/// Height of the menu bar the card keeps clear of, in points.
const MENU_BAR_HEIGHT: f32 = 66.0;

/// The text shown in a field whose devices differ.
pub(crate) const MIXED_HINT: &str = "multiple values";

/// What the user did in the sheet this frame.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum SheetAction {
    /// A field edited: row and the text typed.
    Set(RowKey, String),
    /// A part chosen for the whole selection.
    AssignPart(PartKey),
    /// A property removed from every selected object.
    Remove(String),
}

/// What the sheet remembers between frames.
#[derive(Debug, Default)]
pub(crate) struct SelectionSheet {
    /// The window (Edit > Properties of the selection) is open.
    pub(super) window: bool,
    pub(super) filter: String,
    /// Text being typed per field, until it is committed.
    edits: BTreeMap<RowKey, String>,
    picker: PartPicker,
    new_name: String,
    new_value: String,
}

/// The text a field shows: what is being typed, else the shared value.
/// A field whose devices differ shows nothing (the hint says so).
pub(super) fn shown_text<'a>(row: &'a Row, typed: Option<&'a String>) -> &'a str {
    match (typed, &row.value) {
        (Some(t), _) => t,
        (None, RowValue::Same(v)) => v,
        (None, RowValue::Mixed(_)) => "",
    }
}

/// The sheet's rows, drawn. Returns where the "Add" button of "Add a property
/// to all" is, for lessons to point at. The user's edits are pushed on
/// `actions` and applied by the caller.
pub(super) fn sheet_ui(
    ui: &mut egui::Ui,
    sheet: &PropertySheet,
    state: &mut SelectionSheet,
    candidates: &[Candidate],
    actions: &mut Vec<SheetAction>,
) -> egui::Rect {
    ui.add(
        egui::TextEdit::singleline(&mut state.filter)
            .hint_text("Search fields")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);
    let rows = sheet.filter(&state.filter);
    if rows.is_empty() {
        ui.weak("No field matches");
    }
    let mut group = None;
    for row in rows {
        if group != Some(row.group) {
            group = Some(row.group);
            ui.add_space(4.0);
            ui.label(egui::RichText::new(row.group.label()).strong());
        }
        row_ui(ui, row, state, candidates, actions);
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Add a property to all").strong());
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.new_name)
                .hint_text("Name")
                .desired_width(90.0),
        );
        ui.add(
            egui::TextEdit::singleline(&mut state.new_value)
                .hint_text("Value")
                .desired_width(90.0),
        );
        let ready = !state.new_name.trim().is_empty();
        let add = ui
            .add_enabled(ready, egui::Button::new("Add"))
            .on_hover_text("Set this property on every selected object");
        if add.clicked() {
            let name = std::mem::take(&mut state.new_name);
            let value = std::mem::take(&mut state.new_value);
            actions.push(SheetAction::Set(RowKey::Property(name), value));
        }
        add.rect
    })
    .inner
}

fn row_ui(
    ui: &mut egui::Ui,
    row: &Row,
    state: &mut SelectionSheet,
    candidates: &[Candidate],
    actions: &mut Vec<SheetAction>,
) {
    if row.key == RowKey::Part {
        part_row_ui(ui, row, state, candidates, actions);
        return;
    }
    ui.horizontal(|ui| {
        let label = match row.unit {
            Some(unit) => format!("{} ({unit})", row.label),
            None => row.label.clone(),
        };
        // Wrapped, not cut: two cut labels read the same (PW-C-053).
        // `add_sized` would justify a wrapped label and space its letters out.
        ui.allocate_ui_with_layout(
            egui::vec2(96.0, 18.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(96.0);
                ui.add(egui::Label::new(label).wrap());
            },
        );
        if !row.editable {
            let text = match &row.value {
                RowValue::Same(v) => v.clone(),
                RowValue::Mixed(_) => MIXED_HINT.to_owned(),
            };
            ui.add(egui::Label::new(egui::RichText::new(text).weak()).truncate());
            return;
        }
        let remove = matches!(row.key, RowKey::Property(_));
        let mut buffer = shown_text(row, state.edits.get(&row.key)).to_owned();
        let response = ui.add(
            egui::TextEdit::singleline(&mut buffer)
                .hint_text(MIXED_HINT)
                .id_salt(("selection_sheet", &row.key))
                .desired_width(if remove { 150.0 } else { f32::INFINITY }),
        );
        if let RowKey::Property(name) = &row.key
            && ui
                .small_button("\u{d7}")
                .on_hover_text("Remove this property from all")
                .clicked()
        {
            actions.push(SheetAction::Remove(name.clone()));
        }
        if response.changed() {
            state.edits.insert(row.key.clone(), buffer);
        }
        if committed(ui, &response) {
            if let Some(text) = state.edits.remove(&row.key) {
                actions.push(SheetAction::Set(row.key.clone(), text));
            }
        } else if !response.has_focus() && !response.changed() {
            // Left without a change, or never touched: show the model again.
            state.edits.remove(&row.key);
        }
    });
}

fn part_row_ui(
    ui: &mut egui::Ui,
    row: &Row,
    state: &mut SelectionSheet,
    candidates: &[Candidate],
    actions: &mut Vec<SheetAction>,
) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, 18.0], egui::Label::new(row.label.as_str()));
        let text = match &row.value {
            RowValue::Same(v) if v.is_empty() => "none".to_owned(),
            RowValue::Same(v) => v.clone(),
            RowValue::Mixed(_) => MIXED_HINT.to_owned(),
        };
        ui.add(egui::Label::new(egui::RichText::new(text).weak()).truncate());
    });
    let label = if state.picker.open {
        "Close the list"
    } else {
        "Choose a part for all"
    };
    if ui.button(label).clicked() {
        state.picker.toggle();
    }
    if state.picker.open
        && let Some(key) = picker_ui(
            ui,
            &mut state.picker,
            candidates,
            "No part matches. Try the order number.",
        )
    {
        state.picker.close();
        actions.push(SheetAction::AssignPart(key));
    }
}

impl NovoApp {
    /// The command `edit.properties`: the window with the shared sheet.
    pub(super) fn open_selection_sheet(&mut self) {
        let selection = self.selection();
        let any = self.backend.document().is_some_and(|doc| {
            !PropertySheet::build(doc.project(), &selection)
                .targets()
                .is_empty()
        });
        if !any {
            self.message(Level::Info, "Select a device on the drawing first");
            return;
        }
        if self.multi_selected_devices().len() >= 2 {
            self.message(
                Level::Info,
                "The Inspector shows the shared properties of the selected devices",
            );
            return;
        }
        self.wb.engineering.selection_sheet.window = true;
    }

    /// The sheet of the current selection, when it has anything to show.
    fn selection_property_sheet(&self) -> Option<PropertySheet> {
        let selection = self.selection();
        let doc = self.backend.document()?;
        let sheet = PropertySheet::build(doc.project(), &selection);
        (!sheet.is_empty()).then_some(sheet)
    }

    /// The part candidates for a selection of devices: what suits the first
    /// device, narrowed by the search.
    fn selection_candidates(&mut self, devices: &[DeviceId]) -> Vec<Candidate> {
        if !self.wb.engineering.selection_sheet.picker.open {
            return Vec::new();
        }
        if let Some(problem) = self.wb.parts_ui.catalog.ensure() {
            self.message(Level::Error, problem);
        }
        let (Some(catalog), Some(doc), Some(&first)) = (
            self.wb.parts_ui.catalog.get(),
            self.backend.document(),
            devices.first(),
        ) else {
            return Vec::new();
        };
        let scope = format!("selection {devices:?}");
        self.wb
            .engineering
            .selection_sheet
            .picker
            .rows(&scope, |query| {
                device_candidates(catalog, doc.project(), first, query)
            })
    }

    /// The inspector while two or more devices are selected. Returns whether
    /// it was drawn.
    pub(super) fn multi_inspector(
        &mut self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        devices: &[DeviceId],
    ) -> bool {
        let Some(sheet) = self.selection_property_sheet() else {
            return false;
        };
        let candidates = self.selection_candidates(devices);
        let kinds = self
            .backend
            .document()
            .and_then(|doc| selection_kinds(&resolve_selection(doc.project(), &self.selection())));
        let mut state = std::mem::take(&mut self.wb.engineering.selection_sheet);
        let mut actions = Vec::new();
        let mut add = None;
        // The same place as the one-device Inspector, so the card does not
        // jump when the selection grows from one device to several.
        super::panel::Panel::new(
            "inspector",
            sheet.title(),
            canvas,
            super::panel::Side::Right,
            INSPECTOR_WIDTH,
        )
        .above_card()
        .fixed_open()
        .height(560.0)
        .dockable()
        .show(ctx, |ui| {
            super::window_help::add(
                ui.ctx(),
                "Typing a value sets it on every selected device. Each change is one undo step.",
            );
            if let Some(kinds) = &kinds {
                ui.weak(kinds);
            }
            add = Some(sheet_ui(ui, &sheet, &mut state, &candidates, &mut actions));
        });
        if let Some(rect) = add {
            self.anchor("inspector.add_property", rect, "Add");
        }
        self.wb.engineering.selection_sheet = state;
        self.apply_sheet_actions(actions);
        true
    }

    /// The window opened by `edit.properties`. For two or more devices the
    /// Inspector shows the same sheet, so the window stays shut then.
    pub(super) fn selection_sheet_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.selection_sheet.window {
            return;
        }
        let selection = self.selection();
        let devices = self
            .backend
            .document()
            .map(|d| selected_devices(d.project(), &selection))
            .unwrap_or_default();
        if devices.len() >= 2 {
            // The Inspector draws the sheet for several devices.
            self.wb.engineering.selection_sheet.window = false;
            return;
        }
        let Some(sheet) = self.selection_property_sheet() else {
            self.wb.engineering.selection_sheet.window = false;
            return;
        };
        let candidates = self.selection_candidates(&devices);
        let mut state = std::mem::take(&mut self.wb.engineering.selection_sheet);
        let mut actions = Vec::new();
        let mut open = true;
        // Below the menu bar, inside the window: the default place is the
        // top left corner, which is the menu bar.
        let content = ctx.content_rect();
        let area =
            egui::Rect::from_min_max(content.min + egui::vec2(0.0, MENU_BAR_HEIGHT), content.max);
        super::panel::dialog(ctx, "Properties of the selection", [340.0, 420.0])
            .open(super::panel::esc(ctx, &mut open))
            .default_pos(area.min + egui::vec2(16.0, 16.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(sheet.title()).strong());
                ui.weak("Typing a value sets it on every selected object");
                sheet_ui(ui, &sheet, &mut state, &candidates, &mut actions);
            });
        state.window = open;
        self.wb.engineering.selection_sheet = state;
        self.apply_sheet_actions(actions);
    }

    fn apply_sheet_actions(&mut self, actions: Vec<SheetAction>) {
        for action in actions {
            match action {
                SheetAction::Set(key, text) => self.set_selection_field(&key, &text),
                SheetAction::AssignPart(key) => self.assign_selection_part(&key),
                SheetAction::Remove(name) => self.remove_selection_property(&name),
            }
        }
    }

    /// Sets one field on every selected object: one command, one undo step.
    pub(super) fn set_selection_field(&mut self, key: &RowKey, text: &str) {
        let selection = self.selection();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let sheet = PropertySheet::build(doc.project(), &selection);
        let result = match key {
            // A name typed in "Add a property" has no row yet.
            RowKey::Property(name) if sheet.row(key).is_none() => {
                sheet.add_property(doc.project(), name, text)
            }
            _ => sheet.edit(doc.project(), key, text),
        };
        match result {
            Ok(Some(command)) => {
                if let Some(Err(e)) = self.execute(command) {
                    self.message(Level::Error, format!("Could not change it: {e}"));
                }
            }
            Ok(None) => {}
            Err(e) => self.message(Level::Warning, e.to_string()),
        }
    }

    /// Sets the location of every selected device: the Devices tab's "Set
    /// location" field. One command, one undo step; an empty text clears it.
    pub(super) fn set_selection_location(&mut self, text: &str) {
        let mut selection = self.selection();
        // Devices ticked in the Devices drawer count with the selection.
        selection.extend(
            self.wb
                .devices_checked
                .iter()
                .map(|id| AnyId::Device(novo_core::DeviceId::from(*id))),
        );
        let Some(doc) = self.backend.document() else {
            return;
        };
        let sheet = PropertySheet::build(doc.project(), &selection);
        let key = RowKey::Field("location".into());
        if sheet.row(&key).is_none() {
            self.message(Level::Info, "Select devices first");
            return;
        }
        let count = selected_devices(doc.project(), &selection).len();
        match sheet.edit(doc.project(), &key, text) {
            Ok(Some(command)) => match self.execute(command) {
                Some(Ok(_)) => {
                    let place = text.trim();
                    let said = if place.is_empty() {
                        format!("Location cleared on {count}")
                    } else {
                        format!(
                            "Location set on {count}: +{}",
                            place.trim_start_matches('+')
                        )
                    };
                    self.message(Level::Info, said);
                }
                Some(Err(e)) => self.message(Level::Error, format!("Could not set it: {e}")),
                None => {}
            },
            Ok(None) => self.message(
                Level::Info,
                "Nothing to change: they already have that location",
            ),
            Err(e) => self.message(Level::Warning, e.to_string()),
        }
    }

    /// Gives the whole selection one catalog part: one undo step.
    pub(super) fn assign_selection_part(&mut self, key: &PartKey) {
        let selection = self.selection();
        let Some((command, title, devices)) = self.backend.document().and_then(|d| {
            let catalog = self.wb.parts_ui.catalog.get()?;
            let devices = selected_devices(d.project(), &selection);
            let command = assign_devices_command(d.project(), catalog, &devices, key)?;
            let part = catalog.get(key)?;
            Some((
                command,
                format!("{} {}", part.manufacturer, part.order_number),
                devices,
            ))
        }) else {
            return;
        };
        let count = devices.len();
        match self.execute(command) {
            Some(Ok(_)) => {
                self.message(Level::Info, format!("Part set on {count}: {title}"));
                if let [device] = devices.as_slice() {
                    self.offer_part_terminals(*device);
                }
            }
            Some(Err(e)) => self.message(Level::Error, format!("Could not set the part: {e}")),
            None => {}
        }
    }

    /// Removes a named property from every selected object: one undo step.
    pub(super) fn remove_selection_property(&mut self, name: &str) {
        let selection = self.selection();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let sheet = PropertySheet::build(doc.project(), &selection);
        if let Some(command) = sheet.remove_property(doc.project(), name) {
            self.execute(command);
        }
    }

    /// The devices of the selection when there are several: the inspector
    /// then shows the shared sheet.
    pub(super) fn multi_selected_devices(&self) -> Vec<DeviceId> {
        let selection: Vec<AnyId> = self.selection();
        self.backend
            .document()
            .map(|d| selected_devices(d.project(), &selection))
            .filter(|devices| devices.len() >= 2)
            .unwrap_or_default()
    }
}

/// "19 devices, 14 wires" for a selection of more than one kind, else None:
/// the card's heading only counts "33 objects" then.
fn selection_kinds(selection: &[AnyId]) -> Option<String> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for id in selection {
        let kind = match id {
            AnyId::Device(_) => "device",
            AnyId::Symbol(_) => "symbol",
            AnyId::Wire(_) => "wire",
            AnyId::Text(_) => "text",
            AnyId::Terminal(_) => "terminal",
            AnyId::Cable(_) => "cable",
            AnyId::Junction(_) => "junction",
            _ => "other object",
        };
        match counts.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((kind, 1)),
        }
    }
    (counts.len() > 1).then(|| {
        counts
            .iter()
            .map(|&(kind, n)| format!("{n} {kind}{}", if n == 1 { "" } else { "s" }))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

#[cfg(test)]
mod tests;
