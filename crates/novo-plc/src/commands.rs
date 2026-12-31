//! PLC edits as single transactions of existing model commands (plc.md
//! §10.4): each runs inside one [`Tx`], so it is one undo step on the path
//! scripts and the AI assistant share. Nothing here adds a `Command`
//! variant.

use novo_core::{
    DeviceId, DeviceKind, DeviceTag, Endpoint, ModelError, PageId, PartId, Pin, Placement, Project,
    Result, SymbolId, SymbolRole, Tx, Value,
};

use novo_wiring::edit::draw_wire;
use novo_wiring::geometry::Target;

use crate::card::{
    CHANNEL, CHANNELS, Card, SLOT, STATION, allocate, cards, name_terminals, one_cpu, start_key,
};
use crate::index::{Functions, PlcIndex, channel_key};
use crate::layout::{CardLayout, ChannelType, Space};

/// Where a new card's channels come from.
#[derive(Debug, Clone, PartialEq)]
pub enum NewCardLayout {
    /// A catalog part already in the project, with `plc.channels`.
    Part(PartId),
    /// A layout typed for a card without a part yet (`DI16`), stored on
    /// the device as an override.
    Typed(CardLayout),
}

/// Adds a PLC card: the device, its station and slot, its part or layout,
/// and its start addresses after every card already in the station.
/// Adding a card never moves another card's addresses.
pub fn add_card(
    tx: &mut Tx,
    tag: DeviceTag,
    description: &str,
    layout: NewCardLayout,
    station: &str,
    slot: Option<u16>,
) -> Result<DeviceId> {
    let card = tx.add_device_of_kind(tag, description, DeviceKind::Plc)?;
    if !station.is_empty() {
        tx.set_property(card, STATION, Some(Value::from(station)))?;
    }
    if let Some(slot) = slot {
        tx.set_property(card, SLOT, Some(Value::Int(i64::from(slot))))?;
    }
    match layout {
        NewCardLayout::Part(part) => tx.assign_part(card, part)?,
        NewCardLayout::Typed(layout) => {
            tx.set_property(card, CHANNELS, Some(Value::from(layout.to_string())))?;
        }
    }
    let device = tx
        .project()
        .device(card)
        .ok_or(ModelError::NotFound(card.into()))?;
    let read = Card::read(tx.project(), device).ok_or(ModelError::NotFound(card.into()))?;
    let layout = read.layout.map_err(|e| ModelError::Refused {
        what: "add card".into(),
        reason: e.to_string(),
    })?;
    for (key, value) in allocate(tx.project(), station, &layout, Some(card)) {
        tx.set_property(card, key, Some(value))?;
    }
    Ok(card)
}

/// Places a channel symbol of `card` and gives it the next channel of
/// `kind` not drawn yet (`"DI 3"`). `symbol` and `pins` come from the
/// symbol library, as for any placement. Fails when the card has no free
/// channel of that type.
#[allow(clippy::too_many_arguments)]
pub fn place_channel(
    tx: &mut Tx,
    functions: &dyn Functions,
    card: DeviceId,
    kind: ChannelType,
    page: PageId,
    symbol: &str,
    placement: Placement,
    pins: Vec<Pin>,
) -> Result<SymbolId> {
    let number = PlcIndex::build(tx.project(), functions)
        .next_channel(card, kind)
        .ok_or_else(|| ModelError::Refused {
            what: "place channel".into(),
            reason: format!("the card has no free {kind} channel"),
        })?;
    let layout = tx
        .project()
        .device(card)
        .and_then(|d| Card::read(tx.project(), d))
        .map(|c| c.channels())
        .unwrap_or_default();
    let mut pins = pins;
    name_terminals(&layout, kind, number, &mut pins);
    let placed = tx.place_symbol(
        page,
        symbol,
        placement,
        pins,
        SymbolRole::Device {
            device: card,
            main: false,
        },
    )?;
    tx.set_property(
        placed,
        CHANNEL,
        Some(Value::from(channel_key(kind, number))),
    )?;
    Ok(placed)
}

/// The channel type `to plc` gives a signal symbol, from its function: a
/// contact (NO, NC or changeover; fault and E-stop feedback is usually NC)
/// is read on a DI, a transmitter or RTD on an AI, and a coil, valve, lamp,
/// horn, bell or buzzer is driven from a DQ. `None` for anything else.
pub fn signal_channel_type(function: &str) -> Option<ChannelType> {
    let head = function.split('.').next().unwrap_or("");
    match head {
        "contact" => Some(ChannelType::DigitalInput),
        "sensor" => Some(ChannelType::AnalogInput),
        "coil" | "signal" => Some(ChannelType::DigitalOutput),
        _ => None,
    }
}

