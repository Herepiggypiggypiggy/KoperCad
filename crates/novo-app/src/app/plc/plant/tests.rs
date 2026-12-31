use super::*;

#[test]
fn a_program_mistake_is_reported_and_nothing_starts() {
    let mut p = PlantRun {
        text: "PROGRAM Broken VAR x : BOOL; END_VAR x := ;".into(),
        ..PlantRun::default()
    };
    p.start();
    assert!(p.error.is_some());
    assert!(!p.running && p.sim.is_none());
}

#[test]
fn a_block_mistake_is_reported_with_its_line_and_your_own_blocks_run() {
    let mut p = PlantRun::default();
    p.pick(DemoKind::Custom);
    p.blocks = "lamp a address=%QX0.0\nlag b drive=%QX0.1 value=%IW64".into();
    p.start();
    let e = p.error.clone().unwrap();
    assert!(e.starts_with("Blocks not read, line 2"), "{e}");
    assert!(p.sim.is_none());
    p.blocks = "servo arm setpoint=%QW64 position=%IW64\nlamp a address=%QX0.0".into();
    p.start();
    assert!(p.running && p.error.is_none());
    assert_eq!(p.sim.as_ref().unwrap().demo.status()[0].1, "2");
}

#[test]
fn the_plc_cabinet_io_list_becomes_a_plant_with_buttons_lamps_and_a_list_of_gaps() {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.into_project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
    let mut p = PlantRun::default();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    p.use_io_rows(&rows, hints);
    assert_eq!(p.kind, DemoKind::Custom);
    assert!(p.error.is_none(), "{:?}", p.error);
    assert!(p.running, "the plant runs at once");
    let sim = p.sim.as_ref().unwrap();
    assert!(!sim.demo.operators().is_empty(), "inputs became buttons");
    assert!(p.blocks.contains("lamp "), "{}", p.blocks);
    // Analog channels and spares cannot be taken over, and the window says so.
    assert!(p.io_notes.iter().all(|n| !n.is_empty()));
    assert!(
        novo_examples::plant::demo::CoSim::with_demo(
            Box::new(novo_examples::plant::custom::Custom::parse(&p.blocks).unwrap()),
            &p.text
        )
        .is_ok()
    );
}

#[test]
fn a_project_without_channels_leaves_a_reason_and_keeps_the_plant() {
    let mut p = PlantRun::default();
    p.use_io_rows(&[], Vec::new());
    assert_eq!(p.kind, DemoKind::SortingConveyor);
    assert_eq!(p.io_notes.len(), 1);
}

#[test]
fn the_cabinets_stop_and_emergency_stop_ok_rest_true_from_the_drawing_and_start_rests_false() {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.into_project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
    let mut p = PlantRun::default();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    p.use_io_rows(&rows, hints);
    let rest = |name: &str| {
        p.io_rests
            .iter()
            .find(|r| r.signal == name)
            .unwrap_or_else(|| panic!("{name}: {:?}", p.io_rests))
    };
    let stop = rest("Stop");
    assert!(stop.closed && !stop.latching, "{stop:?}");
    assert!(
        matches!(&stop.source, novo_examples::plant::from_io::RestSource::Drawing(w) if w.contains("normally closed"))
    );
    let ok = rest("Emergency stop ok");
    assert!(ok.closed && ok.latching, "{ok:?}");
    assert!(
        matches!(&ok.source, novo_examples::plant::from_io::RestSource::Drawing(w) if w.contains("safety relay"))
    );
    let start = rest("Start");
    assert!(!start.closed, "{start:?}");
    // The plant itself starts with both TRUE, so a correct program can start.
    let sim = p.sim.as_ref().unwrap();
    assert!(sim.inputs().bool_at(&stop.address) && sim.inputs().bool_at(&ok.address));
    assert!(!sim.inputs().bool_at(&start.address));
}

#[test]
fn a_rest_state_set_in_the_list_rebuilds_the_plant_and_is_kept() {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.into_project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
    let mut p = PlantRun::default();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    p.use_io_rows(&rows, hints);
    let start = p
        .io_rests
        .iter()
        .find(|r| r.signal == "Start")
        .unwrap()
        .address
        .clone();
    p.io_user.insert(start.clone(), true);
    p.rebuild_from_io(false);
    let r = p.io_rests.iter().find(|r| r.address == start).unwrap();
    assert!(r.closed);
    assert_eq!(r.source, novo_examples::plant::from_io::RestSource::User);
    assert!(p.sim.as_ref().unwrap().inputs().bool_at(&start));
}

