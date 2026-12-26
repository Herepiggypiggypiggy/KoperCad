//! No two channels of a PLC card in the shipped cabinet show the same pin number (walk PC2-194).

use std::collections::BTreeSet;

#[test]
fn every_card_channel_has_its_own_pin_number() {
    let mut doc = novo_core::Document::default();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.project();
    let mut seen = BTreeSet::new();
    let mut channels = 0;
    for symbol in project.symbols() {
        if !symbol.properties.contains_key(novo_plc::card::CHANNEL) {
            continue;
        }
        channels += 1;
        let device = symbol.device().expect("a channel belongs to a card");
        for pin in &symbol.pins {
            assert!(
                seen.insert((device, pin.name.clone())),
                "two channels of one card show pin {}",
                pin.name
            );
        }
    }
    assert!(channels > 6, "{channels} channels");
}
