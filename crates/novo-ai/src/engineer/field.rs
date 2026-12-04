//! Field wiring of a machine: signals that pass a terminal strip, and the cable plan.
//!
//! `connect` with `terminal` puts a feed-through terminal beside the first pin, wires the
//! pin to it and goes on from the terminal's other side to the second pin (on the same page
//! or, through a named continuation, on another), so a motor, sensor or push button in the
//! field reaches the cabinet through the strip -X, the way a panel builder wires it.
//! `add_cables` then turns the wires that leave the cabinet into cables, the same way the
//! Cables window proposes them: by location, grouped by device pair, sized by the cores.

use super::actions::{Env, run};
use super::link::{find_spot, pin_name_of};
use super::resolve::{PinRef, text_of};
use novo_core::{DeviceKind, Tx};
use novo_editor::edit::{self, PlaceOptions};
use serde_json::{Value, json};

const TERMINAL: &str = "iec/terminals/terminal";

pub fn connect_via_terminal(
    tx: &mut Tx<'_>,
    env: &Env<'_>,
    from: PinRef,
    to: PinRef,
    args: &Value,
) -> Result<String, String> {
    let sym = env
        .library
        .get(TERMINAL)
        .ok_or("the library has no feed-through terminal")?;
    let strip = match text_of(&args["terminal"]).filter(|t| t != "true") {
        // a named strip is used, and made when the project has none of that name yet, so a
        // machine can have one strip per field device group (X1 for the motors, X2 for sensors)
        Some(tag) => {
            Some(novo_terminals::strip_by_tag(tx, &tag).map_err(|e| format!("strip: {e}"))?)
        }
        // `true`: the project's only strip, else a new one; several strips need a name
        None => {
            let strips: Vec<_> = tx
                .project()
                .devices()
                .filter(|d| d.kind == DeviceKind::TerminalStrip)
                .map(|d| d.id)
                .collect();
            match strips.as_slice() {
                [] => None,
                [one] => Some(*one),
                many => {
                    let names: Vec<_> = many
                        .iter()
                        .filter_map(|id| tx.project().device(*id))
                        .map(|d| d.tag.to_string())
                        .collect();
                    return Err(format!(
                        "terminal: true is ambiguous with {} strips ({}); give the strip, e.g. \"terminal\": \"X2\"",
                        names.len(),
                        names.join(", ")
                    ));
                }
            }
        }
    };
    // The terminal is drawn beside the pin of the field device (the one with a location), so the
    // wire between them is the one that becomes a cable core; else beside the second pin.
    let located = |tx: &Tx<'_>, p: PinRef| {
        tx.project()
            .symbol(p.symbol)
            .and_then(|s| s.device())
            .and_then(|d| tx.project().device(d))
            .is_some_and(|d| !d.tag.location.is_empty())
    };
    let (from, to) = if located(tx, from) && !located(tx, to) {
        (from, to)
    } else {
        (to, from)
    };
    let pin = pin_name_of(tx, from)?;
    let placement = find_spot(tx, env, from, sym.bounds(), "a terminal")?;
    let options = PlaceOptions {
        strip,
        auto_connect: false,
        ..PlaceOptions::new()
    };
    let t = edit::place(tx, from.page, sym, placement, &options).map_err(|e| e.to_string())?;
    run(
        tx,
        env,
        "connect",
        &json!({"from": {"symbol_id": from.symbol.raw(), "pin": pin},
                "to": {"symbol_id": t.raw(), "pin": "1"}}),
    )?;
    let mut next = json!({"from": {"symbol_id": t.raw(), "pin": "2"}});
    if let Some(n) = text_of(&args["name"]) {
        next["name"] = json!(n);
    }
    next["to"] = json!({"symbol_id": to.symbol.raw(), "pin": pin_name_of(tx, to)?});
    run(tx, env, "connect", &next)?;
    let label = tx
        .project()
        .symbol(t)
        .and_then(|s| match &s.role {
            novo_core::SymbolRole::Terminal { terminals } => terminals.first().copied(),
            _ => None,
        })
        .and_then(|id| tx.project().terminal_designation(id))
        .unwrap_or_else(|| "a terminal".into());
    Ok(format!("Wire through terminal {label}"))
}

/// Cables for every wire that crosses a location boundary and is not on a cable yet.
pub fn add_cables(tx: &mut Tx<'_>, env: &Env<'_>, _args: &Value) -> Result<String, String> {
    let proposals = novo_cables::propose_cables(tx.project());
    if proposals.is_empty() {
        let places = tx
            .project()
            .devices()
            .filter(|d| !d.tag.location.is_empty())
            .count();
        return Err(format!(
            "no wire needs a cable: cables are proposed for wires between devices of different \
             locations (a field device is tagged +FLD-M1, the cabinet +CAB-K1) that run pin to \
             pin; {places} devices have a location now"
        ));
    }
    // the schedule is read before the cables are accepted: the ends are the proposals' own
    let device = |tx: &Tx<'_>, id| {
        tx.project()
            .device(id)
            .map(|d| d.tag.to_string())
            .unwrap_or_else(|| "?".into())
    };
    let schedule: Vec<String> = proposals
        .iter()
        .map(|p| {
            format!(
                "{} {}: {} to {}, {} wire{}",
                p.tag,
                p.cable_type.name(),
                device(tx, p.ends[0].device),
                device(tx, p.ends[1].device),
                p.wires.len(),
                if p.wires.len() == 1 { "" } else { "s" }
            )
        })
        .collect();
    novo_cables::accept_proposals(tx, &proposals, Some(env.catalog)).map_err(|e| e.to_string())?;
    Ok(format!(
        "{} Cable schedule: {}",
        novo_cables::summarize_proposals(&proposals),
        schedule.join("; ")
    ))
}

/// Gives every device of `ids` that has no location the cabinet location, so the field
/// devices are the only ones outside it. Terminal strips count as cabinet devices.
pub fn put_in_cabinet(
    tx: &mut Tx<'_>,
    cabinet: &str,
    only: &dyn Fn(u64) -> bool,
) -> Result<Vec<(String, String)>, String> {
    let todo: Vec<_> = tx
        .project()
        .devices()
        .filter(|d| only(d.id.raw()) && d.tag.location.is_empty())
        .filter(|d| !d.tag.product.is_empty() || d.kind == DeviceKind::TerminalStrip)
        .map(|d| (d.id, d.tag.clone()))
        .collect();
    let mut renamed = Vec::new();
    for (id, tag) in todo {
        let mut new = tag.clone();
        new.location = vec![cabinet.to_string()];
        if novo_editor::naming::tag_conflict(tx.project(), id, &new).is_some() {
            continue;
        }
        edit::rename(tx, id, new.clone()).map_err(|e| e.to_string())?;
        renamed.push((tag.to_string(), new.to_string()));
    }
    Ok(renamed)
}

/// One line per terminal strip with its terminal designations in order, for the answer:
/// `-X1: 1, 2, 3 (3 terminals); -X2: 1, 2 (2 terminals)`.
pub fn strip_summary(project: &novo_core::Project) -> String {
    let mut parts = Vec::new();
    for d in project
        .devices()
        .filter(|d| d.kind == DeviceKind::TerminalStrip)
    {
        let names: Vec<String> = project
            .terminals_of_strip(d.id)
            .iter()
            .map(|t| t.name.clone())
            .collect();
        if names.is_empty() {
            continue;
        }
        parts.push(format!(
            "{}: {} ({} terminal{})",
            d.tag,
            names.join(", "),
            names.len(),
            if names.len() == 1 { "" } else { "s" }
        ));
    }
    parts.join("; ")
}
