//! Pages from an I/O list: cards, pages, terminals and wires from a list,
//! addresses kept, and one undo step.

use novo_core::{Document, SymbolRole};
use novo_plc::generate::{Options, apply, plan, read_list};
use novo_plc::{ChannelType, PlcIndex, cards};
use novo_symbols::{Library, Pack};

const LIST: &str = "Tag,Description,Type,Address\n\
    -B1,Feed pump running,DI,\n\
    -B2,Level high,DI,\n\
    -S1,Start,DI,\n\
    -Y1,Valve open,DQ,\n\
    -Y2,Valve close,DQ,\n\
    -B3,Pressure,4-20 mA in,\n";

fn library() -> &'static Library {
    Library::shared(Pack::Iec)
}

fn import(doc: &mut Document, text: &str, options: &Options) -> novo_plc::generate::Plan {
    let list = read_list(text.as_bytes()).unwrap();
    let plan = plan(doc.project(), &list, options);
    doc.transact("Import I/O list", |tx| apply(tx, library(), &list, &plan))
        .unwrap();
    plan
}

#[test]
fn a_list_becomes_cards_pages_terminals_and_wires() {
    let mut doc = Document::default();
    let plan = import(&mut doc, LIST, &Options::default());
    // One card per signal type: DI8, DQ8, AI2.
    assert_eq!(plan.cards.len(), 3);
    let project = doc.project();
    assert_eq!(project.pages_in_order().len(), 3);
    let all = cards(project);
    assert_eq!(all.len(), 3);
    // Three strips, six terminals, six channel wires.
    let strips = project
        .devices()
        .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
        .count();
    assert_eq!(strips, 3);
    assert_eq!(project.wires().count(), 6);
    // Every wire ends on a channel and a terminal: nothing open.
    assert_eq!(
        project
            .symbols()
            .filter(|s| matches!(s.role, SymbolRole::Terminal { .. }))
            .count(),
        6
    );
    let index = PlcIndex::build(project, library());
    let rows = index.io_rows(project);
    let drawn: Vec<_> = rows.iter().filter(|r| !r.spare).collect();
    assert_eq!(drawn.len(), 6);
    let b1 = drawn
        .iter()
        .find(|r| r.signal == "Feed pump running")
        .unwrap();
    assert_eq!(b1.address.as_deref(), Some("%IX0.0"));
    assert_eq!(b1.terminals.len(), 1);
    assert!(b1.drawn_at.is_some());
    // Every channel of a card, spares too, is drawn on a terminal of its own.
    let mut terminals = std::collections::BTreeSet::new();
    for symbol in project.symbols() {
        if symbol.properties.contains_key(novo_plc::card::CHANNEL) {
            for pin in &symbol.pins {
                assert!(
                    terminals.insert((symbol.device(), pin.name.clone())),
                    "two channels of one card are on terminal {}",
                    pin.name
                );
            }
        }
    }
    assert_eq!(terminals.len(), 8 + 8 + 2);
    // Five DI/DQ channels are spares of their 8-channel cards.
    assert_eq!(rows.iter().filter(|r| r.spare).count(), 5 + 6 + 1);
    // Analog value on a word.
    let ai = drawn
        .iter()
        .find(|r| r.kind == ChannelType::AnalogInput)
        .unwrap();
    assert_eq!(ai.address.as_deref(), Some("%IW2"));
}

#[test]
fn one_undo_removes_everything() {
    let mut doc = Document::default();
    import(&mut doc, LIST, &Options::default());
    doc.undo().unwrap();
    let project = doc.project();
    assert_eq!(cards(project).len(), 0);
    assert_eq!(project.pages_in_order().len(), 0);
    assert_eq!(project.wires().count(), 0);
    assert_eq!(project.symbols().count(), 0);
}

#[test]
fn importing_the_same_list_again_adds_nothing() {
    let mut doc = Document::default();
    import(&mut doc, LIST, &Options::default());
    let again = import(&mut doc, LIST, &Options::default());
    assert!(again.is_empty());
    assert!(
        again
            .notes
            .iter()
            .any(|n| n.text.contains("already in the project"))
    );
    assert_eq!(cards(doc.project()).len(), 3);
}

