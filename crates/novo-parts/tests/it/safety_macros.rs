//! A safety relay macro must be a circuit that can stop something: every contactor it feeds
//! has its main contacts and its feedback contacts drawn, in series and linked to the coil.

use std::collections::BTreeMap;

use novo_core::{BlockDefinitionId, Document, Endpoint, Point, Project, Record, SymbolRole};
use novo_parts::{MacroFile, circuit_library, starter_macros};

/// Every shipped macro that draws a safety relay.
fn safety_relay_macros() -> Vec<MacroFile> {
    let library = circuit_library().unwrap_or_else(|e| panic!("{e}"));
    starter_macros()
        .into_iter()
        .chain(library)
        .map(|(_, f)| f)
        .filter(|f| {
            f.definition
                .members
                .iter()
                .any(|m| matches!(m, Record::Symbol(s) if s.symbol.0 == "iec/safety/relay"))
        })
        .collect()
}

fn placed(file: &MacroFile) -> Document {
    let mut doc = Document::new(Project::new(""));
    doc.transact("place", |tx| {
        let page = tx.add_page("1")?;
        let mut definition = file.definition.clone();
        definition.id = BlockDefinitionId(9_000_000);
        let def = definition.id;
        tx.insert_record(Record::BlockDefinition(definition))?;
        tx.place_block(def, page, Point::new(0.0, 0.0), vec![])?;
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{}: {e}", file.name));
    doc
}

/// Every connection point, as `tag:name`.
fn pins(doc: &Document) -> BTreeMap<String, Endpoint> {
    let p = doc.project();
    let mut all = BTreeMap::new();
    for s in p.symbols() {
        let SymbolRole::Device { device, .. } = s.role else {
            continue;
        };
        let tag = p.device(device).expect("device").tag.to_string();
        for (i, pin) in s.pins.iter().enumerate() {
            let old = all.insert(format!("{tag}:{}", pin.name), Endpoint::pin(s.id, i as u16));
            assert!(old.is_none(), "{tag}:{} is drawn twice", pin.name);
        }
    }
    all
}

#[test]
fn a_safety_relay_macro_draws_what_its_contactors_switch() {
    let macros = safety_relay_macros();
    assert_eq!(macros.len(), 2, "a new safety relay macro: check it here");
    for file in macros {
        let name = &file.name;
        let doc = placed(&file);
        let at = pins(&doc);
        let nets = doc.project().netlist();
        let pin = |key: &str| {
            *at.get(key)
                .unwrap_or_else(|| panic!("{name}: no contact pin {key}"))
        };
        let joined = |a: &str, b: &str| {
            let (x, y) = (nets.net_of(pin(a)), nets.net_of(pin(b)));
            x.is_some() && x == y
        };
        // A pin left for the user: nothing else of the macro is on its net.
        let open = |a: &str| {
            let n = nets.net_of(pin(a));
            n.is_none() || at.values().filter(|&&e| nets.net_of(e) == n).count() == 1
        };
        // Main contacts, -K2 then -K3 in series: either one alone cuts the supply.
        for (top, bottom) in [("1", "2"), ("3", "4"), ("5", "6")] {
            let (in_, mid_a) = (format!("-K2:{top}"), format!("-K2:{bottom}"));
            let (mid_b, out) = (format!("-K3:{top}"), format!("-K3:{bottom}"));
            assert!(joined(&mid_a, &mid_b), "{name}: {mid_a} to {mid_b}");
            assert!(
                open(&in_) && open(&out),
                "{name}: {in_} and {out} are the ends"
            );
        }
        // The control supply of the starters drops with them, so nothing restarts at reset.
        assert!(joined("-K2:14", "-K3:13"), "{name}: 13-14 in series");
        assert!(open("-K2:13") && open("-K3:14"), "{name}: 13-14 ends");
        // Feedback: a contactor that stuck closed keeps the reset button from the relay.
        assert!(joined("-K2:22", "-K3:21"), "{name}: 21-22 in series");
        assert!(open("-K2:21"), "{name}: the loop starts at the supply");
        let reset = at
            .keys()
            .find(|k| k.ends_with(":13") && joined(k, "-K3:22"))
            .cloned()
            .unwrap_or_else(|| panic!("{name}: the feedback loop does not reach a button"));
        let button = reset.trim_end_matches(":13");
        assert!(
            !button.starts_with("-K"),
            "{name}: {reset} is not the reset"
        );
        assert!(
            joined(&format!("{button}:14"), "-K1:S34"),
            "{name}: the reset button closes on S34"
        );
    }
}
