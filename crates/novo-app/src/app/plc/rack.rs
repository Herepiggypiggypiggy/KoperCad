//! The rack of the open project: every station's cards as modules on their rail, with used
//! and spare channels, safety cards and problems marked. A click opens the card: its
//! channels, their signals and where they are drawn, slot, station and start addresses.
//! Every change is one undo step.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use novo_core::{AnyId, DeviceId, DeviceTag, Project, SymbolId, Value};
use novo_plc::card::{CHANNEL, SIGNAL, SLOT, SPARE, STATION, start_key};
use novo_plc::{AddressStyle, ChannelType, PlcIndex, Space, cards, channel_key};
use novo_theme::{Palette, space};

use crate::app::{Level, NovoApp};

/// The size of a module on the rail, in points.
pub(super) const MODULE: egui::Vec2 = egui::vec2(46.0, 84.0);

/// What a module shows besides its labels.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Marks<'a> {
    /// One entry per channel: whether it is wired. Empty draws no dots.
    pub channels: &'a [bool],
    pub safe: bool,
    /// `Some(true)` for an error on the card, `Some(false)` for a warning.
    pub problem: Option<bool>,
    pub picked: bool,
}

/// Draws one module into `body`: terminal screws top and bottom, the type and the tag, one
/// dot per channel.
pub(super) fn paint_module(
    painter: &egui::Painter,
    body: egui::Rect,
    label: &str,
    caption: &str,
    marks: Marks<'_>,
    p: &Palette,
) {
    let zoom = body.width() / MODULE.x;
    let edge = match marks.problem {
        Some(true) => egui::Stroke::new(2.0, p.error),
        Some(false) => egui::Stroke::new(2.0, p.warning),
        None if marks.picked => egui::Stroke::new(2.0, p.accent),
        None => egui::Stroke::new(1.0, p.border_strong),
    };
    painter.rect(body, 2.0, p.raised, edge, egui::StrokeKind::Inside);
    if marks.safe {
        let stripe = egui::Rect::from_min_size(
            body.min + egui::vec2(2.0, 13.0 * zoom),
            egui::vec2(body.width() - 4.0, 3.0 * zoom),
        );
        painter.rect_filled(stripe, 0.0, p.warning);
    }
    for dx in [0.25, 0.5, 0.75] {
        for y in [body.top() + 7.0 * zoom, body.bottom() - 7.0 * zoom] {
            painter.circle_stroke(
                egui::pos2(body.left() + body.width() * dx, y),
                2.0 * zoom,
                egui::Stroke::new(1.0, p.text_tertiary),
            );
        }
    }
    let size = 11.0 * zoom;
    if size >= 5.0 {
        let dots = !marks.channels.is_empty();
        let lift = if dots { 8.0 } else { 0.0 };
        for (text, dy, colour) in [
            (label, -8.0 - lift, p.text_strong),
            (caption, 10.0 - lift, p.text_secondary),
        ] {
            painter.text(
                body.center() + egui::vec2(0.0, dy * zoom),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(size),
                colour,
            );
        }
    }
    // Up to 32 dots, eight to a row: filled when the channel is wired.
    for (i, wired) in marks.channels.iter().take(32).enumerate() {
        let at = egui::pos2(
            body.left() + (8.0 + (i % 8) as f32 * 4.3) * zoom,
            body.top() + (52.0 + (i / 8) as f32 * 5.0) * zoom,
        );
        if *wired {
            painter.circle_filled(at, 1.7 * zoom, p.accent);
        } else {
            painter.circle_stroke(at, 1.5 * zoom, egui::Stroke::new(1.0, p.text_tertiary));
        }
    }
}

/// One card as the rack shows it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Module {
    pub device: DeviceId,
    pub tag: String,
    pub station: String,
    pub slot: Option<u16>,
    pub layout: String,
    /// One entry per channel: whether it is drawn and has a wire on it.
    pub wired: Vec<bool>,
    /// Channels that are drawn but connected to nothing.
    pub loose: usize,
    pub safe: bool,
    pub problem: Option<bool>,
    /// The width in millimetres the card's part records, if it has one.
    pub width_mm: Option<f64>,
    pub start: [Option<u32>; 2],
}