#[test]
fn a_changed_list_adds_only_the_new_signals_after_the_existing_cards() {
    let mut doc = Document::default();
    import(&mut doc, LIST, &Options::default());
    let more = format!("{LIST}-B9,Door closed,DI,\n");
    let plan = import(&mut doc, &more, &Options::default());
    assert_eq!(plan.signals(), 1);
    let index = PlcIndex::build(doc.project(), library());
    let rows = index.io_rows(doc.project());
    let b9 = rows.iter().find(|r| r.signal == "Door closed").unwrap();
    // Existing cards never move: the new card follows the AI card (bytes 2 to 5).
    assert_eq!(b9.address.as_deref(), Some("%IX6.0"));
}

#[test]
fn addresses_in_the_list_are_kept_with_spares_in_the_gaps() {
    let list = "Tag,Description,Address\n\
        -B1,One,%IX2.0\n\
        -B2,Two,%IX2.1\n\
        -B3,Three,%IX2.4\n\
        -B4,Far,%IX4.0\n\
        -Y1,Out,%QX0.2\n";
    let mut doc = Document::default();
    import(&mut doc, list, &Options::default());
    let index = PlcIndex::build(doc.project(), library());
    let rows = index.io_rows(doc.project());
    let at = |signal: &str| {
        rows.iter()
            .find(|r| r.signal == signal)
            .and_then(|r| r.address.clone())
    };
    assert_eq!(at("One").as_deref(), Some("%IX2.0"));
    assert_eq!(at("Two").as_deref(), Some("%IX2.1"));
    assert_eq!(at("Three").as_deref(), Some("%IX2.4"));
    assert_eq!(at("Far").as_deref(), Some("%IX4.0"));
    assert_eq!(at("Out").as_deref(), Some("%QX0.2"));
}

#[test]
fn a_clash_with_an_existing_card_falls_back_to_assigned_addresses() {
    let mut doc = Document::default();
    import(
        &mut doc,
        "Tag,Description,Type\n-B1,First,DI\n",
        &Options::default(),
    );
    // The list wants byte 0 again, where the first card already is.
    let list = "Tag,Description,Address\n-B7,Second,%IX0.0\n";
    let plan = import(&mut doc, list, &Options::default());
    assert!(plan.notes.iter().any(|n| n.text.contains("overlap")));
    let index = PlcIndex::build(doc.project(), library());
    let rows = index.io_rows(doc.project());
    let second = rows.iter().find(|r| r.signal == "Second").unwrap();
    assert_eq!(second.address.as_deref(), Some("%IX1.0"));
}

#[test]
fn more_signals_than_a_card_holds_make_more_cards() {
    let mut text = String::from("Tag,Description,Type\n");
    for n in 0..20 {
        text.push_str(&format!("-B{n},Sensor {n},DI\n"));
    }
    let mut doc = Document::default();
    let plan = import(&mut doc, &text, &Options::default());
    assert_eq!(plan.cards.len(), 2);
    assert_eq!(plan.cards[0].channels.len(), 16);
    assert_eq!(plan.cards[1].channels.len(), 8);
    assert_eq!(plan.cards[1].spares(), 4);
}

#[test]
fn a_card_tag_is_free_in_every_plant_and_location() {
    let mut doc = Document::default();
    doc.transact("Card elsewhere", |tx| {
        tx.add_device(novo_core::DeviceTag::parse("=P1+CAB-A1")?, "Contactor")
            .map(|_| ())
    })
    .unwrap();
    import(
        &mut doc,
        "Tag,Description,Type\n-B1,First,DI\n",
        &Options::default(),
    );
    let project = doc.project();
    let tags: Vec<String> = cards(project)
        .iter()
        .filter_map(|c| project.device(c.device))
        .map(|d| d.tag.to_string())
        .collect();
    assert!(!tags.iter().any(|t| t == "-A1"), "{tags:?}");
}

#[test]
fn a_card_never_takes_a_tag_the_list_uses() {
    let mut doc = Document::default();
    import(
        &mut doc,
        "Tag,Description,Type\nA1,Pump,DI\nK1,Contactor,DQ\n",
        &Options::default(),
    );
    let project = doc.project();
    let tags: Vec<String> = cards(project)
        .iter()
        .filter_map(|c| project.device(c.device))
        .map(|d| d.tag.to_string())
        .collect();
    assert!(!tags.iter().any(|t| t == "-A1" || t == "-K1"), "{tags:?}");
    assert_eq!(tags.len(), 2);
}

