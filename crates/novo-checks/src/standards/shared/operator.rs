//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

/// Emergency stop devices: present, break contact, colours, stop category.
pub(in crate::standards) fn estop(
    e: &Env<'_>,
    s: &mut Sink,
    present: &'static str,
    contact: &'static str,
    colour: &'static str,
    category: &'static str,
) {
    let devices = {
        let mut d = devices_of_class(e, |c| matches!(c, Class::EmergencyStop | Class::PullCord));
        // A device that states the function is an emergency stop too.
        for (device, symbols) in devices_of_class(e, Class::is_operator) {
            let function = device_text(e, device, "function")
                .map(|t| t.to_ascii_lowercase())
                .unwrap_or_default();
            if function.contains("estop")
                || function.contains("e-stop")
                || function.contains("emergency")
            {
                d.entry(device).or_insert(symbols);
            }
        }
        d
    };
    let has_loads = e.project.symbols().any(|x| class_of(x).is_power_load());
    if devices.is_empty() {
        if has_loads {
            if e.params.flag(keys::ESTOP_REQUIRED) == Some(false) {
                // Declared not required: nothing to find.
            } else {
                s.fail(
                    present,
                    e.anchor(),
                    "No emergency stop device is drawn. Add one, or, after the risk assessment, choose “no” for “Emergency stop required” in Check > Electrical inputs".to_owned(),
                );
            }
        }
        return;
    }
    s.pass(present);
    let mut colour_unknown: Vec<AnyId> = Vec::new();
    let mut category_unknown: Vec<AnyId> = Vec::new();
    for (device, symbols) in &devices {
        let tag = e.tag(*device);
        let at = at_symbols(e, *device);
        for sym in symbols {
            match is_break_contact(&sym.symbol.0) {
                Some(true) => s.pass(contact),
                Some(false) => s.fail(
                    contact,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag} opens no contact: its symbol is a make contact, an emergency stop needs a break contact"),
                ),
                None => s.unknown(
                    contact,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag}: the symbol does not say whether the contact is a make or a break contact"),
                ),
            }
        }
        if symbols.iter().any(|x| class_of(x) == Class::EmergencyStop) {
            match (
                device_colour(e, *device, "actuator_colour"),
                device_colour(e, *device, "background_colour"),
            ) {
                (Some(Ok(a)), Some(Ok(b))) => {
                    if a == Colour::Red && b == Colour::Yellow {
                        s.pass(colour);
                    } else {
                        s.fail(
                            colour,
                            at.clone(),
                            format!(
                                "{tag} is {} on {}, an emergency stop is red on yellow",
                                a.name(),
                                b.name()
                            ),
                        );
                    }
                }
                _ => colour_unknown.extend(at.iter().copied()),
            }
        }
        match device_number(e, *device, "stop_category") {
            Some(c) if (c - 0.0).abs() < 1e-9 || (c - 1.0).abs() < 1e-9 => s.pass(category),
            Some(c) => s.fail(
                category,
                at.clone(),
                format!(
                    "{tag} is stop category {}; an emergency stop works as category 0 or 1",
                    number(c)
                ),
            ),
            None => category_unknown.extend(at.iter().copied()),
        }
    }
    if !colour_unknown.is_empty() {
        s.unknown(
            colour,
            colour_unknown,
            "Emergency stop devices without the properties “actuator colour” and “background colour” on the device or its part".to_owned(),
        );
    }
    if !category_unknown.is_empty() {
        s.unknown(
            category,
            category_unknown,
            "Emergency stop devices without the property “stop category” (0 or 1) on the device or its part"
                .to_owned(),
        );
    }
}

pub(super) fn pushbutton_allowed(function: &str) -> Option<&'static [Colour]> {
    let f = function.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| f.contains(w));
    if has(&["emergency", "estop", "e-stop"]) {
        Some(&[Colour::Red])
    } else if has(&["reset", "acknowledge", "confirm"]) {
        Some(&[Colour::Blue, Colour::Black, Colour::Grey, Colour::White])
    } else if has(&["stop", "off"]) && !has(&["start", "on "]) {
        Some(&[Colour::Red, Colour::Black, Colour::Grey, Colour::White])
    } else if has(&["start", "run", " on", "on "]) || f == "on" {
        Some(&[Colour::Green, Colour::Black, Colour::Grey, Colour::White])
    } else if has(&["abnormal", "intervention", "override"]) {
        Some(&[Colour::Yellow])
    } else if has(&["jog", "inch", "neutral", "other"]) {
        Some(&[Colour::Black, Colour::Grey, Colour::White])
    } else {
        None
    }
}

