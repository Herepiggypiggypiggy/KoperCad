//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

pub(super) fn device_text<'a>(e: &'a Env<'_>, device: DeviceId, key: &str) -> Option<&'a str> {
    match device_property(e.project, device, key)? {
        Value::Text(t) => Some(t.as_str()),
        _ => None,
    }
}

pub(super) fn device_number(e: &Env<'_>, device: DeviceId, key: &str) -> Option<f64> {
    device_property(e.project, device, key).and_then(as_f64)
}

pub(super) fn device_flag(e: &Env<'_>, device: DeviceId, key: &str) -> Option<bool> {
    device_property(e.project, device, key).and_then(as_bool)
}

pub(super) fn device_colour(
    e: &Env<'_>,
    device: DeviceId,
    key: &str,
) -> Option<Result<Colour, String>> {
    let text = device_text(e, device, key)?;
    Some(Colour::parse(text).ok_or_else(|| text.to_owned()))
}

pub(super) fn symbols_of(e: &Env<'_>, device: DeviceId) -> Vec<SymbolId> {
    e.cx.by_device
        .get(&device)
        .map(|v| v.iter().map(|s| s.id).collect())
        .unwrap_or_default()
}

pub(super) fn at_symbols(e: &Env<'_>, device: DeviceId) -> Vec<AnyId> {
    let mut at: Vec<AnyId> = symbols_of(e, device)
        .into_iter()
        .map(AnyId::Symbol)
        .collect();
    if at.is_empty() {
        at.push(AnyId::Device(device));
    }
    at
}

/// The device a symbol draws, with its symbols' ids, per class. Each device
/// once, in id order.
pub(super) fn devices_of_class<'a>(
    e: &Env<'a>,
    pred: impl Fn(Class) -> bool,
) -> BTreeMap<DeviceId, Vec<&'a SymbolInstance>> {
    let mut out: BTreeMap<DeviceId, Vec<&'a SymbolInstance>> = BTreeMap::new();
    for s in e.project.symbols() {
        if let SymbolRole::Device { device, .. } = s.role
            && pred(class_of(s))
        {
            out.entry(device).or_default().push(s);
        }
    }
    out
}

pub(super) fn symbol_device(s: &SymbolInstance) -> Option<DeviceId> {
    s.device()
}

/// A short label for a net in messages: its potentials, else a wire number.
pub(in crate::standards) fn net_label(e: &Env<'_>, net: NetId) -> String {
    let n = e.nets.netlist.net(net);
    let names: Vec<&str> = n
        .potentials
        .iter()
        .filter_map(|p| e.project.potential(*p))
        .map(|p| p.name.as_str())
        .collect();
    if !names.is_empty() {
        return names.join("/");
    }
    n.wires
        .iter()
        .filter_map(|w| e.project.wire(*w)?.number.clone())
        .next()
        .map_or_else(|| "an unnamed net".to_owned(), |n| format!("wire {n}"))
}

pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(super) fn plural_have(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(super) fn number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let t = format!("{v:.2}");
        t.trim_end_matches('0').to_owned()
    }
}

/// The nets with a live source: Line and positive dc feeds.
pub(super) fn live_sources(e: &Env<'_>) -> Vec<NetId> {
    e.nets
        .sources()
        .filter(|n| {
            e.nets
                .netlist
                .net(*n)
                .potentials
                .iter()
                .filter_map(|p| e.project.potential(*p))
                .any(|p| matches!(p.kind, PotentialKind::Line | PotentialKind::DcPositive))
        })
        .collect()
}

pub(super) fn is_drive_pin_on(e: &Env<'_>, net: NetId, except: SymbolId) -> bool {
    e.nets
        .netlist
        .net(net)
        .endpoints
        .iter()
        .filter_map(|end| end.as_pin())
        .filter(|p| p.symbol != except)
        .filter_map(|p| e.project.symbol(p.symbol))
        .any(|s| matches!(class_of(s), Class::Drive | Class::SoftStarter))
}

// ----- disconnecting device ---------------------------------------------

/// A breaker's suitability for isolation, as stated on the device or part.
pub(super) fn breaker_isolating(e: &Env<'_>, s: &SymbolInstance) -> Option<bool> {
    device_flag(e, symbol_device(s)?, "isolating")
}