fn width_of(project: &Project, device: DeviceId) -> Option<f64> {
    project.device(device)?.parts.iter().find_map(|&id| {
        match project.part(id)?.properties.get(novo_parts::keys::WIDTH_MM) {
            Some(Value::Float(w)) => Some(*w),
            Some(Value::Int(w)) => Some(*w as f64),
            _ => None,
        }
    })
}

/// The card and its channel symbols: a problem on any of them is the card's.
fn card_ids(index: &PlcIndex, card: DeviceId) -> Vec<AnyId> {
    std::iter::once(AnyId::Device(card))
        .chain(index.symbols_of(card).map(AnyId::Symbol))
        .collect()
}

/// Where the card's spare channels are drawn as spare, by channel key.
fn drawn_spares(project: &Project, card: DeviceId) -> BTreeMap<String, (String, SymbolId)> {
    project
        .symbols_of_device(card)
        .into_iter()
        .filter(|s| s.properties.contains_key(SPARE))
        .filter_map(|s| {
            let Some(Value::Text(key)) = s.properties.get(CHANNEL) else {
                return None;
            };
            let place = project.location_of(s.id)?.qualified(&DeviceTag::default());
            Some((key.clone(), (place, s.id)))
        })
        .collect()
}

/// Every card, in station and slot order.
pub(super) fn modules(project: &Project, index: &PlcIndex) -> Vec<Module> {
    let issues: Vec<(bool, Vec<AnyId>)> = index
        .issues()
        .iter()
        .map(|i| (i.is_error(), i.at()))
        .collect();
    index
        .cards()
        .iter()
        .map(|card| {
            let layout = card.channels();
            let channels: Vec<(ChannelType, u16)> = ChannelType::ALL
                .iter()
                .flat_map(|&kind| (0..layout.count(kind)).map(move |n| (kind, n)))
                .collect();
            let wired: Vec<bool> = channels
                .iter()
                .map(|&(kind, n)| index.wired(card.device, kind, n))
                .collect();
            let loose = channels
                .iter()
                .zip(&wired)
                .filter(|((kind, n), w)| !**w && !index.drawn(card.device, *kind, *n).is_empty())
                .count();
            let own = card_ids(index, card.device);
            let problem = issues
                .iter()
                .filter(|(_, ids)| ids.iter().any(|id| own.contains(id)))
                .map(|(red, _)| *red)
                .max();
            Module {
                device: card.device,
                tag: project
                    .device(card.device)
                    .map(|d| d.tag.to_string())
                    .unwrap_or_default(),
                station: card.station.clone(),
                slot: card.slot,
                layout: layout
                    .groups
                    .iter()
                    .map(|g| format!("{}{}", g.kind.code(), g.count))
                    .collect::<Vec<_>>()
                    .join(" "),
                wired,
                loose,
                safe: card.safe,
                problem,
                width_mm: width_of(project, card.device),
                start: card.start,
            }
        })
        .collect()
}

/// The new slots that move `device` one place left or right on its station: the two cards
/// swap slots and no other card moves, because a slot can be part of an address. Only a card
/// without a slot of its own is given one. Empty when the card is already at that end, or the
/// neighbor states the same slot.
pub(super) fn move_plan(modules: &[Module], device: DeviceId, right: bool) -> Vec<(DeviceId, u16)> {
    let Some(station) = modules.iter().find(|m| m.device == device) else {
        return Vec::new();
    };
    let order: Vec<&Module> = modules
        .iter()
        .filter(|m| m.station == station.station)
        .collect();
    let Some(i) = order.iter().position(|m| m.device == device) else {
        return Vec::new();
    };
    let j = if right {
        i.checked_add(1).filter(|&j| j < order.len())
    } else {
        i.checked_sub(1)
    };
    let Some(j) = j else {
        return Vec::new();
    };
    // Every slot a card states is kept, also one two cards state: nothing here may renumber a
    // card that does not move.
    let mut taken: BTreeSet<u16> = order.iter().filter_map(|m| m.slot).collect();
    let mut slots: Vec<u16> = Vec::new();
    for m in &order {
        let slot = m.slot.unwrap_or_else(|| {
            let mut free = slots.last().map_or(1, |&s| s.saturating_add(1));
            while taken.contains(&free) && free < u16::MAX {
                free += 1;
            }
            free
        });
        taken.insert(slot);
        slots.push(slot);
    }
    // Two cards in one slot cannot trade places.
    if slots[i] == slots[j] {
        return Vec::new();
    }
    slots.swap(i, j);
    order
        .iter()
        .zip(slots)
        .filter(|(m, slot)| m.slot != Some(*slot))
        .map(|(m, slot)| (m.device, slot))
        .collect()
}