#[test]
fn every_contact_symbol_of_the_library_that_is_nc_or_no_gives_its_rest_state() {
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let mut seen = 0;
    for sym in library.iter() {
        let last = sym.id.rsplit('/').next().unwrap();
        let words: Vec<&str> = last.split('_').collect();
        let expect = if words.contains(&"nc") {
            Some(true)
        } else if words.contains(&"no") {
            Some(false)
        } else {
            None
        };
        if expect.is_some() {
            seen += 1;
        }
        assert_eq!(
            contact_rest(&sym.id),
            expect.or(if last.starts_with("emergency_stop") {
                Some(true)
            } else {
                None
            }),
            "{}",
            sym.id
        );
    }
    assert!(seen > 30, "{seen} contact symbols walked");
    // The ones the review named.
    for key in [
        "iec/contacts/nc",
        "iec/contacts/nc_delay_on",
        "iec/contacts/nc_delay_off",
    ] {
        assert_eq!(contact_rest(key), Some(true), "{key}");
    }
    for key in [
        "iec/contacts/no",
        "iec/contacts/no_delay_on",
        "iec/contacts/no_delay_off",
    ] {
        assert_eq!(contact_rest(key), Some(false), "{key}");
    }
    assert_eq!(contact_rest("iec/contacts/changeover"), None);
}

#[test]
fn a_rest_state_ticked_in_the_list_keeps_the_learners_program_and_the_list_shows_only_on_your_own_plant()
 {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.into_project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
    let mut p = PlantRun::default();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    p.use_io_rows(&rows, hints);
    assert!(p.io_list_visible());
    p.text = "(* the learner's own program *)\n".to_owned();
    let start = p
        .io_rests
        .iter()
        .find(|r| r.signal == "Start")
        .unwrap()
        .address
        .clone();
    p.io_user.insert(start, true);
    p.rebuild_from_io(false);
    assert_eq!(p.text, "(* the learner's own program *)\n");
    assert!(p.io_list_visible());
    // On another plant's tab the list is gone, and picking back does not bring the old list's plant with it.
    p.pick(DemoKind::SortingConveyor);
    assert!(!p.io_list_visible());
}

#[test]
fn each_plant_starts_on_its_own_program_and_picking_another_resets() {
    let mut p = PlantRun::default();
    p.start();
    assert!(p.running && p.error.is_none());
    let first = p.text.clone();
    p.pick(DemoKind::SlidingDoor);
    assert!(!p.running && p.sim.is_none());
    assert_ne!(p.text, first);
    p.start();
    assert!(p.running);
    p.sim.as_mut().unwrap().advance(0.5);
    assert!(p.sim.as_ref().unwrap().time_s() >= 0.5);
}

fn cabinet_rows() -> (novo_core::Project, Vec<novo_plc::IoRow>) {
    let mut doc = crate::backend::new_document("PLC cabinet").unwrap();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.into_project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(&project, library).io_rows(&project);
    (project, rows)
}

#[test]
fn leaving_your_own_plant_and_coming_back_keeps_the_learners_program_and_pressing_the_list_button_again_does_too()
 {
    let (project, rows) = cabinet_rows();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    let mut p = PlantRun::default();
    p.use_io_rows(&rows, hints);
    p.text = "(* mine *)\n".to_owned();
    p.pick(DemoKind::SortingConveyor);
    assert_ne!(p.text, "(* mine *)\n");
    p.pick(DemoKind::Custom);
    assert_eq!(p.text, "(* mine *)\n");
    // From another plant's tab, the list button brings the program along too.
    p.pick(DemoKind::SortingConveyor);
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    p.use_io_rows(&rows, hints);
    assert_eq!(p.text, "(* mine *)\n");
    assert_eq!(p.kind, DemoKind::Custom);
}

#[test]
fn a_block_added_by_hand_survives_a_rest_state_tick() {
    let (project, rows) = cabinet_rows();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    let mut p = PlantRun::default();
    p.use_io_rows(&rows, hints);
    let hand = "lag oven tau=60 in=%QW64 out=%IW64";
    p.blocks.push_str(hand);
    p.blocks.push('\n');
    let start = p
        .io_rests
        .iter()
        .find(|r| r.signal == "Start")
        .unwrap()
        .address
        .clone();
    p.io_user.insert(start, true);
    p.rebuild_from_io(false);
    assert!(p.blocks.contains(hand), "{}", p.blocks);
}

