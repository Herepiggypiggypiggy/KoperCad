//! `@example:roller-door-terminals`: the roller door with three screw terminals from a maker's data
//! sheets and one wire too big for them, so a lesson can show a range, a torque and a finding.
//!
//! Phoenix Contact UT 2,5 (3044076) and UT 2,5-PE (3044092), read from the maker's product PDFs:
//! <https://www.phoenixcontact.com/gb/products/3044076/pdf> and
//! <https://www.phoenixcontact.com/en-us/products/ground-terminal-block-ut-25-pe-3044092?type=pdf>
//! (M3, 0.5 to 0.6 Nm, 0.14 to 4 mm², strip 9 mm). The blue UT 2,5 BU (3044089), which the neutral
//! takes, states the same figures: <https://www.mouser.com/datasheet/2/324/4/3044089-1474094.pdf>.

use novo_core::{Command, DeviceKind, Endpoint, ModelError, Project, Record, SymbolRole};
use novo_parts::{AssignMode, CatalogPart, assign_part};

/// The size of the wire that does not fit, in mm².
const TOO_BIG_MM2: f64 = 6.0;

fn terminal(order: &str, type_number: &str, description: &str) -> Option<CatalogPart> {
    let point = |name: &str| {
        serde_json::json!({
            "name": name, "wire_mm2": [0.14, 4.0], "torque_nm": [0.5, 0.6], "strip_mm": 9.0
        })
    };
    serde_json::from_value(serde_json::json!({
        "manufacturer": "Phoenix Contact",
        "order_number": order,
        "type_number": type_number,
        "description": description,
        "letter_codes": ["X"],
        "function": "terminal",
        "data": { "connections": 2 },
        "terminals": [point("1"), point("2")],
        "sources": { "connection_data": "maker_datasheet" }
    }))
    .ok()
}

/// Gives every terminal strip the terminal blocks and makes one wire on a strip too big for them.
pub fn add_to(project: &mut Project) -> Result<(), ModelError> {
    let mut strips: Vec<_> = project
        .devices()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
        .map(|d| d.id)
        .collect();
    strips.sort_by_key(|id| id.raw());
    for part in [
        terminal("3044076", "UT 2,5", "Feed-through terminal block, screw"),
        terminal(
            "3044089",
            "UT 2,5 BU",
            "Feed-through terminal block, blue, screw",
        ),
        terminal(
            "3044092",
            "UT 2,5-PE",
            "Protective conductor terminal block, screw",
        ),
    ]
    .into_iter()
    .flatten()
    {
        // The example already orders some of these terminals, without the figures: add them to its part.
        let held = project
            .parts()
            .find(|p| p.order_number == part.order_number)
            .cloned();
        if let Some(mut held) = held {
            held.properties.extend(part.to_model(held.id).properties);
            let command = Command::Replace {
                record: Record::Part(held),
            };
            project.transact("Lesson terminals", |tx| tx.execute(command).map(drop))?;
        } else if let Some(command) = assign_part(project, &strips, &part, AssignMode::Add) {
            // One part at a time, so a later one does not take the id of an earlier one.
            project.transact("Lesson terminals", |tx| tx.execute(command).map(drop))?;
        }
    }
    let on_strip = |end: Endpoint| match end {
        Endpoint::Pin { symbol, .. } => project
            .symbol(symbol)
            .is_some_and(|s| matches!(s.role, SymbolRole::Terminal { .. })),
        _ => false,
    };
    let big = project
        .wires()
        .filter(|w| on_strip(w.from) || on_strip(w.to))
        .filter(|w| w.color.as_deref() != Some("GNYE"))
        // A wire that is a cable core would also differ from its core.
        .filter(|w| project.core_of_wire(w.id).is_none())
        .min_by_key(|w| w.id.raw())
        .cloned();
    if let Some(mut wire) = big {
        wire.cross_section_mm2 = Some(TOO_BIG_MM2);
        let command = Command::Replace {
            record: Record::Wire(wire),
        };
        project.transact("Lesson terminals", |tx| tx.execute(command).map(drop))?;
    }
    Ok(())
}
