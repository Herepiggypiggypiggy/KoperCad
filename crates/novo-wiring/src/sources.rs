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
//! | converter ac or dc to dc (power supply) | `L+ L-` | `-T1:L+` (DC plus), `-T1:L-` (DC minus) |
//! | converter to dual rail DC (centre tap) | `L+ M L-` | `-T2:L+`, `-T2:M` (0 V), `-T2:L-` (minus the rail voltage) |
//! | transformer | secondary `L+ L-` | `-T3:L+` (line), `-T3:L-` (neutral, the return) |
//! | transformer with centre tap | `L+ M L-` | `-T4:L+`, `-T4:M` (neutral), `-T4:L-` (line) |
//! | converter that `carries` (soft starter) | `2T1 4T2 6T3` | none: L1, L2, L3 pass through |
//!
//! Every output is named after the device and the functional pin it leaves
//! on (IEC 60445 for the conductor, IEC 61666 for the terminal of the
//! object): `-T1:L+`, `-T2:M`. The name never depends on the part chosen:
//! the symbol's pins are functional, so changing the manufacturer part moves
//! no net. The voltage comes from what the user typed on the device
//! (`output_voltage_v`, `secondary_voltage_v`), else from the part; nothing
//! is assumed otherwise, the potential has no voltage, and the design check
//! `PowerConverterVoltage` says so (information). For a dual rail the
//! stated output voltage is per rail (`+15` on `L+`, `-15` on `L-`); for a
//! centre-tapped transformer the secondary voltage is across `L+` to `L-`,
//! half of it on each side of the tap.

use novo_core::{
    Device, DeviceId, Endpoint, PotentialId, PotentialKind, Project, Result, SymbolId, SymbolRole,
    Tx, Value,
};
use novo_symbols::Symbol;

use crate::catalog::{Catalog, model_groups};
use crate::edit::find_or_add_potential;
use crate::taps::{self, Taps};

/// Key of the DC output voltage of a supply, on the device or its part.
pub const OUTPUT_VOLTAGE_V: &str = "output_voltage_v";
/// Key of the secondary voltage of a transformer.
pub const SECONDARY_VOLTAGE_V: &str = "secondary_voltage_v";

/// The potential property that says which source pin owns the potential
/// (`<symbol id>:<pin>`); only an owned potential follows the device when its
/// tag or output voltage changes later.
pub const OWNER: &str = "source.pin";

pub(crate) fn owner_key(instance: SymbolId, pin: u16) -> String {
    format!("{}:{pin}", instance.raw())
}

/// Marks `potential` as the output of `pin` on `instance`, unless some
/// source already owns it.
fn claim(tx: &mut Tx<'_>, potential: PotentialId, instance: SymbolId, pin: u16) -> Result<()> {
    let owned = tx
        .project()
        .potential(potential)
        .is_some_and(|p| p.properties.contains_key(OWNER));
    if owned {
        return Ok(());
    }
    tx.set_property(
        potential,
        OWNER,
        Some(Value::from(owner_key(instance, pin).as_str())),
    )
}

/// One output pin of a source and the potential it defines.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// Index of the pin on the symbol.
    pub pin: u16,
    pub name: String,
    pub kind: PotentialKind,
    pub voltage: Option<f64>,
}

/// The potentials a symbol's output pins define. `tag` is the device's full
/// tag (`-T1`, `+MCC-T1`), `voltage` what the device states for its output.
/// With no tag the output is named by the pin alone.
pub fn outputs(symbol: &Symbol, tag: Option<&str>, voltage: Option<f64>) -> Vec<Output> {
    outputs_with(symbol, tag, voltage, None)
}