/// Checks typed start bytes for `device` against the other cards of its station. An empty
/// text takes the start away.
pub(super) fn check_starts(
    project: &Project,
    device: DeviceId,
    texts: &[String; 2],
) -> Result<[Option<u32>; 2], String> {
    let all = cards(project);
    let card = all
        .iter()
        .find(|c| c.device == device)
        .ok_or("the card is gone")?;
    let layout = card.channels();
    let mut out = [None; 2];
    for space in Space::ALL {
        let text = texts[space as usize].trim();
        if text.is_empty() {
            continue;
        }
        let start: u32 = text
            .parse()
            .map_err(|_| "a start is a whole number of bytes".to_owned())?;
        let bytes = layout.bytes(space);
        if bytes == 0 {
            return Err("the card has no channels there".into());
        }
        if layout.has_analog(space) && !start.is_multiple_of(2) {
            return Err("a card with analog channels starts on an even byte".into());
        }
        let end = start.checked_add(bytes).ok_or("the start is too large")?;
        for other in all
            .iter()
            .filter(|c| c.device != device && c.station == card.station)
        {
            if let Some(r) = other.range(space)
                && start < r.end
                && r.start < end
            {
                let tag = project
                    .device(other.device)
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
        out[space as usize] = Some(start);
    }
    Ok(out)
}

/// What is being typed on the card that is open.
#[derive(Debug, Clone, Default)]
pub(crate) struct RackState {
    picked: Option<DeviceId>,
    station: String,
    slot: String,
    start: [String; 2],
    signal: Option<(SymbolId, String)>,
    problem: Option<String>,
    /// What the card stored when the boxes were filled.
    stored: Option<Stored>,
}

/// A card's station, slot and start bytes as the project holds them.
type Stored = (String, Option<u16>, [Option<u32>; 2]);

fn stored(m: &Module) -> Stored {
    (m.station.clone(), m.slot, m.start)
}

impl RackState {
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.picked.is_none()
    }

    fn open(&mut self, m: &Module) {
        self.picked = Some(m.device);
        self.station = m.station.clone();
        self.slot = m.slot.map(|s| s.to_string()).unwrap_or_default();
        self.start = m
            .start
            .map(|s| s.map(|s| s.to_string()).unwrap_or_default());
        self.signal = None;
        self.problem = None;
        self.stored = Some(stored(m));
    }

    /// Refills the boxes when the open card changed under them (undo, renumbering, a move).
    fn follow(&mut self, m: &Module) {
        if self.picked == Some(m.device) && self.stored != Some(stored(m)) {
            self.open(m);
        }
    }
}

/// What the rack asks the program to do.
pub(super) enum Edit {
    Safe(DeviceId, bool),
    Slots(Vec<(DeviceId, u16)>),
    Place(DeviceId),
    Starts(DeviceId),
    Signal(SymbolId, String),
    Show(AnyId),
    AddCard,
    Renumber,
}

/// The device part of a tag (`-A2` of `=PLC+CAB-A2`, `-X1:L-` of a terminal): the module has no
/// room for the rest.
fn short_tag(tag: &str) -> &str {
    let device = tag.split(':').next().unwrap_or(tag);
    device.rfind('-').map_or(tag, |i| &tag[i..])
}

/// The symbols of the open drawing standard, and the standard channel symbols of either
/// standard when the open library does not have them.
pub(super) struct RackSymbols<'a>(pub &'a novo_symbols::Library);

impl novo_plc::index::Functions for RackSymbols<'_> {
    fn function(&self, symbol: &novo_core::SymbolKey) -> Option<&str> {
        novo_plc::index::Functions::function(self.0, symbol)
            .or_else(|| novo_plc::index::FromKey.function(symbol))
    }
}

