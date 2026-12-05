//! Sources declared where they are: the output of a drive, a power supply or
//! a transformer defines a potential of its own, so everything wired to it
//! knows what it carries without anyone drawing a feed symbol after it.
//!
//! The rule reads the symbol's behaviour (`converter` and `transformer`
//! with their ports), never a pin-name guess about a wire:
//!
//! | Symbol | Output pins | Potentials declared |
//! | --- | --- | --- |
//! | converter ac to ac (frequency drive) | `U V W` | `U`, `V`, `W` (line, the three drive phases) |
//! | converter ac or dc to dc (power supply) | `L+ M` | `+24V` (DC plus), `0V` (DC minus) |
//! | transformer | secondary | `T1-2U1`, `T1-2U2` ... (line; the tag keeps a secondary its own) |
//! | converter that `carries` (soft starter) | `2T1 4T2 6T3` | none: L1, L2, L3 pass through |
//!
//! A DC output is named `+24V` unless the device or its part states
//! `output_voltage_v`, then `+12V` and so on. The voltage of a transformer
//! secondary comes from `secondary_voltage_v` when stated; nothing is
//! assumed otherwise, and a potential without a voltage says so.

use novo_core::{
    Device, DeviceId, Endpoint, PotentialId, PotentialKind, Project, Result, SymbolId, SymbolRole,
    Tx, Value,
};
use novo_symbols::Symbol;

use crate::catalog::{Catalog, model_groups};
use crate::edit::find_or_add_potential;

/// Key of the DC output voltage of a supply, on the device or its part.
pub const OUTPUT_VOLTAGE_V: &str = "output_voltage_v";
/// Key of the secondary voltage of a transformer.
pub const SECONDARY_VOLTAGE_V: &str = "secondary_voltage_v";

/// Property of a potential whose voltage is assumed, not stated; value
/// [`ASSUMED`]. Shown as `(estimate)` where the potential is named.
pub const VOLTAGE_BASIS: &str = "voltage_basis";
pub const ASSUMED: &str = "assumed";

/// One output pin of a source and the potential it defines.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// Index of the pin on the symbol.
    pub pin: u16,
    pub name: String,
    pub kind: PotentialKind,
    pub voltage: Option<f64>,
    /// The name carries an assumption: a supply that states no output
    /// voltage is named `+24V` as the usual control voltage, not as a fact.
    pub assumed: bool,
}

