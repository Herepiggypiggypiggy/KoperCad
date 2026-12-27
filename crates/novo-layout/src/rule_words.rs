//! Place rules said the way a person would say them: the Place rules panel, the inspector and
//! the problem sentences use these instead of the rule file's syntax.

use crate::rules::{Class, KindRule, RailUse, Zone};

/// The name of one letter code (IEC 81346 kind letters) in plain words.
pub fn code_name(code: &str) -> &'static str {
    match code.to_ascii_uppercase().as_str() {
        "Q" => "circuit breakers and switches",
        "F" => "fuses and protection",
        "G" => "power supplies",
        "A" => "controllers and modules",
        "K" => "relays and contactors",
        "T" => "drives and transformers",
        "U" => "converters",
        "X" => "terminals",
        "S" => "operator switches",
        "H" => "lamps and signals",
        "M" => "motors",
        "P" => "meters",
        "B" => "sensors",
        "Y" => "valves and actuators",
        "W" => "cables",
        "R" => "resistors",
        "C" => "capacitors",
        "*" => "everything else",
        _ => "devices",
    }
}

/// The title of a rule card: the names of its codes, e.g. "Circuit breakers
/// and switches, fuses and protection".
pub fn rule_title(rule: &KindRule) -> String {
    let mut names: Vec<&str> = Vec::new();
    for code in &rule.codes {
        let name = code_name(code);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let joined = names.join(", ");
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "New kind".to_owned(),
    }
}

pub fn zone_words(zone: Zone) -> &'static str {
    match zone {
        Zone::Top => "the top of the plate",
        Zone::Middle => "the middle of the plate",
        Zone::Bottom => "the bottom of the plate",
    }
}

/// One sentence for a rule, the way a person would say it.
pub fn rule_sentence(rule: &KindRule) -> String {
    let codes = rule.codes.join(", ");
    let rail = match rule.rail {
        RailUse::Own => "on rails of their own",
        RailUse::Shared => "on rails shared with other shared kinds",
    };
    let class = match rule.class {
        Class::Power => " They carry power, so their wiring duct is kept apart from signal ducts.",
        // A motor contactor has the letter K too: do not tell the reader it carries signals
        // only (PC2-246).
        Class::Signal if rule.codes.iter().any(|c| c == "K") => {
            " Their wiring duct is planned as a signal duct, apart from power ducts. \
             A motor contactor's main wires carry power: check where they run."
        }
        Class::Signal => {
            " They carry signals, so their wiring duct is kept apart from power ducts."
        }
        Class::Mixed => " They fit next to a power or a signal duct.",
    };
    let mut spacing = String::new();
    if let Some(g) = rule.gap {
        spacing.push_str(&format!(" {g:.0} mm between neighbours."));
    }
    match (rule.above, rule.below) {
        (Some(a), Some(b)) if (a - b).abs() < 0.01 => {
            spacing.push_str(&format!(" {a:.0} mm of room above and below."));
        }
        (a, b) => {
            if let Some(a) = a {
                spacing.push_str(&format!(" {a:.0} mm of room above."));
            }
            if let Some(b) = b {
                spacing.push_str(&format!(" {b:.0} mm of room below."));
            }
        }
    }
    format!(
        "Devices with letter {codes} go to {}, {rail}.{class}{spacing}",
        zone_words(rule.zone)
    )
}
