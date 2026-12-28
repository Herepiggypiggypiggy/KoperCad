//! PLC edits, each one transaction and one undo step.

use novo_core::{DeviceTag, Document, Endpoint, Pin, Placement, Point, SymbolRole, Value};
use novo_plc::card::CHANNELS;
use novo_plc::commands::{
    NewCardLayout, StartMove, add_card, apply_renumber, place_channel, renumber_plan,
    signal_channel_type, to_plc,
};
use novo_plc::{ChannelType, FromKey, PlcIndex, Space, cards};

fn typed(layout: &str) -> NewCardLayout {
    NewCardLayout::Typed(layout.parse().unwrap())
}

fn pin() -> Vec<Pin> {
    vec![Pin::new("1", 0.0, 0.0)]
}

#[test]
fn added_cards_get_the_next_free_range() {
    let mut doc = Document::default();
    let (a, b) = doc
        .transact("Cards", |tx| {
            let a = add_card(
                tx,
                DeviceTag::parse("-K1")?,
                "DI card",
                typed("DI16"),
                "",
                Some(1),
            )?;
            let b = add_card(
                tx,
                DeviceTag::parse("-K2")?,
                "",
                typed("DI8 AQ2"),
                "",
                Some(2),
            )?;
            Ok((a, b))
        })
        .unwrap()
        .0;
    let all = cards(doc.project());
    assert_eq!(all[0].device, a);
    assert_eq!(all[0].range(Space::Input), Some(0..2));
    assert_eq!(all[1].device, b);
    assert_eq!(all[1].range(Space::Input), Some(2..3));
    assert_eq!(all[1].range(Space::Output), Some(0..4));
    // A part with a layout works the same way.
    let c = doc
        .transact("Card from part", |tx| {
            let part = tx.add_part("Acme", "AI4")?;
            tx.set_property(part, CHANNELS, Some(Value::from("AI4")))?;
            add_card(
                tx,
                DeviceTag::parse("-K3")?,
                "",
                NewCardLayout::Part(part),
                "",
                Some(3),
            )
        })
        .unwrap()
        .0;
    let card = cards(doc.project())
        .into_iter()
        .find(|x| x.device == c)
        .unwrap();
    // After -K2's byte 2, on a word.
    assert_eq!(card.range(Space::Input), Some(4..12));
    doc.undo().unwrap();
    assert_eq!(cards(doc.project()).len(), 2);
}

#[test]
fn channels_are_placed_in_order_until_the_card_is_full() {
    let mut doc = Document::default();
    let (page, card) = doc
        .transact("Setup", |tx| {
            let page = tx.add_page("1")?;
            let card = add_card(tx, DeviceTag::parse("-K1")?, "", typed("DI2"), "", None)?;
            Ok((page, card))
        })
        .unwrap()
        .0;
    let place = |doc: &mut Document, x: f64| {
        doc.transact("Place", |tx| {
            place_channel(
                tx,
                &FromKey,
                card,
                ChannelType::DigitalInput,
                page,
                "iec/plc/digital_input",
                Placement::at(Point::new(x, 0.0)),
                pin(),
            )
        })
        .map(|r| r.0)
    };
    let first = place(&mut doc, 10.0).unwrap();
    let second = place(&mut doc, 20.0).unwrap();
    let index = PlcIndex::build(doc.project(), &FromKey);
    assert_eq!(index.address_label(first).as_deref(), Some("%IX0.0"));
    assert_eq!(index.address_label(second).as_deref(), Some("%IX0.1"));
    assert!(place(&mut doc, 30.0).is_err());
    assert_eq!(
        doc.project().symbols().count(),
        2,
        "a refused placement leaves nothing"
    );
}

