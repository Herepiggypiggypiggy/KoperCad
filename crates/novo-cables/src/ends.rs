//! Where a wire end is: which device (or terminal strip) it lands on and
//! in which location (`+CAB`, `+FLD`).

use novo_core::{DeviceId, DeviceTag, Endpoint, Project, SymbolRole};

/// The device a pin belongs to: the device of a device symbol, or the strip
/// of a terminal symbol. `None` for junctions and unassigned symbols.
pub fn owner(project: &Project, end: Endpoint) -> Option<DeviceId> {
    let pin = end.as_pin()?;
    let symbol = project.symbol(pin.symbol)?;
    match &symbol.role {
        SymbolRole::Device { device, .. } => Some(*device),
        SymbolRole::Terminal { .. } => {
            let terminal = symbol.terminal_of_pin(pin.pin)?;
            Some(project.terminal(terminal)?.strip)
        }
        _ => None,
    }
}

/// The location levels of a pin: its device's location, or the location of
/// the page it is drawn on when the device tag has none.
pub fn location(project: &Project, end: Endpoint) -> Option<Vec<String>> {
    let device = project.device(owner(project, end)?)?;
    if !device.tag.location.is_empty() {
        return Some(device.tag.location.clone());
    }
    let symbol = project.symbol(end.as_pin()?.symbol)?;
    Some(project.page(symbol.page)?.structure.location.clone())
}

/// The device pin a continuation stands for: an end on an interruption point, or on the feed
/// symbol of a signal potential, is only where the drawing goes on elsewhere. When exactly one
/// device pin is wired to the other points of the same name, the core lands there. `None` for any
/// other end, and when there is no such pin or more than one.
pub(crate) fn continued(project: &Project, end: Endpoint) -> Option<Endpoint> {
    let start = end.as_pin()?.symbol;
    let key = continuation(project, start)?;
    let others: std::collections::BTreeSet<_> = project
        .symbols()
        .filter(|s| s.id != start && continuation(project, s.id).as_ref() == Some(&key))
        .map(|s| s.id)
        .collect();
    let mut found = None;
    for wire in project.wires() {
        for (near, far) in [(wire.from, wire.to), (wire.to, wire.from)] {
            let on_other = near.as_pin().is_some_and(|p| others.contains(&p.symbol));
            if !on_other || owner(project, far).is_none() {
                continue;
            }
            if found.is_some_and(|f| f != far) {
                return None;
            }
            found = Some(far);
        }
    }
    found
}

/// What makes two symbols the same continuation.
fn continuation(project: &Project, symbol: novo_core::SymbolId) -> Option<String> {
    match &project.symbol(symbol)?.role {
        SymbolRole::Interruption { name } => Some(name.clone()),
        SymbolRole::PotentialFeed { potential } => {
            let potential = project.potential(*potential)?;
            (potential.kind == novo_core::PotentialKind::Signal).then(|| potential.name.clone())
        }
        _ => None,
    }
}

/// A location as text: `+CAB`, `+A1+FLD`; empty for no location.
pub fn location_text(levels: &[String]) -> String {
    DeviceTag {
        location: levels.to_vec(),
        ..DeviceTag::default()
    }
    .to_string()
}

/// How many devices sit in a location. The location with more devices (or
/// with a terminal strip) counts as the cabinet side of a cable.
pub(crate) fn rank(project: &Project, levels: &[String]) -> (bool, usize) {
    let strip = project
        .devices()
        .any(|d| d.kind == novo_core::DeviceKind::TerminalStrip && d.tag.location == levels);
    let count = project
        .devices()
        .filter(|d| d.tag.location == levels)
        .count();
    (strip, count)
}

/// The designation of a pin for a connection list: `=A1+CAB-X1:1`,
/// `=A1+FLD-M1:U1`.
pub fn designation(project: &Project, end: Endpoint) -> Option<String> {
    project.pin_designation(end.as_pin()?)
}

/// What a core lands on, for a list of cores: the [`designation`] of its pin, or the name of the
/// supply or of the interruption it runs to (`L1`), whose pin itself is only called `1`.
pub fn target(project: &Project, end: Endpoint) -> Option<String> {
    let symbol = project.symbol(end.as_pin()?.symbol)?;
    match &symbol.role {
        SymbolRole::PotentialFeed { potential } => {
            Some(project.potential(*potential)?.name.clone())
        }
        SymbolRole::Interruption { name } => Some(name.clone()),
        _ => designation(project, end),
    }
}