/// The potentials a symbol's output pins define. `tag` is the device's
/// product code (`T1`), `voltage` what the device states for its output.
pub fn outputs(symbol: &Symbol, tag: Option<&str>, voltage: Option<f64>) -> Vec<Output> {
    let b = &symbol.behavior;
    let ports = b.ports();
    let [_, output] = &ports[..] else {
        return Vec::new();
    };
    let pin = |id: &str| {
        symbol
            .connections
            .iter()
            .position(|c| c.id == id)
            .and_then(|i| u16::try_from(i).ok())
    };
    let out = |id: &str, name: String, kind, voltage, assumed| {
        pin(id).map(|pin| Output {
            pin,
            name,
            kind,
            voltage,
            assumed,
        })
    };
    let param = |key: &str| b.params.get(key).and_then(|v| v.as_str());
    match b.kind.as_str() {
        "converter" => {
            if b.params.get("carries").and_then(|v| v.as_bool()) == Some(true) {
                return Vec::new();
            }
            match (param("output"), output.as_slice()) {
                (Some("dc"), [plus, minus]) => {
                    let name = match voltage {
                        Some(v) => format!("+{}V", trimmed(v)),
                        None => "+24V".to_owned(),
                    };
                    [
                        out(
                            plus,
                            name,
                            PotentialKind::DcPositive,
                            voltage,
                            voltage.is_none(),
                        ),
                        out(minus, "0V".into(), PotentialKind::DcNegative, None, false),
                    ]
                    .into_iter()
                    .flatten()
                    .collect()
                }
                (Some("ac"), pins) => pins
                    .iter()
                    .filter_map(|id| out(id, (*id).to_owned(), PotentialKind::Line, voltage, false))
                    .collect(),
                _ => Vec::new(),
            }
        }
        "transformer" => {
            let tag = tag.unwrap_or("T");
            output
                .iter()
                .filter_map(|id| {
                    out(
                        id,
                        format!("{tag}-{id}"),
                        PotentialKind::Line,
                        voltage,
                        false,
                    )
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn trimmed(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

/// A number the device states under `key`, else its first part that does.
fn stated(project: &Project, device: &Device, key: &str) -> Option<f64> {
    device.properties.get(key).and_then(number).or_else(|| {
        device
            .parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| p.properties.get(key).and_then(number))
    })
}

fn voltage_of(project: &Project, device: DeviceId, symbol: &Symbol) -> Option<f64> {
    let d = project.device(device)?;
    let key = if symbol.behavior.kind == "transformer" {
        SECONDARY_VOLTAGE_V
    } else {
        OUTPUT_VOLTAGE_V
    };
    stated(project, d, key)
}

fn tag_of(project: &Project, device: DeviceId) -> Option<String> {
    project
        .device(device)?
        .tag
        .product
        .last()
        .cloned()
        .filter(|t| !t.is_empty())
}

/// The potential an output defines, created when missing. A new potential
/// named on an assumption says so (`voltage_basis`); one that exists
/// already is left as it is, whoever made it.
fn declare_potential(tx: &mut Tx<'_>, o: &Output) -> Result<PotentialId> {
    let existed = tx.project().potentials().any(|p| p.name == o.name);
    let id = find_or_add_potential(tx, &o.name, o.kind, o.voltage)?;
    if o.assumed && !existed {
        tx.set_property(id, VOLTAGE_BASIS, Some(ASSUMED.into()))?;
    }
    Ok(id)
}

/// Declares the outputs of one placed source symbol on its pins. Pins that
/// already define a potential are left alone. Returns how many were set.
pub fn declare(tx: &mut Tx<'_>, instance: SymbolId, symbol: &Symbol) -> Result<usize> {
    let Some(SymbolRole::Device { device, .. }) =
        tx.project().symbol(instance).map(|s| s.role.clone())
    else {
        return Ok(0);
    };
    let (tag, voltage) = (
        tag_of(tx.project(), device),
        voltage_of(tx.project(), device, symbol),
    );
    let mut set = 0;
    for o in outputs(symbol, tag.as_deref(), voltage) {
        let taken = tx
            .project()
            .symbol(instance)
            .is_some_and(|s| s.feeds.iter().any(|f| f.pin == o.pin));
        if taken {
            continue;
        }
        let id: PotentialId = declare_potential(tx, &o)?;
        tx.set_pin_feed(instance, o.pin, Some(id))?;
        set += 1;
    }
    Ok(set)
}

/// Declares the sources of every source device in the project that does not
/// have them yet, and gives soft starters drawn before their phases passed
/// through the pass-through poles they now have. A net that already defines
/// a potential (a feed symbol drawn after the source by hand) is kept as it
/// is. Returns how many pins and poles were changed.
pub fn declare_all(tx: &mut Tx<'_>, catalog: &Catalog) -> Result<usize> {
    let ids: Vec<SymbolId> = tx.project().symbols().map(|s| s.id).collect();
    let mut changed = 0;
    for id in ids {
        let Some(inst) = tx.project().symbol(id) else {
            continue;
        };
        let Some(symbol) = catalog.get(&inst.symbol.0) else {
            continue;
        };
        if !matches!(inst.role, SymbolRole::Device { .. }) {
            continue;
        }
        if inst.pass_through.is_empty() {
            let (_, pass) = model_groups(symbol);
            if !pass.is_empty() {
                tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = pass)?;
                changed += 1;
            }
        }
        let netlist = tx.project().netlist();
        let defined = |pin: u16| {
            netlist
                .net_of(Endpoint::Pin { symbol: id, pin })
                .is_some_and(|n| !netlist.net(n).defined.is_empty())
        };
        let skip: Vec<u16> = (0..symbol.connections.len())
            .filter_map(|p| u16::try_from(p).ok())
            .filter(|p| defined(*p))
            .collect();
        let SymbolRole::Device { device, .. } = tx
            .project()
            .symbol(id)
            .map(|s| s.role.clone())
            .unwrap_or(SymbolRole::Unassigned)
        else {
            continue;
        };
        let (tag, voltage) = (
            tag_of(tx.project(), device),
            voltage_of(tx.project(), device, symbol),
        );
        for o in outputs(symbol, tag.as_deref(), voltage) {
            let taken = skip.contains(&o.pin)
                || tx
                    .project()
                    .symbol(id)
                    .is_some_and(|s| s.feeds.iter().any(|f| f.pin == o.pin));
            if taken {
                continue;
            }
            let pid = declare_potential(tx, &o)?;
            tx.set_pin_feed(id, o.pin, Some(pid))?;
            changed += 1;
        }
    }
    Ok(changed + declare_plc_outputs(tx, catalog)?)
}

/// A digital PLC output channel sources the output supply of its card: the
/// potential on the `L+` pin of the card's supply connection (same device).
/// Only where that net carries exactly one DC plus potential, and the
/// channel's own net does not define one yet. Returns how many channels
/// were declared.
pub fn declare_plc_outputs(tx: &mut Tx<'_>, catalog: &Catalog) -> Result<usize> {
    use std::collections::BTreeMap;
    let mut supply: BTreeMap<DeviceId, (SymbolId, u16)> = BTreeMap::new();
    let mut channels: Vec<(DeviceId, SymbolId)> = Vec::new();
    for s in tx.project().symbols() {
        let SymbolRole::Device { device, .. } = s.role else {
            continue;
        };
        let Some(sym) = catalog.get(&s.symbol.0) else {
            continue;
        };
        match sym.function.as_str() {
            "plc.supply" => {
                if let Some(pin) = sym.connections.iter().position(|c| c.id == "L+") {
                    supply.insert(device, (s.id, u16::try_from(pin).unwrap_or(0)));
                }
            }
            "plc.output.digital" => channels.push((device, s.id)),
            _ => {}
        }
    }
    let mut changed = 0;
    for (device, channel) in channels {
        let Some(&(sup, pin)) = supply.get(&device) else {
            continue;
        };
        let netlist = tx.project().netlist();
        let net_of = |symbol, pin| netlist.net_of(Endpoint::Pin { symbol, pin });
        let potential = net_of(sup, pin)
            .map(|n| netlist.net(n))
            .filter(|n| n.defined.len() == 1)
            .and_then(|n| n.potential())
            .filter(|p| {
                tx.project()
                    .potential(*p)
                    .is_some_and(|p| p.kind == PotentialKind::DcPositive)
            });
        let own_defined = net_of(channel, 0).is_some_and(|n| !netlist.net(n).defined.is_empty());
        let has_feed = tx
            .project()
            .symbol(channel)
            .is_some_and(|s| s.feeds.iter().any(|f| f.pin == 0));
        let Some(p) = potential.filter(|_| !own_defined && !has_feed) else {
            continue;
        };
        tx.set_pin_feed(channel, 0, Some(p))?;
        changed += 1;
    }
    Ok(changed)
}
