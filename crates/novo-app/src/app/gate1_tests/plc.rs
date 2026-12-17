//! Gate 1 window tests: plc.

use super::*;

#[test]
fn plc_commands_add_a_card_send_a_signal_and_renumber() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let last = |d: &Drive| d.app.messages().last().map(|m| m.text.clone()).unwrap();

    // No card yet: to plc explains instead of failing.
    let sensor = d.place("pbnc", 40.0, 40.0);
    d.select(sensor);
    d.app.run_command(&ctx, "plc.to_plc", None);
    assert!(last(&d).contains("free DI channel"), "{}", last(&d));
    let depth = d.doc().undo_depth();

    // A bare `add card` opens the layout dialog; a layout adds one card.
    d.app.run_command(&ctx, "plc.add_card", None);
    assert!(d.app.wb.plc.card.is_some());
    d.app.wb.plc.card = None;
    d.app.run_command(&ctx, "plc.add_card", Some("DI16 DQ8"));
    assert!(last(&d).starts_with("Added card"), "{}", last(&d));
    // A PLC card is an automation device (-A), not a relay (-K): same letter as an imported I/O list.
    assert!(last(&d).contains("-A1"), "{}", last(&d));
    assert_eq!(d.doc().undo_depth(), depth + 1);
    assert_eq!(novo_plc::cards(d.doc().project()).len(), 1);

    // To PLC draws a channel and wires it, in one undo step.
    let wires = d.doc().project().wires().count();
    let depth = d.doc().undo_depth();
    d.select(sensor);
    d.app.run_command(&ctx, "plc.to_plc", None);
    assert!(last(&d).starts_with("Sent to"), "{}", last(&d));
    assert_eq!(d.doc().project().wires().count(), wires + 1);
    assert_eq!(d.doc().undo_depth(), depth + 1);

    // Renumber on an ordered project opens no preview and adds no step.
    let depth = d.doc().undo_depth();
    d.app.run_command(&ctx, "plc.renumber_io", None);
    assert!(last(&d).contains("already in order"), "{}", last(&d));
    assert!(d.app.wb.plc.renumber.is_none());
    assert_eq!(d.doc().undo_depth(), depth);

    // A gap opens the preview; Esc leaves the project alone, Enter applies.
    let card = novo_plc::cards(d.doc().project())[0].device;
    let doc = d.app.backend.document_mut().unwrap();
    let (_, changes) = doc
        .transact("Gap", |tx| {
            tx.set_property(card, "plc.start.i", Some(novo_core::Value::Int(8)))
        })
        .unwrap();
    d.app.changed_outside_canvas(&changes);
    let depth = d.doc().undo_depth();
    d.app.run_command(&ctx, "plc.renumber_io", None);
    assert!(d.app.wb.plc.renumber.is_some(), "the preview is waiting");
    d.frame();
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(d.app.wb.plc.renumber.is_none());
    assert_eq!(d.doc().undo_depth(), depth, "Esc changed nothing");
    d.app.run_command(&ctx, "plc.renumber_io", None);
    d.frame();
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    assert!(last(&d).starts_with("Renumbered"), "{}", last(&d));
    assert_eq!(d.doc().undo_depth(), depth + 1);
}