/// [`outputs`] for a transformer whose taps the user edited: every tap of the
/// secondary is an output of its own, named `<tag>:<tap>`, with the voltage
/// the tap states (to `L-`, or to `M` on a centre-tapped secondary).
pub fn outputs_with(
    symbol: &Symbol,
    tag: Option<&str>,
    voltage: Option<f64>,
    taps: Option<&Taps>,
) -> Vec<Output> {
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
    let name_of = |id: &str| output_name(tag, id);
    let out = |id: &str, kind, voltage| {
        pin(id).map(|pin| Output {
            pin,
            name: name_of(id),
            kind,
            voltage,
        })
    };
    let param = |key: &str| b.params.get(key).and_then(|v| v.as_str());
    match b.kind.as_str() {
        "converter" => {
            if b.params.get("carries").and_then(|v| v.as_bool()) == Some(true) {
                return Vec::new();
            }
            match (param("output"), output.as_slice()) {
                (Some("dc"), [plus, minus]) => [
                    out(plus, PotentialKind::DcPositive, voltage),
                    out(minus, PotentialKind::DcNegative, None),
                ]
                .into_iter()
                .flatten()
                .collect(),
                (Some("dc"), [plus, mid, minus]) if is_centre_tap(output) => [
                    out(plus, PotentialKind::DcPositive, voltage),
                    out(mid, PotentialKind::DcNegative, voltage.map(|_| 0.0)),
                    out(minus, PotentialKind::DcNegative, voltage.map(|v| -v)),
                ]
                .into_iter()
                .flatten()
                .collect(),
                (Some("ac"), pins) => pins
                    .iter()
                    .filter_map(|id| {
                        pin(id).map(|pin| Output {
                            pin,
                            name: (*id).to_owned(),
                            kind: PotentialKind::Line,
                            voltage,
                        })
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
        "transformer" if taps.is_some() => {
            let t = taps.expect("checked");
            let half = voltage.map(|v| v / 2.0);
            let mut out = Vec::new();
            let mut add = |id: &str, kind, v| out.extend(self::out_pin(symbol, tag, id, kind, v));
            if t.centre {
                add("L+", PotentialKind::Line, half);
                add("M", PotentialKind::Neutral, voltage.map(|_| 0.0));
                add("L-", PotentialKind::Line, half);
            } else {
                add("L+", PotentialKind::Line, voltage);
                add("L-", PotentialKind::Neutral, voltage.map(|_| 0.0));
            }
            for tap in t.secondary_outputs() {
                add(&tap.name, PotentialKind::Line, tap.voltage);
            }
            out
        }
        "transformer" => match output.as_slice() {
            [plus, mid, minus] if is_centre_tap(output) => [
                out(plus, PotentialKind::Line, voltage.map(|v| v / 2.0)),
                out(mid, PotentialKind::Neutral, voltage.map(|_| 0.0)),
                out(minus, PotentialKind::Line, voltage.map(|v| v / 2.0)),
            ]
            .into_iter()
            .flatten()
            .collect(),
            // A single-phase secondary: L+ is the live side, L- the return the
            // loads and a supply's N pin hang on, so it is a neutral, not a
            // second live conductor.
            [plus, minus] if *output == ["L+", "L-"] => [
                out(plus, PotentialKind::Line, voltage),
                out(minus, PotentialKind::Neutral, voltage.map(|_| 0.0)),
            ]
            .into_iter()
            .flatten()
            .collect(),
            pins => pins
                .iter()
                .filter_map(|id| out(id, PotentialKind::Line, voltage))
                .collect(),
        },
        _ => Vec::new(),
    }
}

fn out_pin(
    symbol: &Symbol,
    tag: Option<&str>,
    id: &str,
    kind: PotentialKind,
    voltage: Option<f64>,
) -> Option<Output> {
    let pin = symbol
        .connections
        .iter()
        .position(|c| c.id == id)
        .and_then(|i| u16::try_from(i).ok())?;
    Some(Output {
        pin,
        name: output_name(tag, id),
        kind,
        voltage,
    })
}

/// The three output pins of a centre-tapped source, in this order.
fn is_centre_tap(output: &[&str]) -> bool {
    output == ["L+", "M", "L-"]
}

/// The name of the net a source's output pin starts: `-T1:L+`.
pub fn output_name(tag: Option<&str>, pin: &str) -> String {
    match tag {
        Some(t) if !t.is_empty() => format!("{t}:{pin}"),
        _ => pin.to_owned(),
    }
}

/// Whether the symbol is a source whose output voltage is a data point the
/// design should state: a power supply or a transformer, not a drive (its
/// output follows the motor).
pub fn needs_output_voltage(symbol: &Symbol) -> bool {
    let b = &symbol.behavior;
    match b.kind.as_str() {
        "converter" => {
            b.params.get("carries").and_then(|v| v.as_bool()) != Some(true)
                && b.params.get("output").and_then(|v| v.as_str()) == Some("dc")
        }
        "transformer" => matches!(&b.ports()[..], [_, out] if out.len() >= 2),
        _ => false,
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

/// The output voltage of a source device: what the user typed on the device
/// (conversion data), else what its part states. `None` when neither does.
pub fn voltage_of(project: &Project, device: DeviceId, symbol: &Symbol) -> Option<f64> {
    let d = project.device(device)?;
    let key = if symbol.behavior.kind == "transformer" {
        SECONDARY_VOLTAGE_V
    } else {
        OUTPUT_VOLTAGE_V
    };
    stated(project, d, key)
}

/// The outputs of one placed source: its library symbol with the pins the
/// instance has, and the taps of its device when the user edited them.
fn outputs_of(
    project: &Project,
    inst: &novo_core::SymbolInstance,
    device: DeviceId,
    base: &Symbol,
    tag: Option<&str>,
    voltage: Option<f64>,
) -> Vec<Output> {
    let symbol = taps::effective(base, inst);
    let edited = base.function.starts_with("transformer.1ph")
        && project.device(device).is_some_and(|d| {
            d.properties.contains_key(taps::PRIMARY) || d.properties.contains_key(taps::SECONDARY)
        });
    let t = edited.then(|| Taps::of_device(project, device, &symbol));
    outputs_with(&symbol, tag, voltage, t.as_ref())
}

/// The full tag of a device (`-T1`, `+MCC-T1`); `None` while it has none.
pub fn tag_of(project: &Project, device: DeviceId) -> Option<String> {
    let tag = &project.device(device)?.tag;
    if tag.product.iter().all(|t| t.is_empty()) {
        return None;
    }
    Some(tag.to_string())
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
    let Some(inst) = tx.project().symbol(instance).cloned() else {
        return Ok(0);
    };
    for o in outputs_of(tx.project(), &inst, device, symbol, tag.as_deref(), voltage) {
        let taken = tx
            .project()
            .symbol(instance)
            .is_some_and(|s| s.feeds.iter().any(|f| f.pin == o.pin));
        if taken {
            continue;
        }
        let id: PotentialId = find_or_add_potential(tx, &o.name, o.kind, o.voltage)?;
        claim(tx, id, instance, o.pin)?;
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
    Ok(declare_symbols(tx, catalog, &ids)? + declare_plc_outputs(tx, catalog)?)
}

/// [`declare_all`] for the given symbols only: what a macro, a circuit or a
/// paste brings in, so a power supply placed that way names its outputs as
/// one drawn by hand does. Returns how many pins and poles were changed.
pub fn declare_symbols(tx: &mut Tx<'_>, catalog: &Catalog, ids: &[SymbolId]) -> Result<usize> {
    let mut changed = 0;
    for &id in ids {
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
        let Some(inst) = tx.project().symbol(id).cloned() else {
            continue;
        };
        let outs = outputs_of(tx.project(), &inst, device, symbol, tag.as_deref(), voltage);
        for o in outs {
            let taken = skip.contains(&o.pin)
                || tx
                    .project()
                    .symbol(id)
                    .is_some_and(|s| s.feeds.iter().any(|f| f.pin == o.pin));
            if taken {
                continue;
            }
            let pid = find_or_add_potential(tx, &o.name, o.kind, o.voltage)?;
            claim(tx, pid, id, o.pin)?;
            tx.set_pin_feed(id, o.pin, Some(pid))?;
            changed += 1;
        }
    }
    Ok(changed)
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

/// One owned source potential whose name or voltage no longer matches its
/// device: the tag was renumbered, or a voltage was typed or a part chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Stale {
    pub potential: PotentialId,
    pub name: String,
    pub voltage: Option<f64>,
}

/// What [`refresh`] would change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pending {
    /// Owned source potentials to rename or give a voltage.
    pub stale: Vec<Stale>,
    /// Source pins whose own output name gives way to a feed the user drew
    /// on the same net (`+24V` on a supply's `L+`): a source declares what
    /// nobody said, it never fights what somebody did.
    pub yields: Vec<(SymbolId, u16)>,
}

impl Pending {
    pub fn is_empty(&self) -> bool {
        self.stale.is_empty() && self.yields.is_empty()
    }
}

fn owned_by(project: &Project, potential: PotentialId, instance: SymbolId, pin: u16) -> bool {
    matches!(
        project.potential(potential).and_then(|p| p.properties.get(OWNER)),
        Some(Value::Text(k)) if *k == owner_key(instance, pin)
    )
}

/// The owned source potentials that no longer match their device, and the
/// source pins that give way to a feed drawn on their net. Cheap when
/// nothing is stale; reads the model only.
pub fn pending(project: &Project, catalog: &Catalog) -> Pending {
    let mut out = Pending::default();
    let mut netlist = None;
    for inst in project.symbols() {
        let SymbolRole::Device { device, .. } = inst.role else {
            continue;
        };
        if inst.feeds.is_empty() {
            continue;
        }
        let Some(symbol) = catalog.get(&inst.symbol.0) else {
            continue;
        };
        let tag = tag_of(project, device);
        let voltage = voltage_of(project, device, symbol);
        for o in outputs_of(project, inst, device, symbol, tag.as_deref(), voltage) {
            let Some(feed) = inst.feeds.iter().find(|f| f.pin == o.pin) else {
                continue;
            };
            let Some(p) = project.potential(feed.potential) else {
                continue;
            };
            if !owned_by(project, p.id, inst.id, o.pin) {
                continue;
            }
            let netlist = netlist.get_or_insert_with(|| project.netlist());
            let yields = netlist
                .net_of(Endpoint::Pin {
                    symbol: inst.id,
                    pin: o.pin,
                })
                .is_some_and(|n| {
                    netlist.net(n).defined.iter().any(|q| {
                        *q != p.id
                            && project.potential(*q).is_some_and(|q| {
                                q.kind == p.kind && !q.properties.contains_key(OWNER)
                            })
                    })
                });
            if yields {
                out.yields.push((inst.id, o.pin));
                continue;
            }
            if out.stale.iter().any(|s| s.potential == p.id) {
                continue;
            }
            let renamed = p.name != o.name
                && !project
                    .potentials()
                    .any(|q| q.id != p.id && q.name == o.name);
            let name = if renamed {
                o.name.clone()
            } else {
                p.name.clone()
            };
            // A voltage typed on the potential itself stays when the device
            // states none.
            let voltage = o.voltage.or(p.voltage);
            if name != p.name || p.voltage != voltage {
                out.stale.push(Stale {
                    potential: p.id,
                    name,
                    voltage,
                });
            }
        }
    }
    out
}

/// Brings the owned source potentials up to date with their devices and
/// lets a source give way to a feed drawn on its net (see [`pending`]).
/// Returns how many things were changed.
pub fn refresh(tx: &mut Tx<'_>, catalog: &Catalog) -> Result<usize> {
    let todo = pending(tx.project(), catalog);
    for f in &todo.stale {
        crate::edit::rename_potential(tx, f.potential, &f.name)?;
        tx.update::<novo_core::Potential>(f.potential, |p| p.voltage = f.voltage)?;
    }
    for &(symbol, pin) in &todo.yields {
        tx.set_pin_feed(symbol, pin, None)?;
    }
    Ok(todo.stale.len() + todo.yields.len())
}

/// A wire just joined the net at `end`: a source on it gives way to a feed
/// the user drew there when both are the same kind of potential, so drawing
/// a `+24V` feed to a supply's `L+` is never refused or read as a short.
/// Returns how many source pins gave way.
pub fn yield_on_net(tx: &mut Tx<'_>, end: Endpoint) -> Result<usize> {
    let project = tx.project();
    let netlist = project.netlist();
    let Some(net) = netlist.net_of(end).map(|n| netlist.net(n)) else {
        return Ok(0);
    };
    let mut gone: Vec<(SymbolId, u16)> = Vec::new();
    for inst in project.symbols() {
        for feed in &inst.feeds {
            if !owned_by(project, feed.potential, inst.id, feed.pin) {
                continue;
            }
            let at = Endpoint::Pin {
                symbol: inst.id,
                pin: feed.pin,
            };
            if netlist.net_of(at).map(|n| netlist.net(n).id) != Some(net.id) {
                continue;
            }
            let kind = project.potential(feed.potential).map(|p| p.kind);
            let other = net.defined.iter().any(|q| {
                *q != feed.potential
                    && project
                        .potential(*q)
                        .is_some_and(|q| Some(q.kind) == kind && !q.properties.contains_key(OWNER))
            });
            if other {
                gone.push((inst.id, feed.pin));
            }
        }
    }
    for &(symbol, pin) in &gone {
        tx.set_pin_feed(symbol, pin, None)?;
    }
    Ok(gone.len())
}
