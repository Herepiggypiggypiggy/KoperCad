//! Plain JSON snapshots of a project (pages, devices, potentials, wires, nets).
//!
//! One definition for the scripting layer (`novo-py`, CLI) and the AI
//! assistant, so both see byte-identical lists.

use std::cmp::Ordering;

use novo_core::{Endpoint, PotentialId, Project, SymbolRole, natural_cmp};
use serde_json::{Value, json};

pub fn pages_json(p: &Project) -> Value {
    Value::Array(
        p.pages_in_order()
            .into_iter()
            .map(|page| json!({"id": page.id.raw(), "name": page.name, "title": page.title}))
            .collect(),
    )
}

pub fn devices_json(p: &Project) -> Value {
    let mut devices: Vec<_> = p.devices().collect();
    devices.sort_by(|a, b| natural_cmp(&a.tag.to_string(), &b.tag.to_string()));
    Value::Array(
        devices
            .into_iter()
            .map(|d| {
                json!({
                    "id": d.id.raw(),
                    "tag": d.tag.to_string(),
                    "description": d.description,
                    "kind": d.kind,
                })
            })
            .collect(),
    )
}

pub fn potentials_json(p: &Project) -> Value {
    let mut potentials: Vec<_> = p.potentials().collect();
    potentials.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Value::Array(
        potentials
            .into_iter()
            .map(|pot| {
                json!({
                    "id": pot.id.raw(),
                    "name": pot.name,
                    "kind": pot.kind,
                    "voltage": pot.voltage,
                    "voltage_basis": pot.properties.get("voltage_basis"),
                })
            })
            .collect(),
    )
}

/// How a netlist names an endpoint: `-K1:13` and `-X1:3` for devices and
/// terminals; `feed L1:1`, `ip A:1` and `symbol 12:1` for symbols without a
/// tag, so their pins stay distinct.
pub fn endpoint_name(p: &Project, end: Endpoint) -> String {
    let (symbol, pin) = match end {
        Endpoint::Pin { symbol, pin } => (symbol, pin),
        Endpoint::Junction { junction } => return junction.to_string(),
        Endpoint::Free { at } => return format!("open end ({:.1}, {:.1})", at.x, at.y),
    };
    let Some(instance) = p.symbol(symbol) else {
        return format!("{symbol} pin {pin}");
    };
    let pin_name = instance
        .pins
        .get(usize::from(pin))
        .map_or_else(|| pin.to_string(), |pin| pin.name.clone());
    match &instance.role {
        SymbolRole::Device { .. } | SymbolRole::Terminal { .. } => p
            .pin_designation(novo_core::PinRef::new(symbol, pin))
            .unwrap_or(pin_name),
        SymbolRole::PotentialFeed { potential } => {
            let name = p.potential(*potential).map_or("?", |pot| pot.name.as_str());
            format!("feed {name}:{pin_name}")
        }
        SymbolRole::Interruption { name } => format!("ip {name}:{pin_name}"),
        SymbolRole::Unassigned => format!("symbol {}:{pin_name}", symbol.raw()),
    }
}

fn potential_names(p: &Project, ids: &[PotentialId]) -> Vec<String> {
    let mut names: Vec<String> = ids
        .iter()
        .filter_map(|id| p.potential(*id).map(|pot| pot.name.clone()))
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names
}

pub fn wires_json(p: &Project) -> Value {
    let netlist = p.netlist();
    let mut wires: Vec<_> = p.wires().collect();
    wires.sort_by_key(|w| w.id);
    Value::Array(
        wires
            .into_iter()
            .map(|w| {
                let potentials = netlist
                    .net_of_wire(w)
                    .map(|net| potential_names(p, &netlist.net(net).potentials))
                    .unwrap_or_default();
                json!({
                    "id": w.id.raw(),
                    "page": w.page.raw(),
                    "from": endpoint_name(p, w.from),
                    "to": endpoint_name(p, w.to),
                    "number": w.number,
                    "potentials": potentials,
                    "carries": carries(p, &netlist, w.id),
                })
            })
            .collect(),
    )
}

/// What the model says a wire carries: its legend name, phase, voltage when stated
/// and whether the potential is declared on its net or carried in through
/// switching devices. Absent when the net has no potential.
fn carries(p: &Project, netlist: &novo_core::Netlist, wire: novo_core::WireId) -> Value {
    use novo_checks::potential_look::wire_potential;
    match wire_potential(p, netlist, wire) {
        None => Value::Null,
        Some(w) => json!({
            "label": w.label,
            "phase": w.phase.map(|p| p.name()),
            "voltage_v": w.voltage,
            "voltage_estimate": w.estimate,
            "how": w.origin.word(),
        }),
    }
}

pub fn nets_json(p: &Project) -> Value {
    let netlist = p.netlist();
    let mut nets: Vec<(Vec<String>, Value)> = netlist
        .nets()
        .iter()
        .map(|net| {
            let mut pins: Vec<String> = net
                .endpoints
                .iter()
                .filter(|e| e.as_pin().is_some())
                .map(|&e| endpoint_name(p, e))
                .collect();
            pins.sort_by(|a, b| natural_cmp(a, b));
            let junctions = net.endpoints.len() - pins.len();
            let value = json!({
                "pins": pins,
                "junctions": junctions,
                "wires": net.wires.iter().map(|w| w.raw()).collect::<Vec<_>>(),
                "potentials": potential_names(p, &net.potentials),
            });
            (pins, value)
        })
        .collect();
    nets.sort_by(|a, b| {
        a.0.iter()
            .zip(&b.0)
            .map(|(x, y)| natural_cmp(x, y))
            .find(|o| *o != Ordering::Equal)
            .unwrap_or_else(|| a.0.len().cmp(&b.0.len()))
    });
    Value::Array(nets.into_iter().map(|(_, v)| v).collect())
}