#[test]
fn plc_tags_leave_as_files_and_the_programmers_edits_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let last = |d: &Drive| d.app.messages().last().map(|m| m.text.clone()).unwrap();

    // A project with no card says what to do instead of writing an empty file.
    d.app
        .export_plc_to(novo_plc::link::LinkFormat::Csv, dir.path(), "Plant");
    assert!(last(&d).contains("no PLC cards"), "{}", last(&d));

    d.app.run_command(&ctx, "plc.add_card", Some("DI4 DQ4"));
    let sensor = d.place("pbnc", 40.0, 40.0);
    d.select(sensor);
    d.app.run_command(&ctx, "plc.to_plc", None);
    let written = d
        .app
        .export_plc_to(novo_plc::link::LinkFormat::PlcOpen, dir.path(), "Plant");
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].file_name().unwrap(), "Plant PLC.xml");
    let xml = std::fs::read_to_string(&written[0]).unwrap();
    assert!(xml.contains("address=\"%IX0.0\""), "{xml}");
    // The export toast names the file and offers to open the folder.
    let toast = d
        .app
        .messages()
        .iter()
        .rev()
        .find(|m| m.text.starts_with("Exported"))
        .expect("an export toast");
    assert_eq!(
        toast.file.as_deref(),
        Some(written[0].as_path()),
        "{toast:?}"
    );

    // The programmer rewords the comment and renames the tag; the preview
    // lists it, Esc leaves the project alone, Enter applies one undo step.
    let csv = d
        .app
        .export_plc_to(novo_plc::link::LinkFormat::Csv, dir.path(), "Plant");
    let text = std::fs::read_to_string(&csv[0]).unwrap();
    let row = text.lines().nth(1).unwrap().to_owned();
    let mut fields: Vec<String> = row.split(';').map(str::to_owned).collect();
    fields[6] = "ESTOP_OK".into();
    fields[8] = "Emergency stop healthy".into();
    let edited = dir.path().join("edited.csv");
    std::fs::write(&edited, text.replace(&row, &fields.join(";"))).unwrap();
    assert!(d.app.plc_import_tags_from(&edited));
    let plan = &d.app.wb.plc.import.as_ref().unwrap().1;
    assert_eq!(plan.updates.len(), 1, "{plan:?}");
    d.frame();
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(d.app.wb.plc.import.is_none());
    let depth = d.doc().undo_depth();
    assert!(d.app.plc_import_tags_from(&edited));
    d.frame();
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    assert!(
        last(&d).starts_with("Imported PLC tags: 1 channel"),
        "{}",
        last(&d)
    );
    assert_eq!(d.doc().undo_depth(), depth + 1);
    let again = d
        .app
        .export_plc_to(novo_plc::link::LinkFormat::Csv, dir.path(), "Plant");
    assert!(
        std::fs::read_to_string(&again[0])
            .unwrap()
            .contains("ESTOP_OK;BOOL;Emergency stop healthy")
    );
}

#[test]
fn to_plc_with_a_card_tag_or_a_station_name_picks_that_card() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let last = |d: &Drive| d.app.messages().last().map(|m| m.text.clone()).unwrap();
    d.app.run_command(&ctx, "plc.add_card", Some("DI4"));
    d.app.run_command(&ctx, "plc.add_card", Some("DI4"));
    let cards = novo_plc::cards(d.doc().project());
    assert_eq!(cards.len(), 2);
    let second = d
        .doc()
        .project()
        .device(cards[1].device)
        .unwrap()
        .tag
        .to_string();

    // Without an argument the first card with a free channel takes it.
    let sensor = d.place("pbnc", 40.0, 40.0);
    d.select(sensor);
    d.app.run_command(&ctx, "plc.to_plc", None);
    let first = d
        .doc()
        .project()
        .device(cards[0].device)
        .unwrap()
        .tag
        .to_string();
    assert!(
        last(&d).starts_with(&format!("Sent to {first}")),
        "{}",
        last(&d)
    );

    // A card tag as the argument picks that card, in one undo step.
    let sensor = d.place("pbnc", 40.0, 80.0);
    d.select(sensor);
    let depth = d.doc().undo_depth();
    d.app.run_command(&ctx, "plc.to_plc", Some(&second));
    assert!(
        last(&d).starts_with(&format!("Sent to {second}")),
        "{}",
        last(&d)
    );
    assert_eq!(d.doc().undo_depth(), depth + 1);

    // A card or station that does not exist (or has no free channel) says so and changes nothing.
    let sensor = d.place("pbnc", 40.0, 120.0);
    d.select(sensor);
    let depth = d.doc().undo_depth();
    d.app.run_command(&ctx, "plc.to_plc", Some("-A99"));
    assert!(
        last(&d).contains("No card or station `-A99`"),
        "{}",
        last(&d)
    );
    assert_eq!(d.doc().undo_depth(), depth);
}

#[test]
fn add_card_takes_a_station_and_a_slot_in_the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let last = |d: &Drive| d.app.messages().last().map(|m| m.text.clone()).unwrap();
    d.app.run_command(&ctx, "plc.add_card", Some("DI16 DQ8"));
    d.app
        .run_command(&ctx, "plc.add_card", Some("DI8 @RIO1 #2"));
    assert!(last(&d).starts_with("Added card"), "{}", last(&d));
    let cards = novo_plc::cards(d.doc().project());
    assert_eq!(cards.len(), 2);
    let remote = cards
        .iter()
        .find(|c| c.station == "RIO1")
        .expect("a card in RIO1");
    assert_eq!(remote.slot, Some(2));
    // A new station counts its own bytes from zero, not after the other station's card.
    assert_eq!(remote.start[0].unwrap_or(0), 0);
    // A slot that is not a number is refused and nothing is added.
    d.app
        .run_command(&ctx, "plc.add_card", Some("DI8 @RIO1 #x"));
    assert_eq!(novo_plc::cards(d.doc().project()).len(), 2);
}
