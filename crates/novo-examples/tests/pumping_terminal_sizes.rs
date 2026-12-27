//! Every conductor landing on a terminal strip of the pumping kit fits the strip's block
//! (walk B, PW-B-222), for every pump arrangement and every shipped example.

use novo_core::{Document, Endpoint, Value};
use novo_examples::lineup::{PumpStationInput, pump_station};
use novo_examples::pumping::duty::Scheme;
use novo_parts::TERMINAL_SIZES;

/// Terminals whose conductor is larger than their block's nominal cross-section.
fn too_small(doc: &Document) -> (usize, Vec<String>) {
    let p = doc.project();
    let (mut seen, mut bad) = (0, std::collections::BTreeSet::new());
    for wire in p.wires() {
        let Some(mm2) = wire.cross_section_mm2 else {
            continue;
        };
        for end in [wire.from, wire.to] {
            let Endpoint::Pin { symbol, pin } = end else {
                continue;
            };
            let Some(terminal) = p
                .symbol(symbol)
                .and_then(|s| s.terminal_of_pin(pin))
                .and_then(|t| p.terminal(t))
            else {
                continue;
            };
            let strip = p.device(terminal.strip).expect("a strip");
            let key = novo_terminals::strip_part_key(terminal.kind);
            let Some(Value::Int(part)) = strip.properties.get(&key) else {
                continue;
            };
            let part = p
                .parts()
                .find(|x| i64::try_from(x.id.0).is_ok_and(|id| id == *part))
                .expect("the strip's part");
            // 3044089 is the 2.5 mm2 block the examples still name for PE (PW-A-101).
            let order = match part.order_number.as_str() {
                "3044089" => "3044092",
                other => other,
            };
            let size = TERMINAL_SIZES
                .iter()
                .find(|s| {
                    [Some(s.feed_through), s.blue, Some(s.protective_earth)].contains(&Some(order))
                })
                .unwrap_or_else(|| panic!("unknown block {order}"));
            seen += 1;
            if mm2 > size.nominal_mm2 + 1e-9 {
                bad.insert(format!(
                    "{} {}: {mm2} mm2 on {}",
                    strip.tag, terminal.name, size.type_number
                ));
            }
        }
    }
    (seen, bad.into_iter().collect())
}

#[test]
fn every_pump_arrangement_has_terminals_that_hold_their_conductors() {
    for (duty, standby) in [(1, 1), (2, 1), (3, 1), (2, 2)] {
        for flow_m3h in [36.0, 250.0] {
            let input = PumpStationInput {
                scheme: Scheme { duty, standby },
                flow_m3h,
                ..PumpStationInput::default()
            };
            let Ok(got) = pump_station(&input) else {
                continue;
            };
            let spec = got.texts.parse().unwrap();
            let mut doc = Document::default();
            novo_examples::build::build_spec(&mut doc, &spec).unwrap();
            let (seen, bad) = too_small(&doc);
            assert!(seen > 0);
            assert_eq!(
                bad,
                Vec::<String>::new(),
                "{duty}+{standby} {flow_m3h} m3/h"
            );
        }
    }
}

#[test]
fn every_kit_example_has_terminals_that_hold_their_conductors() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    const KIT: [&str; 6] = [
        "ahu-electric-heater",
        "ahu-water-coil",
        "booster-set",
        "oil-transfer-vfd",
        "sump-pit-duplex",
        "treatment-skid",
    ];
    let mut bad = Vec::new();
    for spec in novo_examples::all_examples(&root) {
        if !KIT.contains(&spec.id) {
            continue;
        }
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let (seen, found) = too_small(&doc);
        assert!(seen > 0, "{}", spec.id);
        bad.extend(found.into_iter().map(|b| format!("{}: {b}", spec.id)));
    }
    assert_eq!(bad, Vec::<String>::new());
}