#[test]
fn the_page_shows_the_whole_card_with_its_spares() {
    let mut doc = Document::default();
    import(
        &mut doc,
        "Tag,Description,Type\nB1,Sensor,DI\n",
        &Options::default(),
    );
    let project = doc.project();
    // One signal on a DI8 card: eight channel symbols, one terminal, one wire.
    let channels = project
        .symbols()
        .filter(|s| matches!(s.role, SymbolRole::Device { .. }))
        .count();
    assert_eq!(channels, 8);
    assert_eq!(project.wires().count(), 1);
    let index = PlcIndex::build(project, library());
    let rows = index.io_rows(project);
    assert_eq!(rows.iter().filter(|r| r.spare).count(), 7);
}

#[test]
fn a_duplicate_address_note_names_the_other_row() {
    let mut doc = Document::default();
    let plan = import(
        &mut doc,
        "Tag,Description,Type,Address\nS1,Start,DI,E0.0\nS2,Stop,DI,E0.0\n",
        &Options::default(),
    );
    let note = plan
        .notes
        .iter()
        .find(|n| n.text.contains("same address"))
        .unwrap();
    assert!(
        note.text.contains("S1") && note.text.contains("S2"),
        "{}",
        note.text
    );
    assert!(note.text.contains("row 2"), "{}", note.text);
}

#[test]
fn the_address_text_under_a_channel_follows_a_renumbering() {
    use novo_plc::card::{ADDRESS_TEXT, start_key};
    let mut doc = Document::default();
    import(
        &mut doc,
        "Tag,Description,Type\nB1,Sensor,DI\n",
        &Options::default(),
    );
    let text = |doc: &Document| {
        doc.project()
            .symbols()
            .find_map(|s| match s.properties.get(ADDRESS_TEXT) {
                Some(novo_core::Value::Text(t)) => Some(t.clone()),
                _ => None,
            })
    };
    assert_eq!(text(&doc).as_deref(), Some("%IX0.0"));
    let card = cards(doc.project())[0].device;
    doc.transact("Move the card", |tx| {
        tx.set_property(card, start_key(novo_plc::Space::Input), Some(8i64.into()))?;
        novo_plc::sync_address_texts(tx, library()).map(|_| ())
    })
    .unwrap();
    assert_eq!(text(&doc).as_deref(), Some("%IX8.0"));
}

#[test]
fn a_spare_channel_shows_its_address_too_and_it_follows_the_card() {
    use novo_plc::card::{ADDRESS_TEXT, SPARE, start_key};
    let mut doc = Document::default();
    import(
        &mut doc,
        "Tag,Description,Type\nB1,Sensor,DI\n",
        &Options::default(),
    );
    let spares = |doc: &Document| -> Vec<String> {
        let mut texts: Vec<String> = doc
            .project()
            .symbols()
            .filter(|s| s.properties.contains_key(SPARE))
            .filter_map(|s| match s.properties.get(ADDRESS_TEXT) {
                Some(novo_core::Value::Text(t)) => Some(t.clone()),
                _ => None,
            })
            .collect();
        texts.sort();
        texts
    };
    let first = spares(&doc);
    assert_eq!(first.len(), 7);
    assert_eq!(first[0], "%IX0.1");
    // A text object of the page prints it, as for a signal.
    let printed = doc
        .project()
        .texts()
        .filter(|t| {
            matches!(&t.content, novo_core::TextContent::Property { key } if key == ADDRESS_TEXT)
        })
        .count();
    assert_eq!(printed, 8);
    let card = cards(doc.project())[0].device;
    doc.transact("Move the card", |tx| {
        tx.set_property(card, start_key(novo_plc::Space::Input), Some(8i64.into()))?;
        novo_plc::sync_address_texts(tx, library()).map(|_| ())
    })
    .unwrap();
    assert_eq!(spares(&doc)[0], "%IX8.1");
}

#[test]
fn a_project_without_address_texts_is_not_indexed_to_look_for_stale_ones() {
    let doc = Document::default();
    assert!(novo_plc::stale_address_texts(doc.project(), library()).is_empty());
}