/// Push-button actuator colours against their function.
pub(in crate::standards) fn pushbutton_colours(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let mut gaps: Vec<AnyId> = Vec::new();
    let mut odd: BTreeMap<String, Vec<AnyId>> = BTreeMap::new();
    for (device, _) in devices_of_class(e, |c| c == Class::Pushbutton) {
        let at = at_symbols(e, device);
        let tag = e.tag(device);
        let (Some(function), Some(colour)) = (
            device_text(e, device, "function"),
            device_colour(e, device, "actuator_colour"),
        ) else {
            gaps.extend(at);
            continue;
        };
        let Some(allowed) = pushbutton_allowed(function) else {
            odd.entry(function.to_owned()).or_default().extend(at);
            continue;
        };
        match colour {
            Ok(c) if allowed.contains(&c) => s.pass(id),
            Ok(c) => s.fail(
                id,
                at,
                format!(
                    "{tag} ({function}) is {}; that function takes {}",
                    c.name(),
                    list(allowed)
                ),
            ),
            Err(text) => s.unknown(
                id,
                at,
                format!("{tag}: the actuator colour \"{text}\" is not a known code or name"),
            ),
        }
    }
    if !gaps.is_empty() {
        s.unknown(
            id,
            gaps,
            "Push-buttons without the property “function” (start, stop, reset, ...) or “actuator colour” on the device or its part".to_owned(),
        );
    }
    for (function, at) in odd {
        s.unknown(
            id,
            at,
            format!("The function \"{function}\" is not one the colour table knows (start, stop, reset, emergency, abnormal, jog)"),
        );
    }
}

pub(super) fn indicator_allowed(function: &str) -> Option<&'static [Colour]> {
    let f = function.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| f.contains(w));
    if has(&["emergency", "danger", "alarm"]) {
        Some(&[Colour::Red])
    } else if has(&["abnormal", "warning", "caution"]) {
        Some(&[Colour::Yellow])
    } else if has(&["mandatory", "action"]) {
        Some(&[Colour::Blue])
    } else if has(&["normal", "running", "ready", "safe"]) || f == "on" {
        Some(&[Colour::Green])
    } else if has(&["neutral", "information", "info"]) {
        Some(&[Colour::White])
    } else {
        None
    }
}

/// Pilot lamp colours against what they indicate.
pub(in crate::standards) fn indicator_colours(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let mut gaps: Vec<AnyId> = Vec::new();
    let mut odd: BTreeMap<String, Vec<AnyId>> = BTreeMap::new();
    for (device, symbols) in devices_of_class(e, |c| c == Class::Lamp) {
        let at = at_symbols(e, device);
        let tag = e.tag(device);
        let colour = symbols
            .iter()
            .find_map(|x| lamp_colour(&x.symbol.0))
            .map(Ok)
            .or_else(|| device_colour(e, device, "lens_colour"));
        let (Some(function), Some(colour)) = (device_text(e, device, "function"), colour) else {
            gaps.extend(at);
            continue;
        };
        let Some(allowed) = indicator_allowed(function) else {
            odd.entry(function.to_owned()).or_default().extend(at);
            continue;
        };
        match colour {
            Ok(c) if allowed.contains(&c) => s.pass(id),
            Ok(c) => s.fail(
                id,
                at,
                format!(
                    "{tag} ({function}) is {}; that meaning takes {}",
                    c.name(),
                    list(allowed)
                ),
            ),
            Err(text) => s.unknown(
                id,
                at,
                format!("{tag}: the lens colour \"{text}\" is not a known code or name"),
            ),
        }
    }
    if !gaps.is_empty() {
        s.unknown(
            id,
            gaps,
            "Lamps without the property “function” or a colour (a coloured lamp symbol, or the property “lens colour”)"
                .to_owned(),
        );
    }
    for (function, at) in odd {
        s.unknown(
            id,
            at,
            format!("The lamp function \"{function}\" is not one the colour table knows (emergency, abnormal, normal, mandatory, neutral)"),
        );
    }
}

// ----- documentation ---------------------------------------------------------
