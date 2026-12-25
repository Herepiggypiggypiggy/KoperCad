//! Draw > PLC > Add PLC card (a small layout dialog) and Draw > PLC > PLC
//! overview (a read-only list of cards, channels and addresses).
//!
//! Both sit on `novo-plc`: the dialog builds a [`CardLayout`] and calls the
//! same `add_card` the command field's `add card DI16 DQ8` uses; the
//! overview reads [`PlcIndex`] and shows what it holds.

use std::collections::BTreeMap;

use eframe::egui;
use novo_core::{DeviceId, DeviceTag, Project, Value};
use novo_editor::naming::next_device_tag;
use novo_parts::{Catalog, CatalogPart, DataSource, find_project_part};
use novo_plc::card::start_key;
use novo_plc::commands::{NewCardLayout, add_card};
use novo_plc::{AddressStyle, CardLayout, ChannelType, PlcIndex, Space, cards, next_start};

use crate::app::{Level, NovoApp};

/// The Add PLC card dialog's fields.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlcCardForm {
    /// Channel counts in the order of [`ChannelType::ALL`].
    pub counts: [u16; 5],
    pub station: String,
    /// Slot in the station; empty for none.
    pub slot: String,
    /// First input byte; empty for the next free one.
    pub start_input: String,
    /// First output byte; empty for the next free one.
    pub start_output: String,
    /// How the project writes its addresses; applied with the card.
    pub style: AddressStyle,
    pub problem: Option<String>,
    /// PLC modules of the catalogue (an add-on such as the PLC kit brings them); empty
    /// without one, and then the dialog has no module row.
    pub modules: Vec<CatalogPart>,
    /// The module picked, 1-based; 0 for a card with typed channels.
    pub module: usize,
}

/// A few common cards to start from.
const PRESETS: &[(&str, [u16; 5])] = &[
    ("DI16", [16, 0, 0, 0, 0]),
    ("DQ16", [0, 16, 0, 0, 0]),
    ("DI16 DQ8", [16, 8, 0, 0, 0]),
    ("DI8 RO8", [8, 0, 8, 0, 0]),
    ("AI4", [0, 0, 0, 4, 0]),
    ("AQ2", [0, 0, 0, 0, 2]),
];

/// The catalogue's PLC modules that have channels, by maker and order number.
fn modules_of(catalog: &Catalog) -> Vec<CatalogPart> {
    let mut found: Vec<CatalogPart> = catalog
        .parts()
        .iter()
        .filter(|p| p.data.contains_key("plc_role") && p.data.contains_key("plc.channels"))
        .cloned()
        .collect();
    found.sort_by(|a, b| {
        (&a.manufacturer, &a.order_number).cmp(&(&b.manufacturer, &b.order_number))
    });
    found
}

fn channels_of(part: &CatalogPart) -> &str {
    match part.data.get("plc.channels") {
        Some(Value::Text(t)) => t,
        _ => "",
    }
}

/// A module in the list: what people search for first, then what tells two apart.
fn module_label(part: &CatalogPart) -> String {
    format!(
        "{} \u{b7} {} {} \u{b7} {}",
        channels_of(part),
        part.manufacturer,
        part.type_number,
        part.order_number
    )
}

/// What a checked form asks for: layout, slot, chosen starts.
type Checked = (CardLayout, Option<u16>, [Option<u32>; 2]);

impl PlcCardForm {
    /// The layout the counts make, `DI16 DQ8`.
    pub(crate) fn layout_text(&self) -> String {
        ChannelType::ALL
            .iter()
            .zip(self.counts)
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| format!("{}{n}", k.code()))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The module picked in the list, if any.
    pub(crate) fn picked(&self) -> Option<&CatalogPart> {
        self.module.checked_sub(1).and_then(|i| self.modules.get(i))
    }

    fn start_of(text: &str, what: &str) -> Result<Option<u32>, String> {
        let t = text.trim();
        if t.is_empty() {
            return Ok(None);
        }
        t.parse::<u32>()
            .map(Some)
            .map_err(|_| format!("{what} start must be a whole number of bytes"))
    }