#[test]
fn to_plc_places_and_connects_in_one_step() {
    let mut doc = Document::default();
    let (card, contact) = doc
        .transact("Setup", |tx| {
            let page = tx.add_page("1")?;
            let card = add_card(tx, DeviceTag::parse("-K1")?, "", typed("DI8"), "", None)?;
            let k9 = tx.add_device(DeviceTag::parse("-K9")?, "Pump running")?;
            let contact = tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(50.0, 40.0)),
                vec![Pin::new("13", 0.0, -5.0), Pin::new("14", 0.0, 5.0)],
                SymbolRole::Device {
                    device: k9,
                    main: false,
                },
            )?;
            Ok((card, contact))
        })
        .unwrap()
        .0;
    let kind = signal_channel_type("contact.nc").unwrap();
    let channel = doc
        .transact("To PLC", |tx| {
            to_plc(
                tx,
                &FromKey,
                card,
                Endpoint::pin(contact, 1),
                kind,
                "iec/plc/digital_input",
                Placement::at(Point::new(50.0, 60.0)),
                pin(),
            )
        })
        .unwrap()
        .0;
    let index = PlcIndex::build(doc.project(), &FromKey);
    assert_eq!(index.channel_of(channel).unwrap().number, Some(0));
    assert!(index.issues().is_empty(), "{:?}", index.issues());
    let rows = index.io_rows(doc.project());
    assert_eq!(rows[0].signal, "Pump running");
    doc.undo().unwrap();
    assert_eq!(doc.project().symbol(channel), None);
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn to_plc_refuses_to_run_along_another_wire() {
    let mut doc = Document::default();
    let (card, contact) = doc
        .transact("Setup", |tx| {
            let page = tx.add_page("1")?;
            let card = add_card(tx, DeviceTag::parse("-K1")?, "", typed("DI8"), "", None)?;
            let k9 = tx.add_device(DeviceTag::parse("-K9")?, "Pump running")?;
            let contact = tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(50.0, 40.0)),
                vec![Pin::new("13", 0.0, -5.0), Pin::new("14", 0.0, 5.0)],
                SymbolRole::Device {
                    device: k9,
                    main: false,
                },
            )?;
            // A wire lying on the straight line from the contact's pin 14
            // down to where the channel will be.
            let a = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(50.0, 50.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            let b = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(50.0, 55.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
            Ok((card, contact))
        })
        .unwrap()
        .0;
    let symbols = doc.project().symbols().count();
    let wires = doc.project().wires().count();
    let result = doc.transact("To PLC", |tx| {
        to_plc(
            tx,
            &FromKey,
            card,
            Endpoint::pin(contact, 1),
            ChannelType::DigitalInput,
            "iec/plc/digital_input",
            Placement::at(Point::new(50.0, 60.0)),
            pin(),
        )
    });
    let error = result.unwrap_err().to_string();
    assert!(error.contains("run along the wire"), "{error}");
    // Nothing was placed or drawn: the refusal rolls the whole step back.
    assert_eq!(doc.project().symbols().count(), symbols);
    assert_eq!(doc.project().wires().count(), wires);
}

#[test]
fn renumber_io_repacks_in_slot_order() {
    let mut doc = Document::default();
    let (a, b, c) = doc
        .transact("Cards", |tx| {
            let a = add_card(tx, DeviceTag::parse("-K1")?, "", typed("DI16"), "", Some(1))?;
            let b = add_card(tx, DeviceTag::parse("-K2")?, "", typed("DI8"), "", Some(2))?;
            let c = add_card(tx, DeviceTag::parse("-K3")?, "", typed("AI2"), "", Some(3))?;
            Ok((a, b, c))
        })
        .unwrap()
        .0;
    assert!(renumber_plan(doc.project(), "").is_empty());
    doc.transact("Delete", |tx| tx.remove(a)).unwrap();
    // -K2 sat at byte 2 and -K3 at 4; re-packed they start at 0 and 2.
    let plan = renumber_plan(doc.project(), "");
    assert!(plan.skipped.is_empty());
    assert_eq!(
        plan.moves,
        [
            StartMove {
                card: b,
                space: Space::Input,
                from: Some(2),
                to: 0
            },
            StartMove {
                card: c,
                space: Space::Input,
                from: Some(4),
                to: 2
            },
        ]
    );
    doc.transact("Renumber io", |tx| apply_renumber(tx, &plan))
        .unwrap();
    assert!(renumber_plan(doc.project(), "").is_empty());
    doc.undo().unwrap();
    assert_eq!(renumber_plan(doc.project(), "").moves.len(), 2);
}

#[test]
fn renumber_lists_cards_it_cannot_size() {
    let mut doc = Document::default();
    let (a, b) = doc
        .transact("Cards", |tx| {
            let a = add_card(tx, DeviceTag::parse("-K1")?, "", typed("DI16"), "", Some(1))?;
            let b = add_card(tx, DeviceTag::parse("-K2")?, "", typed("DI8"), "", Some(2))?;
            tx.set_property(a, CHANNELS, Some(Value::from("DI0")))?;
            Ok((a, b))
        })
        .unwrap()
        .0;
    // -K1 can't be sized, so it stays put and -K2 packs from byte 0.
    let plan = renumber_plan(doc.project(), "");
    assert_eq!(plan.skipped, [a]);
    assert_eq!(
        plan.moves,
        [StartMove {
            card: b,
            space: Space::Input,
            from: Some(2),
            to: 0
        }]
    );
    assert!(!plan.is_empty());
}

