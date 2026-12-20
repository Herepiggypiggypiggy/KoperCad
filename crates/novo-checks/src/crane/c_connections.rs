//! Group C: connections.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    CoilSide, ConductorKind, ContactKind, ContactUse, Model, NeutralDevice, Phase, PinKind,
    PlugHalf, Relay, Sink, VoltageClass,
};

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    pins(model, sink);
    relays(model, sink);
    nets(model, sink);
    conductors(model, sink);
    cables(model, sink);
    terminals(model, sink);
    motors(model, sink);
    coils(model, sink);
    neutral(model, sink);
    plugs(model, sink);
}

/// C01 device pins, C02 terminals and plug pins, C03 wire ends.
fn pins(model: &Model, sink: &mut Sink<'_>) {
    for p in model.pins.iter().filter(|p| !p.wired) {
        let subject = format!("{}:{} (page {})", p.owner, p.pin, p.page);
        match p.kind {
            PinKind::Device => sink.add("C01", subject, "connection point has no wire"),
            PinKind::Terminal => sink.add("C02", subject, "terminal has no wire on any side"),
            PinKind::PlugPin => sink.add("C02", subject, "plug pin is not wired"),
        }
    }
    for w in model.wire_ends.iter().filter(|w| !w.ends_on_facing_point) {
        sink.add(
            "C03",
            format!("{} (page {})", w.wire, w.page),
            "wire end does not end on a connection point that faces it",
        );
    }
}

/// What a contact number says about the contact: the last digit of the last number of a pair,
/// 2 or 6 for an NC contact, 4 or 8 for an NO contact.
fn digit_kind(number: &str) -> Option<ContactKind> {
    let last = number.rsplit(['-', '/']).next()?;
    match last.chars().last()? {
        '2' | '6' => Some(ContactKind::Nc),
        '4' | '8' => Some(ContactKind::No),
        _ => None,
    }
}

fn numbers_ok(c: &ContactUse) -> Result<(), String> {
    let parts: Vec<&str> = c.number.split(['-', '/']).collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || !p.chars().all(|ch| ch.is_ascii_digit()))
    {
        return Err(format!(
            "contact number `{}` is not made of pin numbers",
            c.number
        ));
    }
    match c.kind {
        ContactKind::Main => Ok(()),
        ContactKind::No | ContactKind::Nc => {
            if parts.len() != 2 {
                return Err(format!(
                    "contact `{}` should have two pin numbers",
                    c.number
                ));
            }
            let found = digit_kind(&c.number);
            if found == Some(c.kind) {
                Ok(())
            } else {
                Err(format!(
                    "contact `{}` is drawn as {} but its number reads as {}",
                    c.number,
                    if c.kind == ContactKind::No {
                        "NO"
                    } else {
                        "NC"
                    },
                    match found {
                        Some(ContactKind::No) => "NO",
                        Some(_) => "NC",
                        None => "neither NO nor NC",
                    }
                ))
            }
        }
        ContactKind::Changeover => {
            let ok = parts.len() == 3
                && digit_kind(&format!("{}-{}", parts[0], parts[1])) == Some(ContactKind::Nc)
                && digit_kind(&format!("{}-{}", parts[0], parts[2])) == Some(ContactKind::No);
            if ok {
                Ok(())
            } else {
                Err(format!(
                    "changeover `{}` should read common-NC-NO, e.g. 11-12-14",
                    c.number
                ))
            }
        }
    }
}

/// C04 coil without contacts or contacts without coil, C05 numbers against NO/NC, C06 numbers on
/// the relay type, C07 a contact drawn once, C08 no larger relay than needed.
fn relays(model: &Model, sink: &mut Sink<'_>) {
    for r in &model.relays {
        relay(r, sink);
    }
}