    /// Checks the form against the project: the layout parses, the slot
    /// is a number, and a chosen start is on a word for analog channels and
    /// does not overlap another card of the station. Returns the layout and
    /// the starts to set.
    pub(crate) fn check(&self, project: &Project) -> Result<Checked, String> {
        let text = match self.picked() {
            Some(part) => channels_of(part).to_owned(),
            None => self.layout_text(),
        };
        let layout: CardLayout = text.parse().map_err(|e| format!("{e}"))?;
        let slot = match self.slot.trim() {
            "" => None,
            s => Some(s.parse::<u16>().map_err(|_| "the slot must be a number")?),
        };
        let starts = [
            Self::start_of(&self.start_input, "Input")?,
            Self::start_of(&self.start_output, "Output")?,
        ];
        let station = self.station.trim();
        for space in Space::ALL {
            let Some(start) = starts[space as usize] else {
                continue;
            };
            let bytes = layout.bytes(space);
            if bytes == 0 {
                return Err(format!(
                    "the card has no {} channels, so it has no start there",
                    if space == Space::Input {
                        "input"
                    } else {
                        "output"
                    }
                ));
            }
            if layout.has_analog(space) && start % 2 != 0 {
                return Err("a card with analog channels starts on an even byte".into());
            }
            let end = start.checked_add(bytes).ok_or("the start is too large")?;
            for c in cards(project).iter().filter(|c| c.station == station) {
                if let Some(r) = c.range(space)
                    && start < r.end
                    && r.start < end
                {
                    let tag = project
                        .device(c.device)
                        .map(|d| d.tag.to_string())
                        .unwrap_or_default();
                    return Err(format!(
                        "bytes {start} to {} overlap {tag} ({} to {})",
                        end - 1,
                        r.start,
                        r.end - 1
                    ));
                }
            }
        }
        Ok((layout, slot, starts))
    }
}

impl NovoApp {
    /// Opens the Add PLC card dialog.
    pub(in crate::app) fn open_plc_card_dialog(&mut self) {
        if self.current_page.is_none() {
            self.message(Level::Info, "Open a page to add a PLC card to");
            return;
        }
        let modules = modules_of(&Catalog::load_default().unwrap_or_default());
        self.wb.plc.card = Some(PlcCardForm {
            counts: [16, 8, 0, 0, 0],
            style: self.plc_address_style(),
            modules,
            ..PlcCardForm::default()
        });
    }

    /// Adds a card with `layout` on the current page: the next free `-K`
    /// tag, the station and slot given, and the chosen start addresses
    /// where the person set one (the next free ones otherwise). With a `module` the card
    /// takes that catalogue part and its channels, in the same undo step.
    pub(crate) fn plc_add_card_with(
        &mut self,
        layout: CardLayout,
        module: Option<&CatalogPart>,
        station: &str,
        slot: Option<u16>,
        starts: [Option<u32>; 2],
    ) -> bool {
        let Some(page) = self.current_page else {
            return false;
        };
        let text = layout_string(&layout);
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        let result = doc.transact("Add PLC card", |tx| {
            let tag: DeviceTag = next_device_tag(tx.project(), page, "A");
            let source = match module {
                Some(part) => {
                    NewCardLayout::Part(match find_project_part(tx.project(), &part.key()) {
                        Some(id) => id,
                        None => tx.insert(|id| part.to_model(id))?,
                    })
                }
                None => NewCardLayout::Typed(layout),
            };
            let card = add_card(tx, tag.clone(), "", source, station, slot)?;
            for space in Space::ALL {
                if let Some(start) = starts[space as usize] {
                    tx.set_property(card, start_key(space), Some(Value::Int(i64::from(start))))?;
                }
            }
            Ok((card, tag))
        });
        match result {
            Ok(((_, tag), changes)) => {
                self.changed_outside_canvas(&changes);
                let text = match module {
                    Some(p) => format!("{} {}, {text}", p.manufacturer, p.order_number),
                    None => text,
                };
                self.message(
                    Level::Info,
                    format!(
                        "Added card {tag} ({text}). Its channels are drawn when you send a contact, sensor or coil to it: select one and run To PLC"
                    ),
                );
                true
            }
            Err(e) => {
                self.message(Level::Error, format!("Could not add the card: {e}"));
                false
            }
        }
    }

