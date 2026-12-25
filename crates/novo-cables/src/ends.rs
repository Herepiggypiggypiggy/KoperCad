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

/// Where a wire end really lands: an end on an interruption point is followed to the other
/// point of the same name and the wire there, when that leads to exactly one device pin (a
/// cable drawn on one page arrives on another). Anything else is the end itself.
pub fn through(project: &Project, end: Endpoint) -> Endpoint {
    let Some(pin) = end.as_pin() else {
        return end;
    };
    let partners = project.interruption_partners(pin.symbol);
    let [partner] = partners.as_slice() else {
        return end;
    };
    let on = |e: Endpoint| e.as_pin().is_some_and(|p| p.symbol == partner.symbol);
    let mut beyond = project.wires().filter_map(|w| {
        if on(w.from) {
            Some(w.to)
        } else if on(w.to) {
            Some(w.from)
        } else {
            None
        }
    });
    match (beyond.next(), beyond.next()) {
        (Some(far), None) if owner(project, far).is_some() => far,
        _ => end,
    }
}