/// `to plc`: places the next free channel of the right type for `signal`
/// on `card` and connects it to the signal's pin, in one step.
#[allow(clippy::too_many_arguments)]
pub fn to_plc(
    tx: &mut Tx,
    functions: &dyn Functions,
    card: DeviceId,
    signal: Endpoint,
    kind: ChannelType,
    symbol: &str,
    placement: Placement,
    pins: Vec<Pin>,
) -> Result<SymbolId> {
    let page = signal
        .as_pin()
        .and_then(|p| tx.project().symbol(p.symbol))
        .map(|s| s.page)
        .ok_or_else(|| ModelError::Refused {
            what: "to plc".into(),
            reason: "it needs a pin to connect".into(),
        })?;
    let placed = place_channel(tx, functions, card, kind, page, symbol, placement, pins)?;
    // Routed like a drawn wire, so it bends around other wires and is
    // refused with the same reason when it would run along one.
    let to = Endpoint::pin(placed, 0);
    let target = |end: Endpoint| {
        tx.project()
            .endpoint_position(end)
            .map(|at| Target::Endpoint(end, at))
            .ok_or_else(|| ModelError::Refused {
                what: "to plc".into(),
                reason: "a pin has no position".into(),
            })
    };
    let (from, to) = (target(signal)?, target(to)?);
    draw_wire(tx, page, from, &[], to)?;
    Ok(placed)
}

/// One start address `renumber io` would change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartMove {
    pub card: DeviceId,
    pub space: Space,
    pub from: Option<u32>,
    pub to: u32,
}

/// What `renumber io` would do to a station: its cards re-packed in slot
/// order from byte 0 in each space, analog cards on a word. Shown as the
/// preview.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenumberPlan {
    /// Start addresses that move; empty when nothing moves.
    pub moves: Vec<StartMove>,
    /// Cards left where they are because their layout does not parse, so
    /// their size is unknown. The preview lists them; their ranges are not
    /// reserved, so fix the layout and renumber again.
    pub skipped: Vec<DeviceId>,
}

impl RenumberPlan {
    /// True when nothing moves and nothing was skipped.
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.skipped.is_empty()
    }
}

/// How a station's addresses are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressRules {
    /// First byte of the digital cards, in both inputs and outputs.
    pub digital_start: u32,
    /// First byte of the analog cards; `None` packs them after the digital ones.
    pub analog_start: Option<u32>,
    /// Every card starts on a multiple of this many bytes (analog cards at least on a word).
    pub align: u32,
}

impl Default for AddressRules {
    fn default() -> Self {
        AddressRules {
            digital_start: 0,
            analog_start: None,
            align: 1,
        }
    }
}

/// Plans `renumber io` for one station.
pub fn renumber_plan(project: &Project, station: &str) -> RenumberPlan {
    renumber_plan_with(project, station, &AddressRules::default())
}

/// [`renumber_plan`] with the user's own rules. Where the stations are I/O of one CPU
/// ([`ONE_CPU`](crate::card::ONE_CPU)), every station's cards are planned in one run, the CPU's
/// rack first and then the nodes in the order their addresses have now. A card with analog channels in a space counts as
/// analog there. With a separate analog start, digital cards that would run into it are followed
/// by the analog block instead, so no two cards ever share an address.
pub fn renumber_plan_with(project: &Project, station: &str, rules: &AddressRules) -> RenumberPlan {
    let mut plan = RenumberPlan::default();
    let align = rules.align.max(1);
    let mut laid = Vec::new();
    let shared = one_cpu(project);
    let mut all = cards(project);
    if shared {
        let mut first: std::collections::BTreeMap<String, u32> = Default::default();
        for c in &all {
            let at = first.entry(c.station.clone()).or_insert(u32::MAX);
            *at = c.start.iter().flatten().fold(*at, |a, &b| a.min(b));
        }
        all.sort_by_key(|c| (!c.station.is_empty(), first[&c.station], c.station.clone()));
    }
    for card in all.iter().filter(|c| shared || c.station == station) {
        match &card.layout {
            Ok(layout) => laid.push((card.device, card.start, layout.clone())),
            Err(_) => plan.skipped.push(card.device),
        }
    }
    for space in Space::ALL {
        let mut digital = rules.digital_start;
        // where the digital block ends, so that the analog block never overlaps it
        let digital_end = laid
            .iter()
            .filter(|(_, _, l)| l.bytes(space) > 0 && !l.has_analog(space))
            .fold(rules.digital_start, |end, (_, _, l)| {
                end.next_multiple_of(align) + l.bytes(space)
            });
        let mut analog = rules.analog_start.map(|a| a.max(digital_end));
        for (device, start, layout) in &laid {
            let bytes = layout.bytes(space);
            if bytes == 0 {
                continue;
            }
            let is_analog = layout.has_analog(space);
            let cursor = match analog.as_mut() {
                Some(a) if is_analog => a,
                _ => &mut digital,
            };
            let step = if is_analog { align.max(2) } else { align };
            *cursor = cursor.next_multiple_of(step);
            let from = start[space as usize];
            if from != Some(*cursor) {
                plan.moves.push(StartMove {
                    card: *device,
                    space,
                    from,
                    to: *cursor,
                });
            }
            *cursor += bytes;
        }
    }
    plan
}

/// Applies a [`renumber_plan`]: the only edit that moves addresses.
pub fn apply_renumber(tx: &mut Tx, plan: &RenumberPlan) -> Result<()> {
    for m in &plan.moves {
        tx.set_property(
            m.card,
            start_key(m.space),
            Some(Value::Int(i64::from(m.to))),
        )?;
    }
    Ok(())
}
