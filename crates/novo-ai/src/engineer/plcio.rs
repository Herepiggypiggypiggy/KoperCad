//! `plc_io`: the PLC I/O pages of a machine from its signal list.
//!
//! Claude lists the signals (the sensor or actuator, what it says, DI, DQ, AI ...) and the
//! program does what the I/O list import of the PLC window does: plans the cards the signals
//! need (a page, a terminal strip and the wires per card), gives every signal its channel and
//! address, keeps the addresses a list states, and leaves spares. The answer is the signal
//! table with the address of every signal, so Claude can say and check what the PLC program
//! must use. All or nothing.

use super::actions::Env;
use super::resolve::text_of;
use novo_core::Tx;
use novo_plc::generate::list::{IoItem, IoList, read_address, signal_kind};
use novo_plc::generate::{Options, apply, plan};
use serde_json::Value;

pub fn plc_io(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let signals = args["signals"]
        .as_array()
        .filter(|s| !s.is_empty())
        .ok_or("signals is missing: a list of {tag, description, type, address?, station?}")?;
    let mut items = Vec::new();
    for (i, s) in signals.iter().enumerate() {
        let tag = text_of(&s["tag"]).ok_or_else(|| format!("signal {}: tag is missing", i + 1))?;
        let kind_text = text_of(&s["type"]).unwrap_or_default();
        let kind = signal_kind(&kind_text).ok_or_else(|| {
            format!(
                "signal {tag}: type {kind_text:?} is not DI, DQ, RO, AI or AQ (digital or analog, input or output, RO a relay output)"
            )
        })?;
        let address_text = text_of(&s["address"]).unwrap_or_default();
        let address =
            if address_text.is_empty() {
                None
            } else {
                Some(read_address(&address_text).ok_or_else(|| {
                    format!("signal {tag}: {address_text:?} is not a PLC address")
                })?)
            };
        items.push(IoItem {
            line: i + 1,
            tag,
            description: text_of(&s["description"]).unwrap_or_default(),
            kind,
            address_text,
            address,
            station: text_of(&s["station"]).unwrap_or_default(),
            plc_tag: text_of(&s["plc_tag"]).unwrap_or_default(),
        });
    }
    let list = IoList {
        items,
        notes: Vec::new(),
    };
    let mut options = Options::default();
    if let Some(l) = text_of(&args["card_letter"]) {
        options.card_letter = l.trim_start_matches('-').to_string();
    }
    let size = |key: &str, ok: &[u16]| -> Result<Option<u16>, String> {
        let v = &args[key];
        if v.is_null() {
            return Ok(None);
        }
        v.as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| ok.contains(n))
            .map(Some)
            .ok_or_else(|| {
                let list: Vec<String> = ok.iter().map(u16::to_string).collect();
                format!("{key} must be one of {}", list.join(", "))
            })
    };
    if let Some(n) = size("digital_per_card", &[8, 16, 32])? {
        options.digital_per_card = n;
    }
    if let Some(n) = size("analog_per_card", &[2, 4, 8])? {
        options.analog_per_card = n;
    }
    if let Some(k) = args["keep_addresses"].as_bool() {
        options.keep_addresses = k;
    }
    let planned = plan(tx.project(), &list, &options);
    if planned.is_empty() {
        return Err(planned.summary());
    }
    let built = apply(tx, env.library, &list, &planned).map_err(|e| e.to_string())?;
    let style = novo_plc::address_style(tx.project());
    let mut rows = Vec::new();
    for (card, device) in planned.cards.iter().zip(&built.cards) {
        let Some(read) = tx
            .project()
            .device(*device)
            .and_then(|d| novo_plc::Card::read(tx.project(), d))
        else {
            continue;
        };
        for (channel, item) in card.layout.channels().iter().zip(&card.channels) {
            let Some(i) = item else { continue };
            let address = read
                .address_in(channel.kind, channel.number, style)
                .map(|a| a.format(style))
                .unwrap_or_else(|| "?".into());
            rows.push(format!(
                "{} = {} {} {} ({})",
                list.items[*i].tag,
                card.tag,
                channel.kind.code(),
                channel.number,
                address
            ));
        }
    }
    let pages: Vec<String> = built
        .pages
        .iter()
        .filter_map(|p| tx.project().page(*p).map(|p| p.name.clone()))
        .collect();
    Ok(format!(
        "PLC I/O: {} Pages {}. Signals: {}",
        planned.summary(),
        pages.join(", "),
        rows.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout};
    use serde_json::json;

    fn host() -> EngineerHost {
        EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        )
    }

    fn signals() -> serde_json::Value {
        json!({"signals": [
          {"tag": "S1", "description": "Start", "type": "DI"},
          {"tag": "S2", "description": "Stop", "type": "DI"},
          {"tag": "S3", "description": "Emergency stop", "type": "DI"},
          {"tag": "K1", "description": "Motor contactor", "type": "DQ"},
          {"tag": "H1", "description": "Run lamp", "type": "DQ"},
          {"tag": "B1", "description": "Level", "type": "AI"}]})
    }

    #[test]
    fn six_signals_become_cards_pages_and_an_address_table() {
        let mut h = host();
        let said = h.apply("plc_io", &signals()).unwrap();
        assert!(said.contains("S1 = ") && said.contains("%IX0.0"), "{said}");
        assert!(said.contains("K1 = ") && said.contains("%Q"), "{said}");
        let p = h.draft();
        assert!(p.pages().count() >= 3, "a page per card");
        assert!(p.devices().any(|d| d.kind == novo_core::DeviceKind::Plc));
        let found = layout::audit(p, crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
        assert_eq!(h.steps().len(), 1);
    }

    #[test]
    fn stated_addresses_are_kept() {
        let mut h = host();
        let a = json!({"signals": [
          {"tag": "S1", "type": "DI", "address": "%I0.0"},
          {"tag": "S2", "type": "DI", "address": "%I0.3"}]});
        let said = h.apply("plc_io", &a).unwrap();
        assert!(said.contains("%IX0.3"), "{said}");
    }

    #[test]
    fn a_bad_type_or_address_builds_nothing() {
        let mut h = host();
        let e = h
            .apply(
                "plc_io",
                &json!({"signals": [{"tag": "S1", "type": "banana"}]}),
            )
            .unwrap_err();
        assert!(e.contains("banana"), "{e}");
        let e = h
            .apply(
                "plc_io",
                &json!({"signals": [{"tag": "S1", "type": "DI", "address": "zzz"}]}),
            )
            .unwrap_err();
        assert!(e.contains("not a PLC address"), "{e}");
        assert_eq!(h.draft().pages().count(), 0);
    }

    #[test]
    fn a_card_size_outside_the_list_is_refused_not_a_panic() {
        for (key, value) in [
            ("digital_per_card", json!(0)),
            ("digital_per_card", json!(3)),
            ("digital_per_card", json!("16")),
            ("analog_per_card", json!(0)),
            ("analog_per_card", json!(3)),
        ] {
            let mut h = host();
            let mut args = signals();
            args[key] = value;
            let e = h.apply("plc_io", &args).unwrap_err();
            assert!(e.contains(key) && e.contains("must be one of"), "{e}");
            assert_eq!(h.draft().symbols().count(), 0);
        }
        let mut h = host();
        let mut args = signals();
        args["digital_per_card"] = json!(8);
        args["analog_per_card"] = json!(2);
        h.apply("plc_io", &args).unwrap();
    }
}
