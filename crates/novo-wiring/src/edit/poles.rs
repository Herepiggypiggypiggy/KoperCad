//! Turning single-pole contacts of one device into one multi-pole symbol.

use super::*;

/// The library id of the 3-pole power contacts in the pack of `symbol`.
pub fn power_contacts_id(symbol: &str) -> &'static str {
    if symbol.starts_with("nfpa/") {
        "nfpa/contactors/main_3p"
    } else {
        "iec/contactors/main_3p"
    }
}

/// The library id of the 3-pole thermal overload relay in the pack of
/// `symbol`.
pub fn overload_relay_id(symbol: &str) -> &'static str {
    if symbol.starts_with("nfpa/") {
        "nfpa/protection/overload_relay"
    } else {
        "iec/protection/overload_relay"
    }
}

/// The one-pole contacts of `device` on `page` that [`to_poles`] turns into
/// one 3-pole symbol, left to right (the first three in reading order).
pub fn pole_candidates(project: &Project, device: DeviceId, page: PageId) -> Vec<SymbolId> {
    let mut found: Vec<&SymbolInstance> = project
        .symbols_of_device(device)
        .into_iter()
        .filter(|s| {
            s.page == page
                && s.symbol.0.contains("/contacts/")
                && s.pins.len() == 2
                && matches!(s.role, SymbolRole::Device { main: false, .. })
        })
        .collect();
    found.sort_by(|a, b| {
        a.placement
            .origin
            .x
            .total_cmp(&b.placement.origin.x)
            .then(a.placement.origin.y.total_cmp(&b.placement.origin.y))
    });
    found.truncate(3);
    found.into_iter().map(|s| s.id).collect()
}

/// Replaces the one-pole `contacts` (of one device, one page) by one
/// `target` symbol with a pole per contact: the device and its tag stay,
/// the contacts take the target's contact numbers, and the wires follow
/// their contact to its pole. The first contact's position and orientation
/// are the new symbol's. A target that is the main function of a device of
/// its own (the overload relay) gets a new device with the next free tag, and
/// the contacts' device goes when nothing else is drawn for it. Returns the
/// new symbol.
pub fn to_poles(
    tx: &mut Tx<'_>,
    contacts: &[SymbolId],
    target: &Symbol,
    numbering: Numbering,
) -> Result<SymbolId> {
    let id = *contacts.first().ok_or(ModelError::InvalidId(0))?;
    let first = tx
        .project()
        .symbol(id)
        .cloned()
        .ok_or(ModelError::NotFound(id.into()))?;
    let device = first.device().ok_or(ModelError::NotFound(id.into()))?;
    let tag = tx
        .project()
        .device(device)
        .map(|d| d.tag.clone())
        .ok_or(ModelError::NotFound(device.into()))?;
    // Park the wires on junctions at the old pins so the symbols can go
    // without taking their wires along.
    let mut parked: Vec<(usize, u16, JunctionId)> = Vec::new();
    for (i, &s) in contacts.iter().enumerate() {
        let Some(sym) = tx.project().symbol(s).cloned() else {
            continue;
        };
        for pin in 0..sym.pins.len() as u16 {
            let end = Endpoint::pin(s, pin);
            let wires: Vec<WireId> = tx.project().wires_at(end).collect();
            if wires.is_empty() {
                continue;
            }
            let at = sym.pin_position(pin).unwrap_or(first.placement.origin);
            let junction = tx.add_junction(sym.page, at)?;
            for w in wires {
                tx.update::<Wire>(w, |w| {
                    if w.from == end {
                        w.from = Endpoint::junction(junction);
                    }
                    if w.to == end {
                        w.to = Endpoint::junction(junction);
                    }
                })?;
            }
            parked.push((i, pin, junction));
        }
    }
    for &s in contacts {
        tx.remove(s)?;
    }
    let own_device = matches!(classify(target), SymbolClass::Main { .. });
    let options = PlaceOptions {
        parent: (!own_device).then_some(tag),
        auto_connect: false,
        numbering,
        ..PlaceOptions::default()
    };
    let new = place(tx, first.page, target, first.placement, &options)?;
    if own_device {
        let project = tx.project();
        let unused = project.symbols_of_device(device).is_empty()
            && project.device(device).is_some_and(|d| d.parts.is_empty());
        if unused {
            tx.remove(device)?;
        }
    }
    let poles = tx.project().symbol(new).map_or(0, |s| s.pins.len() / 2);
    for (i, pin, junction) in parked {
        let pole = i.min(poles.saturating_sub(1));
        let new_pin = u16::try_from(pole * 2 + usize::from(pin)).unwrap_or(0);
        let end = Endpoint::junction(junction);
        let wires: Vec<WireId> = tx.project().wires_at(end).collect();
        for w in &wires {
            tx.update::<Wire>(*w, |w| {
                if w.from == end {
                    w.from = Endpoint::pin(new, new_pin);
                }
                if w.to == end {
                    w.to = Endpoint::pin(new, new_pin);
                }
            })?;
        }
        tx.remove(junction)?;
        for w in wires {
            reroute(tx, w)?;
        }
    }
    Ok(new)
}
