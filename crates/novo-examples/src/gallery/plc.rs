//! The PLC cabinet example: 230 V incoming, 24 V DC with protected branches, a CPU and three I/O
//! cards with the field wiring on terminal strips, every channel drawn as a channel symbol of its
//! card, over six pages. Illustrative: sizes and ratings are planning values.
//!
//! Its source is the spec folder `examples/plc-cabinet/`, built by the generic builder.

use novo_core::{DeviceId, Placement};
use novo_core::{Document, Result as ModelResult, Rotation, SymbolId, Tx, Value};
use novo_symbols::{Library, Pack};

/// What the project is called (the spec's name).
pub const PLC_EXAMPLE_NAME: &str = "PLC cabinet (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_plc_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::plc_cabinet();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "PLC cabinet example".into(),
            reason: e.to_string(),
        })
}

/// A PLC card's catalog-like part: planning values and its channel layout.
pub fn card_part(
    tx: &mut Tx<'_>,
    order: &str,
    description: &str,
    channels: &str,
    loss_w: f64,
) -> ModelResult<novo_core::PartId> {
    let part = tx.add_part("Generic", order)?;
    tx.update::<novo_core::Part>(part, |p| {
        p.description = description.into();
        p.type_number = order.into();
        p.properties
            .insert("plc.channels".into(), Value::from(channels));
        for (key, value) in [("width_mm", 22.5), ("height_mm", 117.0), ("depth_mm", 75.0)] {
            p.properties.insert(key.into(), Value::Float(value));
        }
        p.properties
            .insert("power_loss_w".into(), Value::Float(loss_w));
        p.properties
            .insert("max_ambient_c".into(), Value::Float(60.0));
        p.properties.insert(
            novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
            Value::Text("estimated".into()),
        );
    })?;
    Ok(part)
}

/// A channel symbol of `card` with its channel named (`DI 3`), placed without a wire: the spec
/// builder draws the wire from `wiring.toml`.
pub fn place_card_channel(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    card: DeviceId,
    channel: &str,
    key: &str,
    origin: (f64, f64),
    rotation: u16,
) -> ModelResult<SymbolId> {
    let library = Library::shared(Pack::Iec);
    let symbol = library.get(key).expect("the channel symbol");
    let mut pins = novo_editor::catalog::model_pins(symbol);
    // A library channel symbol has one terminal, "1". On a card every channel has its own, so
    // number it after the channel (`DI 0` is terminal 1), or six inputs all read as pin 1.
    let number = channel
        .rsplit(' ')
        .next()
        .and_then(|n| n.parse::<u16>().ok());
    if let ([pin], Some(n)) = (pins.as_mut_slice(), number) {
        pin.name = (n + 1).to_string();
    }
    let rotation = match rotation {
        90 => Rotation::R90,
        180 => Rotation::R180,
        270 => Rotation::R270,
        _ => Rotation::R0,
    };
    let placement = Placement {
        origin: novo_core::Point::new(origin.0, origin.1),
        rotation,
        mirrored: false,
    };
    let placed = tx.place_symbol(
        page,
        key,
        placement,
        pins,
        novo_core::SymbolRole::Device {
            device: card,
            main: false,
        },
    )?;
    tx.set_property(placed, novo_plc::card::CHANNEL, Some(Value::from(channel)))?;
    Ok(placed)
}