#[test]
fn signal_types_from_library_functions() {
    let library = novo_symbols::Library::builtin().unwrap();
    let kind = |key: &str| signal_channel_type(&library.get(key).unwrap().function);
    assert_eq!(kind("iec/contacts/no"), Some(ChannelType::DigitalInput));
    assert_eq!(kind("iec/contacts/nc"), Some(ChannelType::DigitalInput));
    assert_eq!(
        signal_channel_type("coil.valve"),
        Some(ChannelType::DigitalOutput)
    );
    assert_eq!(
        signal_channel_type("signal.lamp"),
        Some(ChannelType::DigitalOutput)
    );
    assert_eq!(
        signal_channel_type("sensor.transmitter"),
        Some(ChannelType::AnalogInput)
    );
    assert_eq!(signal_channel_type("motor.three_phase"), None);
}

/// Every way a channel is placed gives it its own terminal: no two channels of one card share
/// one, on a mixed card, with one or two terminals per channel, and on a second card.
#[test]
fn no_two_channels_of_a_card_share_a_terminal() {
    let mut doc = Document::default();
    let (page, first, second) = doc
        .transact("Cards", |tx| {
            let page = tx.add_page("1")?;
            let first = add_card(
                tx,
                DeviceTag::parse("-A1")?,
                "Card",
                typed("DI4 DQ4 AI2 AQ2"),
                "",
                Some(1),
            )?;
            let second = add_card(
                tx,
                DeviceTag::parse("-A2")?,
                "Card",
                typed("DI4"),
                "",
                Some(2),
            )?;
            Ok((page, first, second))
        })
        .unwrap()
        .0;
    let pair = || vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 8.0, 0.0)];
    let mut x = 0.0;
    let mut place = |doc: &mut Document, card, kind, key: &str, pins: Vec<Pin>| {
        x += 20.0;
        doc.transact("Place", |tx| {
            place_channel(
                tx,
                &FromKey,
                card,
                kind,
                page,
                key,
                Placement::at(Point::new(x, 0.0)),
                pins,
            )
        })
        .unwrap()
        .0
    };
    let names = |doc: &Document, id| {
        let symbol = doc.project().symbol(id).unwrap();
        symbol
            .pins
            .iter()
            .map(|p| p.name.clone())
            .collect::<Vec<_>>()
    };
    let di = ChannelType::DigitalInput;
    let dq = ChannelType::DigitalOutput;
    let inputs: Vec<_> = (0..4)
        .map(|_| place(&mut doc, first, di, "iec/plc/digital_input", pin()))
        .collect();
    assert_eq!(names(&doc, inputs[0]), ["1"]);
    assert_eq!(names(&doc, inputs[3]), ["4"]);
    let output = place(&mut doc, first, dq, "iec/plc/digital_output", pin());
    assert_eq!(names(&doc, output), ["5"]);
    let analog = ChannelType::AnalogInput;
    let rtd = place(&mut doc, first, analog, "iec/plc/analog_input_pair", pair());
    assert_eq!(names(&doc, rtd), ["9.1", "9.2"]);
    let single = place(&mut doc, first, analog, "iec/plc/analog_input", pin());
    assert_eq!(names(&doc, single), ["10"]);
    let out = ChannelType::AnalogOutput;
    let aq = place(&mut doc, first, out, "iec/plc/analog_output", pin());
    assert_eq!(names(&doc, aq), ["11"]);
    // The second card counts from 1 again: the terminals are its own.
    let other = place(&mut doc, second, di, "iec/plc/digital_input", pin());
    assert_eq!(names(&doc, other), ["1"]);
    let index = PlcIndex::build(doc.project(), &FromKey);
    let shared = |i: &novo_plc::Issue| matches!(i, novo_plc::Issue::SharedTerminal { .. });
    assert!(!index.issues().iter().any(shared), "{:?}", index.issues());

    // A card's own terminal numbers are kept, and two channels on one of them are reported.
    let own = place(
        &mut doc,
        second,
        di,
        "iec/plc/digital_input",
        vec![Pin::new("1", 0.0, 0.0)],
    );
    assert_eq!(names(&doc, own), ["2"]);
    doc.transact("Same terminal", |tx| {
        tx.update::<novo_core::SymbolInstance>(own, |s| s.pins[0].name = "1".into())
    })
    .unwrap();
    let index = PlcIndex::build(doc.project(), &FromKey);
    let found = index.issues().iter().find(|i| shared(i)).expect("reported");
    assert_eq!(
        found.message(doc.project()),
        "DI 0, DI 1 are all on terminal 1 of -A2: delete the channel symbols and place them again"
    );
    assert!(!found.is_error());
}