/// Another card of the same station that already sits in `slot`.
fn slot_taken(project: &Project, device: DeviceId, station: &str, slot: u16) -> Option<String> {
    cards(project)
        .iter()
        .find(|c| c.device != device && c.station == station && c.slot == Some(slot))
        .and_then(|c| project.device(c.device))
        .map(|d| d.tag.to_string())
}

/// The rails, one per station, and the open card below them.
fn draw(
    ui: &mut egui::Ui,
    project: &Project,
    index: &PlcIndex,
    state: &mut RackState,
) -> Option<Edit> {
    let p = Palette::of(ui);
    let modules = modules(project, index);
    let mut edit = None;
    ui.horizontal(|ui| {
        if ui.button("Add PLC card...").clicked() {
            edit = Some(Edit::AddCard);
        }
        if ui.button("Renumber I/O...").clicked() {
            edit = Some(Edit::Renumber);
        }
        ui.weak("I/O cards only. Click a module to see and change it.");
    });
    let mut stations: BTreeMap<&str, Vec<&Module>> = BTreeMap::new();
    for m in &modules {
        stations.entry(m.station.as_str()).or_default().push(m);
    }
    for (station, on) in stations {
        ui.add_space(space::M);
        let channels: usize = on.iter().map(|m| m.wired.len()).sum();
        let used: usize = on.iter().flat_map(|m| &m.wired).filter(|w| **w).count();
        let loose: usize = on.iter().map(|m| m.loose).sum();
        let width: f64 = on.iter().filter_map(|m| m.width_mm).sum();
        let unknown = on.iter().filter(|m| m.width_mm.is_none()).count();
        let name = if station.is_empty() {
            "Station (unnamed)".to_owned()
        } else {
            format!("Station {station}")
        };
        let mut facts = format!(
            "{used} of {channels} channels wired, {} spare",
            channels - used - loose
        );
        if loose > 0 {
            facts.push_str(&format!(", {loose} drawn but not connected"));
        }
        if unknown < on.len() {
            facts.push_str(&format!(", cards {width:.0} mm wide by their part records"));
            if unknown > 0 {
                facts.push_str(&format!(" ({unknown} without a width)"));
            }
        }
        ui.horizontal(|ui| {
            ui.strong(name);
            ui.weak(facts);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for m in on {
                let (rect, response) = ui.allocate_exact_size(MODULE * 1.5, egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        format!("Module {}", short_tag(&m.tag)),
                    )
                });
                paint_module(
                    ui.painter(),
                    rect,
                    &m.layout,
                    short_tag(&m.tag),
                    Marks {
                        channels: &m.wired,
                        safe: m.safe,
                        problem: m.problem,
                        picked: state.picked == Some(m.device),
                    },
                    p,
                );
                let slot = m
                    .slot
                    .map_or_else(|| "no slot".to_owned(), |s| format!("slot {s}"));
                if response
                    .on_hover_text(format!("{}  {}  {slot}", m.tag, m.layout))
                    .clicked()
                    // Opening the open card again would drop what is typed in its boxes.
                    && state.picked != Some(m.device)
                {
                    state.open(m);
                }
            }
        });
    }
    if let Some(m) = modules.iter().find(|m| Some(m.device) == state.picked) {
        ui.add_space(space::M);
        ui.separator();
        state.follow(m);
        card_detail(ui, project, index, &modules, m, state, &mut edit);
    }
    edit
}

/// The slot `m` states together with its neighbor on that side.
fn shared_slot(modules: &[Module], m: &Module, right: bool) -> Option<u16> {
    let order: Vec<&Module> = modules.iter().filter(|o| o.station == m.station).collect();
    let i = order.iter().position(|o| o.device == m.device)?;
    let j = if right {
        i.checked_add(1)
    } else {
        i.checked_sub(1)
    }?;
    m.slot
        .filter(|&s| order.get(j).is_some_and(|o| o.slot == Some(s)))
}

