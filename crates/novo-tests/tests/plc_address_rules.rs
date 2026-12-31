//! The address rules: separate analog block, card boundaries, and the default packing.

use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::{Template, Wizard};
use novo_core::{Document, Project};
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind};
use novo_plc::commands::{apply_renumber, renumber_plan, renumber_plan_with};
use novo_plc::{AddressRules, Space, cards};

fn cabinet() -> Document {
    let st = PlcStation {
        groups: [
            ("Switch", SignalKind::DiNo, 20),
            ("Valve", SignalKind::DqValve, 3),
            ("Level", SignalKind::AiTransmitter, 6),
        ]
        .into_iter()
        .map(|(name, kind, count)| SignalGroup {
            name: name.into(),
            kind,
            count,
            node: String::new(),
            link: None,
        })
        .collect(),
        ..PlcStation::default()
    };
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("addr"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    doc
}

fn apply(doc: &mut Document, rules: &AddressRules) {
    let stations: std::collections::BTreeSet<String> = cards(doc.project())
        .into_iter()
        .map(|c| c.station)
        .collect();
    for s in stations {
        let plan = renumber_plan_with(doc.project(), &s, rules);
        doc.transact("rules", |tx| apply_renumber(tx, &plan))
            .unwrap();
    }
}

/// Start bytes by space, analog cards first flagged.
fn starts(doc: &Document, space: Space) -> Vec<(bool, u32, u32)> {
    cards(doc.project())
        .iter()
        .filter(|c| c.bytes(space) > 0)
        .map(|c| {
            (
                c.channels().has_analog(space),
                c.range(space).unwrap().start,
                c.bytes(space),
            )
        })
        .collect()
}

#[test]
fn analog_cards_start_at_their_own_byte_and_cards_keep_the_boundary() {
    let mut doc = cabinet();
    let rules = AddressRules {
        digital_start: 10,
        analog_start: Some(100),
        align: 4,
    };
    apply(&mut doc, &rules);
    for space in Space::ALL {
        for (analog, start, _) in starts(&doc, space) {
            assert_eq!(start % 4, 0, "{space:?} {start}");
            if analog {
                assert!(start >= 100, "analog at {start}");
            } else {
                assert!((10..100).contains(&start), "digital at {start}");
            }
        }
    }
    // a second run has nothing left to move
    for c in cards(doc.project()) {
        assert!(renumber_plan_with(doc.project(), &c.station, &rules).is_empty());
    }
}

#[test]
fn an_analog_start_inside_the_digital_block_never_overlaps_it() {
    let mut doc = cabinet();
    apply(
        &mut doc,
        &AddressRules {
            digital_start: 0,
            analog_start: Some(1),
            align: 1,
        },
    );
    for space in Space::ALL {
        let mut used = std::collections::BTreeSet::new();
        for (_, start, bytes) in starts(&doc, space) {
            for b in start..start + bytes {
                assert!(used.insert(b), "{space:?} byte {b} used twice");
            }
        }
    }
}

#[test]
fn the_default_rules_are_the_programs_own_renumbering() {
    let doc = cabinet();
    for c in cards(doc.project()) {
        assert_eq!(
            renumber_plan(doc.project(), &c.station),
            renumber_plan_with(doc.project(), &c.station, &AddressRules::default())
        );
    }
}

#[test]
fn the_wizard_and_its_card_are_accepted() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../addons/plc-kit/pack/data"
    );
    let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).unwrap();
    Wizard::parse(&read("wizards/plc-address-rules.wizard.toml"), GENERATORS).unwrap();
    Template::parse(
        &read("templates/plc-address-rules.template.toml"),
        GENERATORS,
    )
    .unwrap();
}