#[test]
fn the_no_cards_reason_is_shown_in_the_open_and_the_gap_list_only_on_your_own_plant() {
    let mut p = PlantRun {
        io_notes: vec!["The project has no PLC cards.".into()],
        ..PlantRun::default()
    };
    p.pick(DemoKind::SortingConveyor);
    // Picking another plant after a failed build clears the failure reason: it belongs to the button press.
    assert!(p.io_notes.is_empty());
}

#[test]
fn a_generated_line_changed_by_hand_replaces_its_generated_twin_and_the_plant_still_builds() {
    let (project, rows) = cabinet_rows();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    let mut p = PlantRun::default();
    p.use_io_rows(&rows, hints);
    let lamp = p
        .blocks
        .lines()
        .find(|l| l.starts_with("lamp"))
        .expect("a generated lamp")
        .to_owned();
    let renamed = lamp.replacen("lamp ", "lamp renamed_", 1);
    assert_ne!(renamed, lamp);
    p.blocks = p.blocks.replace(&lamp, &renamed);
    let start = p
        .io_rests
        .iter()
        .find(|r| r.signal == "Start")
        .unwrap()
        .address
        .clone();
    p.io_user.insert(start, true);
    p.rebuild_from_io(false);
    assert!(p.blocks.contains(&renamed), "{}", p.blocks);
    assert!(
        !p.blocks.lines().any(|l| l == lamp),
        "the generated twin is still there"
    );
    assert!(p.make_sim().is_ok(), "{:?}", p.make_sim().err());
    // The line of yours that stays is listed under its own heading, not as a channel that was left out.
    assert!(
        p.io_kept
            .iter()
            .any(|l| l == &lamp.replace("lamp ", "lamp renamed_")),
        "{:?}",
        p.io_kept
    );
    assert!(
        p.io_notes.iter().all(|n| !n.contains("renamed_")),
        "{:?}",
        p.io_notes
    );
}

#[test]
fn blocks_written_before_the_first_press_of_the_list_button_stay() {
    let (project, rows) = cabinet_rows();
    let hints = rows.iter().map(|r| drawn_rest(&project, r)).collect();
    let mut p = PlantRun::default();
    let hand = "servo hoist pos=%IW90 drive=%QW90";
    p.blocks.push_str(hand);
    p.blocks.push('\n');
    p.use_io_rows(&rows, hints);
    assert!(p.blocks.contains(hand), "{}", p.blocks);
}

#[test]
fn a_normally_closed_contact_of_a_safety_relay_reads_false_while_it_is_healthy_and_an_emergency_stop_stays_in()
 {
    assert!(relay_rest("iec/contacts/no").0);
    assert!(!relay_rest("iec/contacts/nc").0);
    assert!(!relay_rest("iec/contacts/nc_delay_on").0);
    assert!(relay_rest("iec/contacts/no_delay_on").0);
    assert!(
        relay_rest("iec/relays/coil").0,
        "the relay's own output is TRUE while healthy"
    );
    assert!(stays_in("iec/contacts/emergency_stop"));
    assert!(
        stays_in("iec/safety/emergency_stop_2ch") && stays_in("nfpa/safety/emergency_stop_2ch")
    );
    assert_eq!(contact_rest("iec/safety/emergency_stop_2ch"), Some(true));
    assert!(!stays_in("iec/contacts/nc"));
}

#[test]
fn a_selector_a_key_switch_and_a_pull_cord_stay_where_they_are_put() {
    use super::rest::stays_in;
    for key in [
        "iec/selector_no",
        "iec/keyswitch_nc",
        "iec/pullcord_nc",
        "iec/emergency_stop_nc",
    ] {
        assert!(stays_in(key), "{key}");
    }
    assert!(!stays_in("iec/pushbutton_no"));
}

#[test]
fn run_plant_after_stop_goes_on_with_the_plant_that_was_started_with_the_plc_and_builds_anew_after_an_edit()
 {
    let mut p = PlantRun::default();
    p.start_with_plc();
    p.running = false;
    assert!(p.resumes(), "Stop then Run must not rebuild the plant");
    p.text.push_str("\n(* edited *)");
    assert!(!p.resumes());
}