fn card_detail(
    ui: &mut egui::Ui,
    project: &Project,
    index: &PlcIndex,
    modules: &[Module],
    m: &Module,
    state: &mut RackState,
    edit: &mut Option<Edit>,
) {
    let p = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.strong(format!("Card {}  {}", m.tag, m.layout));
        let mut safe = m.safe;
        if ui.checkbox(&mut safe, "Safety card").changed() {
            *edit = Some(Edit::Safe(m.device, safe));
        }
        for (label, right) in [("Move left", false), ("Move right", true)] {
            let plan = move_plan(modules, m.device, right);
            let mut button = ui.add_enabled(!plan.is_empty(), egui::Button::new(label));
            if index.style == AddressStyle::Rockwell {
                button = button.on_hover_text(
                    "The slot is part of a Rockwell address: moving changes the addresses of both cards.",
                );
            }
            if let Some(slot) = shared_slot(modules, m, right) {
                button = button.on_disabled_hover_text(format!(
                    "Two cards are in slot {slot}: give one of them its own slot first."
                ));
            }
            if button.clicked() {
                *edit = Some(Edit::Slots(plan));
            }
        }
    });
    let own = card_ids(index, m.device);
    for issue in index.issues() {
        if issue.at().iter().any(|id| own.contains(id)) {
            let colour = if issue.is_error() { p.error } else { p.warning };
            ui.colored_label(colour, issue.message(project));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Station");
        ui.add(egui::TextEdit::singleline(&mut state.station).desired_width(110.0));
        ui.label("Slot");
        ui.add(egui::TextEdit::singleline(&mut state.slot).desired_width(40.0));
        if ui.button("Set place").clicked() {
            *edit = Some(Edit::Place(m.device));
        }
        // Rockwell addresses name the slot, so there are no start bytes to set.
        if index.style != AddressStyle::Rockwell {
            ui.separator();
            ui.label("Input byte");
            ui.add(egui::TextEdit::singleline(&mut state.start[0]).desired_width(50.0));
            ui.label("Output byte");
            ui.add(egui::TextEdit::singleline(&mut state.start[1]).desired_width(50.0));
            if ui.button("Set addresses").clicked() {
                *edit = Some(Edit::Starts(m.device));
            }
        }
    });
    if let Some(problem) = &state.problem {
        ui.colored_label(p.warning, problem);
    }
    let rows: Vec<_> = index
        .io_rows_with(project, &project.netlist())
        .into_iter()
        .filter(|r| r.card == m.device)
        .collect();
    let spares = drawn_spares(project, m.device);
    egui::Grid::new("plc_rack_channels")
        .num_columns(5)
        .striped(true)
        .spacing([space::L, 4.0])
        .show(ui, |ui| {
            for head in ["Address", "Signal", "Wired to", "Terminals", "Drawn at"] {
                ui.weak(head);
            }
            ui.end_row();
            for row in &rows {
                ui.label(row.address.as_deref().unwrap_or("no address"));
                let symbol = row.drawn_at.as_ref().and_then(|(_, id)| match id {
                    AnyId::Symbol(s) => Some(*s),
                    _ => None,
                });
                match symbol {
                    Some(symbol) => {
                        let mut text = match &state.signal {
                            Some((s, t)) if *s == symbol => t.clone(),
                            _ => row.signal.clone(),
                        };
                        let r = ui.add_sized([210.0, 20.0], egui::TextEdit::singleline(&mut text));
                        if r.changed() {
                            state.signal = Some((symbol, text.clone()));
                        }
                        if r.lost_focus()
                            && state.signal.as_ref().is_some_and(|(s, _)| *s == symbol)
                        {
                            state.signal = None;
                            // Escape leaves the box without keeping what was typed
                            let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            if !escaped && text.trim() != row.signal {
                                *edit = Some(Edit::Signal(symbol, text));
                            }
                        }
                    }
                    None => {
                        ui.weak("spare");
                    }
                }
                let names = |list: &[(String, AnyId)]| {
                    list.iter()
                        .map(|(t, _)| short_tag(t))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                ui.label(names(&row.connected));
                ui.label(names(&row.terminals));
                match (&row.drawn_at, symbol) {
                    (Some((place, _)), Some(symbol)) => {
                        if ui
                            .link(place)
                            .on_hover_text("Show it on the drawing")
                            .clicked()
                        {
                            *edit = Some(Edit::Show(symbol.into()));
                        }
                    }
                    _ => match spares.get(&channel_key(row.kind, row.channel)) {
                        Some((place, symbol)) => {
                            if ui
                                .link(place)
                                .on_hover_text("Drawn as spare; show it on the drawing")
                                .clicked()
                            {
                                *edit = Some(Edit::Show((*symbol).into()));
                            }
                        }
                        None => {
                            ui.weak("not drawn");
                        }
                    },
                }
                ui.end_row();
            }
        });
}