    /// Applies the dialog; the dialog stays open with the reason when the
    /// form is wrong.
    pub(crate) fn confirm_plc_card(&mut self) -> bool {
        let Some(form) = self.wb.plc.card.clone() else {
            return false;
        };
        let Some(doc) = self.backend.document() else {
            return false;
        };
        match form.check(doc.project()) {
            Ok((layout, slot, starts)) => {
                self.wb.plc.card = None;
                let added = self.plc_add_card_with(
                    layout,
                    form.picked(),
                    form.station.trim(),
                    slot,
                    starts,
                );
                if added {
                    self.set_plc_address_style(form.style);
                }
                added
            }
            Err(e) => {
                if let Some(f) = self.wb.plc.card.as_mut() {
                    f.problem = Some(e);
                }
                false
            }
        }
    }

    pub(in crate::app) fn plc_card_dialog(&mut self, ctx: &egui::Context) {
        let Some(form) = &mut self.wb.plc.card else {
            return;
        };
        let (mut go, mut cancel) = (false, false);
        // What the next free start would be, shown as the box's hint.
        let hints: [String; 2] = match (
            self.backend.document(),
            form.picked()
                .map_or_else(|| form.layout_text(), |p| channels_of(p).to_owned())
                .parse::<CardLayout>(),
        ) {
            (Some(doc), Ok(layout)) => Space::ALL.map(|space| {
                next_start(doc.project(), form.station.trim(), &layout, space, None)
                    .map(|n| format!("next free: {n}"))
                    .unwrap_or_else(|| "no channels".to_owned())
            }),
            _ => [String::new(), String::new()],
        };
        let modal = crate::app::panel::modal(ctx, "plc_card", "Add PLC card", [420.0, 0.0], |ui| {
            crate::app::window_help::add(
                ui.ctx(),
                "Pick how many channels of each kind the card has. The addresses start at \
the next free one, shown in the box.",
            );
            ui.add_space(4.0);
            if !form.modules.is_empty() {
                let mut names = vec!["No module: type the channels".to_owned()];
                names.extend(form.modules.iter().map(module_label));
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                ui.horizontal(|ui| {
                    ui.label("Module");
                    novo_theme::kit::dropdown_sized(
                        ui,
                        "plc_card_module",
                        &mut form.module,
                        &names,
                        320.0,
                    );
                });
                if let Some(part) = form.picked() {
                    ui.weak(module_note(part));
                }
                ui.add_space(4.0);
            }
            let typed = form.picked().is_none();
            ui.add_enabled_ui(typed, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Start from");
                    for (name, counts) in PRESETS {
                        if ui.small_button(*name).clicked() {
                            form.counts = *counts;
                        }
                    }
                })
            });
            ui.add_space(4.0);
            egui::Grid::new("plc_card_grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    for (kind, count) in ChannelType::ALL.iter().zip(form.counts.iter_mut()) {
                        if !typed {
                            continue;
                        }
                        ui.label(match kind {
                            ChannelType::DigitalInput => "Digital inputs (DI)",
                            ChannelType::DigitalOutput => "Digital outputs (DQ)",
                            ChannelType::RelayOutput => "Relay outputs (RO)",
                            ChannelType::AnalogInput => "Analog inputs (AI)",
                            ChannelType::AnalogOutput => "Analog outputs (AQ)",
                        });
                        novo_theme::kit::integer_field(ui, count, "", 0..=1024);
                        ui.end_row();
                    }
                    ui.label("Station");
                    ui.text_edit_singleline(&mut form.station);
                    ui.end_row();
                    ui.label("Slot");
                    ui.add(egui::TextEdit::singleline(&mut form.slot).desired_width(60.0));
                    ui.end_row();
                    ui.label("First input byte");
                    ui.add(
                        egui::TextEdit::singleline(&mut form.start_input)
                            .hint_text(hints[0].as_str())
                            .desired_width(120.0),
                    );
                    ui.end_row();
                    ui.label("First output byte");
                    ui.add(
                        egui::TextEdit::singleline(&mut form.start_output)
                            .hint_text(hints[1].as_str())
                            .desired_width(120.0),
                    );
                    ui.end_row();
                    ui.label("Address style");
                    if let Some(style) = super::style::picker(ui, "plc_card_style", form.style) {
                        form.style = style;
                    }
                    ui.end_row();
                });
            ui.add_space(4.0);
            let layout = form
                .picked()
                .map_or_else(|| form.layout_text(), |p| channels_of(p).to_owned());
            ui.weak(if layout.is_empty() {
                "Layout: no channels yet".to_owned()
            } else {
                format!("Layout: {layout}. Left empty, the starts follow the cards already there.")
            });
            if let Some(p) = &form.problem {
                crate::app::flags::inline::note_row(
                    ui,
                    novo_flags::Severity::Yellow,
                    false,
                    "Card not added",
                    std::slice::from_ref(p),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                go = ui.button("Add card").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if go {
            self.confirm_plc_card();
        } else if cancel || modal.should_close() {
            self.wb.plc.card = None;
        }
    }
}