fn relay(r: &Relay, sink: &mut Sink<'_>) {
    if r.coil_drawn && r.contacts.is_empty() {
        sink.add("C04", &r.tag, "coil has no contacts drawn");
    }
    if !r.coil_drawn && !r.contacts.is_empty() {
        sink.add("C04", &r.tag, "contacts are drawn but the coil is not");
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &r.contacts {
        *seen.entry(c.number.as_str()).or_default() += 1;
        if let Err(why) = numbers_ok(c) {
            sink.add("C05", &r.tag, why);
        }
        if let Some(offered) = &r.type_contacts
            && !offered.iter().any(|o| o == &c.number)
        {
            sink.add(
                "C06",
                &r.tag,
                format!("contact {} does not exist on the relay type", c.number),
            );
        }
    }
    for (number, n) in seen.into_iter().filter(|(_, n)| *n > 1) {
        sink.add(
            "C07",
            &r.tag,
            format!("contact {number} is drawn {n} times"),
        );
    }
    if let Some(size) = r.type_size {
        let needed = r.contacts.len();
        if let Some(fit) = r
            .family_sizes
            .iter()
            .copied()
            .filter(|s| *s >= needed)
            .min()
            && fit < size
            && needed > 0
        {
            sink.add(
                "C08",
                &r.tag,
                format!("relay with {size} contacts, but {needed} are drawn and a {fit}-contact relay fits"),
            );
        }
    }
}

/// C09 one source and one voltage per conductor, C10 voltages on their function code.
fn nets(model: &Model, sink: &mut Sink<'_>) {
    for n in &model.nets {
        let subject = format!("{} (page {})", n.name, n.page);
        let sources: BTreeSet<&String> = n.sources.iter().collect();
        if sources.len() > 1 {
            let list: Vec<&str> = sources.iter().map(|s| s.as_str()).collect();
            sink.add(
                "C09",
                &subject,
                format!(
                    "{} sources on one conductor: {}",
                    sources.len(),
                    list.join(", ")
                ),
            );
        }
        let volts: BTreeSet<&String> = n.voltages.iter().collect();
        if volts.len() > 1 {
            let list: Vec<&str> = volts.iter().map(|s| s.as_str()).collect();
            sink.add(
                "C09",
                &subject,
                format!(
                    "{} voltages on one conductor: {}",
                    volts.len(),
                    list.join(", ")
                ),
            );
        }
        let Some(codes) = &model.codes else { continue };
        match n.class {
            VoltageClass::Supply if n.function_code != codes.supply => {
                sink.add(
                    "C10",
                    &subject,
                    format!(
                        "supply voltage on function code {}, expected {}",
                        n.function_code, codes.supply
                    ),
                );
            }
            VoltageClass::Control if n.function_code != codes.control => {
                sink.add(
                    "C10",
                    &subject,
                    format!(
                        "control voltage on function code {}, expected {}",
                        n.function_code, codes.control
                    ),
                );
            }
            _ => {}
        }
    }
}

/// C11 PE and N continuous.
fn conductors(model: &Model, sink: &mut Sink<'_>) {
    for c in &model.conductors {
        let what = if c.kind == ConductorKind::Pe {
            "PE"
        } else {
            "N"
        };
        for b in &c.breaks {
            sink.add("C11", &c.name, format!("{what} conductor is broken at {b}"));
        }
    }
}

/// C12 cable cores: count, size, use.
fn cables(model: &Model, sink: &mut Sink<'_>) {
    for c in &model.cable_cores {
        let used = c.cores.iter().filter(|k| k.used).count();
        if c.cores.len() > c.declared_cores || used > c.declared_cores {
            sink.add(
                "C12",
                &c.tag,
                format!(
                    "{} cores drawn ({used} used) on a cable with {} cores",
                    c.cores.len(),
                    c.declared_cores
                ),
            );
        }
        for k in &c.cores {
            if let (Some(a), Some(b)) = (k.size_mm2, c.cross_section_mm2)
                && (a - b).abs() > 1e-9
            {
                sink.add(
                    "C12",
                    &c.tag,
                    format!("core {} is {a} mm2 on a {b} mm2 cable", k.name),
                );
            }
            if k.used && k.use_text.trim().is_empty() {
                sink.add(
                    "C12",
                    &c.tag,
                    format!("core {} is used but states no function", k.name),
                );
            }
        }
    }
}

/// C13 every terminal has number and strip.
fn terminals(model: &Model, sink: &mut Sink<'_>) {
    for t in &model.terminals {
        if t.strip.trim().is_empty() || t.number.trim().is_empty() {
            sink.add(
                "C13",
                format!("terminal {} (page {})", t.id, t.page),
                format!(
                    "terminal lacks {}",
                    if t.strip.trim().is_empty() {
                        "a strip"
                    } else {
                        "a number"
                    }
                ),
            );
        }
    }
}

/// C14 every motor winding can get three different phases.
fn motors(model: &Model, sink: &mut Sink<'_>) {
    for w in &model.windings {
        let subject = format!("{} winding {}", w.motor, w.winding);
        if w.phases.iter().any(Option::is_none) {
            sink.add("C14", &subject, "a winding connection has no phase");
            continue;
        }
        let set: BTreeSet<&str> = w
            .phases
            .iter()
            .flatten()
            .map(|p| match p {
                Phase::L1 => "L1",
                Phase::L2 => "L2",
                Phase::L3 => "L3",
            })
            .collect();
        if set.len() < 3 {
            sink.add(
                "C14",
                &subject,
                "the winding does not get three different phases",
            );
        }
    }
}

/// C15 every coil has control voltage on one side and 0 V on the other.
fn coils(model: &Model, sink: &mut Sink<'_>) {
    for c in &model.coil_supplies {
        let ok = c.sides.contains(&CoilSide::Control) && c.sides.contains(&CoilSide::Zero);
        if !ok {
            sink.add(
                "C15",
                &c.tag,
                "coil is not between the control voltage and 0 V",
            );
        }
    }
}

/// C16 N only at the supply, at external devices, at terminals, plugs and links that carry it on, and at converters on the control supply.
fn neutral(model: &Model, sink: &mut Sink<'_>) {
    for n in model
        .neutral_uses
        .iter()
        .filter(|n| n.kind == NeutralDevice::Other)
    {
        sink.add(
            "C16",
            &n.device,
            "neutral conductor used by a device that is neither supply nor external",
        );
    }
}

/// C17 plug pins wired on both halves, C18 plug pin overview.
fn plugs(model: &Model, sink: &mut Sink<'_>) {
    let mut pins: BTreeMap<(&str, &str), BTreeMap<PlugHalf, bool>> = BTreeMap::new();
    for p in &model.plug_pins {
        let e = pins.entry((p.plug.as_str(), p.pin.as_str())).or_default();
        let slot = e.entry(p.half).or_insert(false);
        *slot |= p.wired;
    }
    let mut overview: BTreeMap<&str, (usize, Vec<&str>)> = BTreeMap::new();
    for ((plug, pin), halves) in &pins {
        let wired: Vec<bool> = halves.values().copied().collect();
        if halves.len() == 2 && wired[0] != wired[1] {
            let side = if halves[&PlugHalf::Plug] {
                "socket"
            } else {
                "plug"
            };
            sink.add(
                "C17",
                format!("{plug}:{pin}"),
                format!("pin is wired on one half only; the {side} half is open"),
            );
        }
        let entry = overview.entry(plug).or_default();
        if wired.iter().any(|w| *w) {
            entry.0 += 1;
        } else {
            entry.1.push(pin);
        }
    }
    for (plug, (wired, free)) in overview {
        let total = wired + free.len();
        let tail = if free.is_empty() {
            String::new()
        } else {
            format!("; free: {}", free.join(", "))
        };
        sink.add("C18", plug, format!("{wired} of {total} pins wired{tail}"));
    }
}