impl NovoApp {
    /// The rack of the open project inside a window; returns what it asks for.
    pub(super) fn plc_rack_ui(&self, ui: &mut egui::Ui, state: &mut RackState) -> Option<Edit> {
        let doc = self.backend.document()?;
        let index = PlcIndex::build(doc.project(), &RackSymbols(self.plc_library()));
        draw(ui, doc.project(), &index, state)
    }

    /// The library the rack and the handover workbook read the drawing with.
    pub(super) fn plc_library(&self) -> &novo_symbols::Library {
        match self.canvas.schematic_ref() {
            Some(view) => view.editor.catalog.library(),
            None => novo_symbols::Library::shared(novo_symbols::Pack::Iec),
        }
    }

    /// Makes a change the rack asked for, as one undo step.
    pub(super) fn plc_rack_edit(&mut self, edit: Edit, state: &mut RackState) {
        match edit {
            Edit::Safe(device, on) => self.set_safety_card(device, on),
            Edit::Show(source) => self.jump_to_source(source),
            Edit::AddCard => self.open_plc_card_dialog(),
            Edit::Renumber => self.plc_renumber_io(),
            Edit::Slots(plan) => {
                self.plc_transact("Move PLC card", |tx| {
                    for (device, slot) in &plan {
                        tx.set_property(*device, SLOT, Some(Value::Int(i64::from(*slot))))?;
                    }
                    Ok(())
                });
            }
            Edit::Place(device) => {
                let slot = match state.slot.trim() {
                    "" => None,
                    s => match s.parse::<u16>() {
                        Ok(n) => Some(Value::Int(i64::from(n))),
                        Err(_) => {
                            state.problem = Some("the slot must be a number".into());
                            return;
                        }
                    },
                };
                let station = state.station.trim().to_owned();
                if let Some(Value::Int(n)) = &slot
                    && let Some(doc) = self.backend.document()
                    && let Some(other) = slot_taken(doc.project(), device, &station, *n as u16)
                {
                    state.problem = Some(format!("slot {n} is taken by {other}"));
                    return;
                }
                state.problem = None;
                let station = (!station.is_empty()).then(|| Value::from(station.as_str()));
                self.plc_transact("Place PLC card", |tx| {
                    tx.set_property(device, STATION, station)?;
                    tx.set_property(device, SLOT, slot)
                });
            }
            Edit::Starts(device) => {
                let Some(doc) = self.backend.document() else {
                    return;
                };
                match check_starts(doc.project(), device, &state.start) {
                    Ok(starts) => {
                        state.problem = None;
                        self.plc_transact("Set PLC card addresses", |tx| {
                            for space in Space::ALL {
                                let value =
                                    starts[space as usize].map(|s| Value::Int(i64::from(s)));
                                tx.set_property(device, start_key(space), value)?;
                            }
                            Ok(())
                        });
                    }
                    Err(e) => state.problem = Some(e),
                }
            }
            Edit::Signal(symbol, text) => {
                let text = text.trim().to_owned();
                let value = (!text.is_empty()).then(|| Value::from(text.as_str()));
                self.plc_transact("Name PLC signal", |tx| {
                    tx.set_property(symbol, SIGNAL, value)
                });
            }
        }
    }

    fn plc_transact(
        &mut self,
        label: &str,
        change: impl FnOnce(&mut novo_core::Tx) -> novo_core::Result<()>,
    ) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact(label, change) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.message(Level::Error, format!("Could not change it: {e}")),
        }
    }
}

#[cfg(test)]
#[path = "rack_tests.rs"]
mod tests;