/// The line under a picked module: its size and heat, and what has to be ordered with it.
fn module_note(part: &CatalogPart) -> String {
    let mut note = Vec::new();
    if let Some(d) = part.dimensions {
        let mark = match part.dimensions_source {
            DataSource::Estimated => " (estimated)",
            DataSource::Unknown => " (not confirmed)",
            DataSource::MakerDatasheet | DataSource::Typed => "",
        };
        note.push(format!("{} mm wide{mark}", d.width_mm));
    }
    if let Some(Value::Float(w)) = part.data.get("power_loss_w") {
        let mark = match part.source_of("power_loss_w") {
            DataSource::Estimated => " (estimated)",
            _ if part.not_confirmed => " (not confirmed)",
            _ => "",
        };
        note.push(format!("{w} W heat{mark}"));
    }
    for a in &part.accessories {
        note.push(format!("needs {}", a.part.order_number));
    }
    note.join(", ")
}

fn layout_string(layout: &CardLayout) -> String {
    layout
        .groups
        .iter()
        .map(|g| format!("{}{}", g.kind.code(), g.count))
        .collect::<Vec<_>>()
        .join(" ")
}

/// One row of the overview: a card with its ranges.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CardRow {
    pub device: DeviceId,
    pub tag: String,
    /// Marked as a safety card.
    pub safe: bool,
    pub station: String,
    pub slot: Option<u16>,
    pub layout: String,
    pub input: Option<String>,
    pub output: Option<String>,
    /// `DI 0  %IX0.0` and whether it is drawn on a page.
    pub channels: Vec<(String, bool)>,
    pub problem: Option<String>,
}

/// The overview's rows and the index's issues, from the project.
pub(crate) fn overview(
    project: &Project,
    functions: &dyn novo_plc::index::Functions,
) -> (Vec<CardRow>, Vec<(bool, String)>) {
    let index = PlcIndex::build(project, functions);
    let style = index.style;
    let range = |r: Option<std::ops::Range<u32>>, letter: char| {
        r.map(|r| format!("%{letter}B{} to {}", r.start, r.end - 1))
    };
    let rows = index
        .cards()
        .iter()
        .map(|card| {
            let layout = card.channels();
            let mut channels = Vec::new();
            for kind in ChannelType::ALL {
                for n in 0..layout.count(kind) {
                    let address = card
                        .address_in(kind, n, style)
                        .map(|a| a.format(style))
                        .unwrap_or_else(|| "no address".to_owned());
                    let drawn = !index.drawn(card.device, kind, n).is_empty();
                    channels.push((format!("{} {n}  {address}", kind.code()), drawn));
                }
            }
            CardRow {
                device: card.device,
                safe: card.safe,
                tag: project
                    .device(card.device)
                    .map(|d| d.tag.to_string())
                    .unwrap_or_default(),
                station: card.station.clone(),
                slot: card.slot,
                layout: layout_string(&layout),
                input: range(card.range(Space::Input), 'I'),
                output: range(card.range(Space::Output), 'Q'),
                channels,
                problem: card.layout.as_ref().err().map(ToString::to_string),
            }
        })
        .collect();
    let issues = index
        .issues()
        .iter()
        .map(|i| (i.is_error(), i.message(project)))
        .collect();
    (rows, issues)
}

