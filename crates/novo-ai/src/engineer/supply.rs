//! `supply_pins`: feed the open supply entries of a circuit in one step.
//!
//! A ready-made circuit leaves its entries open on purpose (line phases, control
//! supply, neutral, protective earth): where they come from is a decision of the
//! machine. On a machine of several pages Claude names the potential of every
//! entry and the program ends each on a feed terminal, drawn in the direction the
//! pin leaves its device, so no circuit is left half supplied. All or nothing.

use super::actions::{Env, run};
use super::resolve::{self, text_of};
use novo_core::{Endpoint, Tx};
use novo_editor::pinkind::{PinKind, pin_kind};
use serde_json::{Value, json};

/// The open power, neutral and earth pins of the devices on `page` (all pages when `None`),
/// as `-F1:1` addresses.
pub fn open_entries(tx: &Tx<'_>, env: &Env<'_>, page: Option<novo_core::PageId>) -> Vec<String> {
    let p = tx.project();
    let mut out = Vec::new();
    for s in p.symbols().filter(|s| page.is_none_or(|g| s.page == g)) {
        let Some(device) = s.device().and_then(|d| p.device(d)) else {
            continue;
        };
        let Some(def) = env.library.get(&s.symbol.0) else {
            continue;
        };
        for (i, pin) in s.pins.iter().enumerate() {
            let i = i as u16;
            let power = matches!(
                pin_kind(def, &pin.name),
                PinKind::Power | PinKind::Neutral | PinKind::Earth
            );
            if power
                && p.wires_at(Endpoint::pin(s.id, i)).next().is_none()
                && !s.bridges.iter().any(|b| b.contains(&i))
            {
                out.push(format!("{}:{}", device.tag, pin.name));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn supply_pins(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let page = match text_of(&args["page"]) {
        Some(t) => Some(resolve::page(tx.project(), &t)?),
        None => None,
    };
    let Some(supply) = args["supply"].as_object().filter(|m| !m.is_empty()) else {
        let open = open_entries(tx, env, page);
        return Err(format!(
            "supply is missing: an object of potential to pins, e.g. {{\"L1\": [\"-F1:1\"], \
             \"N\": [\"-K1:A2\"], \"PE\": [\"-M1:PE\"]}}. Open power entries now: {}",
            if open.is_empty() {
                "none".to_string()
            } else {
                open.join(", ")
            }
        ));
    };
    let mut done = Vec::new();
    for (potential, pins) in supply {
        let list = pins
            .as_array()
            .ok_or_else(|| format!("{potential}: give a list of pins"))?;
        for pin in list {
            let mut a = json!({"pin": pin, "potential": potential});
            if let Some(d) = args["distance"].as_f64() {
                a["distance"] = json!(d);
            }
            run(tx, env, "terminate_pin", &a).map_err(|e| format!("{} ({potential}): {e}", pin))?;
            done.push(format!(
                "{} on {potential}",
                text_of(pin).unwrap_or_default()
            ));
        }
    }
    Ok(format!("Supply {} pins: {}", done.len(), done.join(", ")))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout};
    use serde_json::json;

    fn host() -> EngineerHost {
        let mut h = EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        h
    }

    #[test]
    fn without_a_supply_the_open_entries_are_listed() {
        let mut h = host();
        let e = h.apply("supply_pins", &json!({"page": "1"})).unwrap_err();
        assert!(e.contains("-F1:1") && e.contains("-F1:5"), "{e}");
    }

    #[test]
    fn every_entry_of_a_starter_is_ended_in_one_step() {
        let mut h = host();
        let said = h
            .apply(
                "supply_pins",
                &json!({"supply": {
                    "L1": ["-F1:1"], "L2": ["-F1:3"], "L3": ["-F1:5"], "N": ["-K1:A2"]}}),
            )
            .unwrap();
        assert!(said.contains("Supply 4 pins"), "{said}");
        let found = layout::audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn a_wrong_pin_supplies_nothing() {
        let mut h = host();
        let before = h.draft().symbols().count();
        let e = h
            .apply(
                "supply_pins",
                &json!({"supply": {"L1": ["-F1:1"], "L2": ["-F1:99"]}}),
            )
            .unwrap_err();
        assert!(e.contains("-F1:99"), "{e}");
        assert_eq!(h.draft().symbols().count(), before);
    }
}