/// A row title of at most 28 characters for a PLC issue: the sentence's
/// first words (the full sentence is in the detail).
fn issue_title(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= 28 {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(27).collect();
    cut.push('\u{2026}');
    cut
}

impl NovoApp {
    pub(in crate::app) fn plc_overview_window(&mut self, ctx: &egui::Context) {
        if !self.wb.plc.overview {
            return;
        }
        let Some(doc) = self.backend.document() else {
            self.wb.plc.overview = false;
            return;
        };
        let library = match self.canvas.schematic_ref() {
            Some(view) => view.editor.catalog.library(),
            None => novo_symbols::Library::shared(novo_symbols::Pack::Iec),
        };
        let (rows, issues) = overview(doc.project(), library);
        let mut open = true;
        let (mut add, mut renumber, mut workbench) = (false, false, false);
        let mut mark = None;
        // Below the menu bar: egui's own default place covers the menu names.
        crate::app::panel::dialog(ctx, "PLC overview", [460.0, 0.0])
            .id(crate::app::panel::keep_id(
                ctx,
                egui::Id::new("plc_overview"),
            ))
            .default_pos(egui::pos2(16.0, 56.0))
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Every PLC card of the project with its channels and addresses. Add a card \
here or renumber the addresses.",
                );
                if rows.is_empty() {
                    ui.label("The project has no PLC cards yet.");
                }
                ui.horizontal(|ui| {
                    add = ui.button("Add PLC card...").clicked();
                    renumber = ui
                        .add_enabled(!rows.is_empty(), egui::Button::new("Renumber I/O..."))
                        .clicked();
                    workbench = ui.button("PLC workbench").clicked();
                });
                ui.add_space(4.0);
                let mut by_station: BTreeMap<&str, Vec<&CardRow>> = BTreeMap::new();
                for r in &rows {
                    by_station.entry(r.station.as_str()).or_default().push(r);
                }
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        for (station, cards) in by_station {
                            ui.strong(if station.is_empty() {
                                "Station (unnamed)".to_owned()
                            } else {
                                format!("Station {station}")
                            });
                            for r in cards {
                                let title = format!(
                                    "{}  {}{}",
                                    r.tag,
                                    if r.layout.is_empty() {
                                        "no channels"
                                    } else {
                                        &r.layout
                                    },
                                    r.slot.map(|s| format!("  slot {s}")).unwrap_or_default()
                                ) + if r.safe { "  safety" } else { "" };
                                egui::CollapsingHeader::new(title)
                                    .id_salt(("plc_overview_card", &r.tag))
                                    .show(ui, |ui| {
                                        ui.weak(format!(
                                            "Inputs: {}   Outputs: {}",
                                            r.input.as_deref().unwrap_or("none"),
                                            r.output.as_deref().unwrap_or("none")
                                        ));
                                        if let Some(p) = &r.problem {
                                            crate::app::flags::inline::note_row(
                                                ui,
                                                novo_flags::Severity::Yellow,
                                                false,
                                                "Not a card layout",
                                                std::slice::from_ref(p),
                                            );
                                        }
                                        let mut safe = r.safe;
                                        if ui
                                            .checkbox(&mut safe, format!("Safety card {}", r.tag))
                                            .on_hover_text(
                                                "Its channels are marked as safety channels \
in the I/O list.",
                                            )
                                            .changed()
                                        {
                                            mark = Some((r.device, safe));
                                        }
                                        for (text, drawn) in &r.channels {
                                            ui.label(format!(
                                                "{text}{}",
                                                if *drawn { "   drawn" } else { "" }
                                            ));
                                        }
                                    });
                            }
                        }
                        if !issues.is_empty() {
                            ui.add_space(6.0);
                            ui.strong("Problems");
                            for (red, text) in &issues {
                                let severity = if *red {
                                    novo_flags::Severity::Red
                                } else {
                                    novo_flags::Severity::Yellow
                                };
                                crate::app::flags::inline::note_row(
                                    ui,
                                    severity,
                                    false,
                                    &issue_title(text),
                                    std::slice::from_ref(text),
                                );
                            }
                        }
                    });
            });
        if !open {
            self.wb.plc.overview = false;
        }
        if let Some((device, on)) = mark {
            self.set_safety_card(device, on);
        }
        if workbench {
            self.wb.plc.workbench.open = true;
            self.wb.plc.workbench.designing = false;
        }
        if add {
            self.open_plc_card_dialog();
        }
        if renumber {
            self.plc_renumber_io();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counts_make_a_layout_text() {
        let f = PlcCardForm {
            counts: [16, 8, 0, 2, 0],
            ..PlcCardForm::default()
        };
        assert_eq!(f.layout_text(), "DI16 DQ8 AI2");
        assert_eq!(PlcCardForm::default().layout_text(), "");
    }

    #[test]
    fn a_picked_module_gives_the_channels_whatever_the_counts_say() {
        let mut part = CatalogPart::new("Acme", "M-1");
        part.data.insert("plc_role".into(), Value::from("di"));
        part.data.insert("plc.channels".into(), Value::from("DI32"));
        let f = PlcCardForm {
            counts: [4, 0, 0, 0, 0],
            modules: vec![part],
            module: 1,
            ..PlcCardForm::default()
        };
        let (layout, ..) = f.check(&Project::new("t")).unwrap();
        assert_eq!(layout_string(&layout), "DI32");
    }

    #[test]
    fn an_empty_form_is_refused_and_a_bad_slot_is_named() {
        let project = Project::new("t");
        assert!(PlcCardForm::default().check(&project).is_err());
        let f = PlcCardForm {
            counts: [4, 0, 0, 0, 0],
            slot: "x".into(),
            ..PlcCardForm::default()
        };
        assert!(f.check(&project).unwrap_err().contains("slot"));
    }

    #[test]
    fn a_start_near_the_top_of_the_range_is_refused_not_overflowed() {
        let f = PlcCardForm {
            counts: [8, 0, 0, 0, 0],
            start_input: "4294967295".into(),
            ..PlcCardForm::default()
        };
        assert!(
            f.check(&Project::new("t"))
                .unwrap_err()
                .contains("too large")
        );
    }

    #[test]
    fn a_start_with_no_channels_there_or_odd_for_analog_is_refused() {
        let project = Project::new("t");
        let f = PlcCardForm {
            counts: [4, 0, 0, 0, 0],
            start_output: "8".into(),
            ..PlcCardForm::default()
        };
        assert!(f.check(&project).unwrap_err().contains("no output"));
        let f = PlcCardForm {
            counts: [0, 0, 0, 2, 0],
            start_input: "3".into(),
            ..PlcCardForm::default()
        };
        assert!(f.check(&project).unwrap_err().contains("even"));
    }
}

#[cfg(test)]
mod module_note_tests {
    use super::*;
    use novo_parts::Dimensions;

    #[test]
    fn a_size_or_heat_that_is_not_confirmed_says_so() {
        let mut part = CatalogPart {
            dimensions: Some(Dimensions {
                width_mm: 12.0,
                height_mm: 100.0,
                depth_mm: 70.0,
            }),
            ..CatalogPart::default()
        };
        part.data.insert("power_loss_w".into(), Value::Float(1.5));
        assert_eq!(module_note(&part), "12 mm wide (not confirmed), 1.5 W heat");
        part.dimensions_source = DataSource::Estimated;
        part.sources
            .insert("power_loss_w".into(), DataSource::Estimated);
        assert_eq!(
            module_note(&part),
            "12 mm wide (estimated), 1.5 W heat (estimated)"
        );
        part.dimensions_source = DataSource::MakerDatasheet;
        part.sources.clear();
        assert_eq!(module_note(&part), "12 mm wide, 1.5 W heat");
    }
}
