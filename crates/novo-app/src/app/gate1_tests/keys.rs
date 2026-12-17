//! Gate 1 window tests: keys.

use super::*;

#[test]
fn keys_go_to_a_focused_panel_button_not_the_canvas() {
    use novo_workflow::keymap::Focus;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert_eq!(d.app.key_focus(&ctx), Focus::Canvas, "nothing focused");

    // A click on the drawing focuses the canvas widget: still the canvas.
    let (_, rect) = d.app.wb.pointer.canvas_area.expect("the canvas was shown");
    let at = rect.center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(at), button(true)]);
    d.frame_with(vec![button(false)]);
    d.frame();
    assert!(
        ctx.memory(|m| m.focused()).is_some(),
        "the canvas took focus"
    );
    assert_eq!(d.app.key_focus(&ctx), Focus::Canvas);

    // A button over the window (another layer) with focus is a panel.
    let id = egui::Id::new("panel_button");
    for _ in 0..2 {
        let app = &mut d.app;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            app.show(ui);
            egui::Area::new(egui::Id::new("panel"))
                .fixed_pos(egui::pos2(10.0, 60.0))
                .show(ui.ctx(), |ui| ui.push_id(id, |ui| ui.button("Panel")))
                .inner
                .inner
                .request_focus();
        });
        output.textures_delta.clear();
    }
    assert_eq!(d.app.key_focus(&ctx), Focus::Panel);
}

#[test]
fn the_rail_switches_tools_and_keeps_the_keys_with_the_drawing() {
    use novo_editor::Tool;
    use novo_workflow::keymap::Focus;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.frame();
    let rail = d.app.wb.rail_rect.expect("the rail is shown");
    let (_, canvas) = d.app.wb.pointer.canvas_area.unwrap();
    assert!(
        rail.right() <= canvas.left() + 1.0,
        "{rail:?} beside {canvas:?}"
    );

    // Connect: one click starts wiring, and keys stay with the drawing.
    let at = d
        .app
        .learn_anchor("dock.connect")
        .expect("Connect has an anchor")
        .center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    d.frame();
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![button(false)]);
    d.frame();
    let tool = |d: &Drive| d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    // One click on Connect starts wiring, as the dock's button did.
    assert!(matches!(tool(&d), Tool::Wire(_)), "{:?}", tool(&d));
    assert!(crate::app::rail::open_flyout(&ctx).is_none());
    // A click on the tool in hand opens its flyout; Esc closes it.
    d.frame_with(vec![egui::Event::PointerMoved(at)]);
    d.frame();
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![button(false)]);
    d.frame();
    assert!(crate::app::rail::open_flyout(&ctx).is_some());
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(
        crate::app::rail::open_flyout(&ctx).is_none(),
        "Esc closes it"
    );
    assert_eq!(d.app.key_focus(&ctx), Focus::Canvas);
}

#[test]
fn shift_w_switches_the_wiring_mode_and_the_setting_keeps_it() {
    use novo_editor::tool::WiringMode;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let mode = |d: &mut Drive| d.app.canvas.schematic().unwrap().editor.wire_mode();
    assert_eq!(mode(&mut d), WiringMode::Corners, "Corners is the default");

    let shift = egui::Modifiers::SHIFT;
    d.key(egui::Key::W, shift);
    d.frame();
    assert_eq!(mode(&mut d), WiringMode::Lines);
    assert_eq!(d.app.settings().wiring_mode(), WiringMode::Lines);

    // A held key repeats; only the first press counts.
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::W,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: shift,
    }]);
    d.frame();
    assert_eq!(mode(&mut d), WiringMode::Lines, "a repeat does not flip it");
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::W,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: shift,
    }]);

    d.key(egui::Key::W, shift);
    d.frame();
    assert_eq!(mode(&mut d), WiringMode::Corners);

    // A new session starts in the saved mode.
    let mut settings = Settings::default();
    settings.set_wiring_mode(WiringMode::Lines);
    let mut again = NovoApp::with_settings(
        Box::new(StorageBackend::with_untitled_dir(dir.path().join("u2"))),
        Box::new(EditorCanvas::default()),
        settings,
    );
    let ctx2 = egui::Context::default();
    novo_theme::apply(&ctx2);
    let mut out = ctx2.run_ui(egui::RawInput::default(), |ui| again.show(ui));
    out.textures_delta.clear();
    assert_eq!(
        again.canvas.schematic().map(|v| v.editor.wire_mode()),
        Some(WiringMode::Lines)
    );
}

#[test]
fn a_held_place_key_opens_the_wheel_and_keys_pick_from_it() {
    use novo_editor::Tool;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.wb.keymap.shortcut_text("tool.place").is_some());
    // A refusal sets the editor's notice; the dock draws it (Error tint and
    // icon) without trouble, and the notice is what tells it apart.
    let view = d.app.canvas.schematic().unwrap();
    assert!(!view.editor.begin_place("no/such/symbol", None));
    assert!(view.editor.notice().is_some());
    d.frame();
    let text = d.app.canvas.schematic().unwrap().status_text();
    assert!(text.is_some_and(|t| t.contains("No symbol")));

    let placing = |d: &mut Drive| {
        matches!(
            d.app.canvas.schematic().unwrap().editor.tool(),
            Tool::Place(_)
        )
    };

    // A tap is still the command surface, opened on the release.
    let place = egui::Key::I;
    frame_at(
        &mut d,
        10.0,
        vec![egui::Event::PointerMoved(egui::pos2(800.0, 450.0))],
    );
    frame_at(&mut d, 10.1, vec![key_event(place, true)]);
    assert!(d.app.wb.pointer.wheel.is_none() && !d.app.wb.field.is_open());
    frame_at(&mut d, 10.15, vec![key_event(place, false)]);
    assert!(d.app.wb.field.is_open(), "a tap opens the command surface");
    d.app.wb.field.close();
    frame_at(&mut d, 10.2, vec![]);

    // A hold opens the wheel at the pointer; Esc closes it.
    frame_at(&mut d, 20.0, vec![key_event(place, true)]);
    frame_at(&mut d, 20.1, vec![]);
    assert!(d.app.wb.pointer.wheel.is_none(), "not yet");
    frame_at(&mut d, 20.3, vec![]);
    assert!(d.app.wb.pointer.wheel.is_some(), "held past 250 ms");
    frame_at(&mut d, 20.4, vec![key_event(place, false)]);
    assert!(
        d.app.wb.pointer.wheel.is_some(),
        "letting go over no item leaves it up"
    );
    frame_at(&mut d, 20.5, vec![key_event(egui::Key::Escape, true)]);
    assert!(d.app.wb.pointer.wheel.is_none());
    assert!(!placing(&mut d));

    // Keys 3 (Relay) then 1 (its first item) pick a coil, which follows
    // the pointer as in the place mode.
    d.app.run_command(&ctx, "tool.place_wheel", None);
    frame_at(&mut d, 30.0, vec![]);
    assert!(d.app.wb.pointer.wheel.is_some());
    frame_at(&mut d, 30.1, vec![key_event(egui::Key::Num3, true)]);
    frame_at(&mut d, 30.2, vec![key_event(egui::Key::Backspace, true)]);
    frame_at(&mut d, 30.3, vec![key_event(egui::Key::Num3, true)]);
    frame_at(&mut d, 30.4, vec![key_event(egui::Key::Num1, true)]);
    assert!(d.app.wb.pointer.wheel.is_none(), "picking closes the wheel");
    let tool = d.app.canvas.schematic().unwrap().editor.tool().clone();
    match tool {
        Tool::Place(p) => assert_eq!(p.symbol, "iec/coils/relay"),
        other => panic!("expected the coil to be in hand, got {other:?}"),
    }

    // Key 5 is Points: its first item is the potential feed, and every
    // item of every wedge exists in the library.
    d.app.run_command(&ctx, "tool.place_wheel", None);
    frame_at(&mut d, 40.0, vec![]);
    frame_at(&mut d, 40.1, vec![key_event(egui::Key::Num5, true)]);
    frame_at(&mut d, 40.2, vec![key_event(egui::Key::Num1, true)]);
    assert!(d.app.wb.pointer.wheel.is_none());
    match d.app.canvas.schematic().unwrap().editor.tool().clone() {
        Tool::Place(p) => assert_eq!(p.symbol, "iec/connectivity/potential_feed"),
        other => panic!("expected the feed in hand, got {other:?}"),
    }
    d.app.run_command(&ctx, "tool.place_wheel", None);
    frame_at(&mut d, 50.0, vec![]);
    for wedge in 0..5 {
        let items = d.app.wheel_items(wedge);
        assert!(!items.is_empty(), "wedge {wedge} has items");
    }
    assert_eq!(d.app.wheel_items(4).len(), 5, "Points has all five items");
}

#[test]
fn the_wheel_and_the_place_menu_are_never_open_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let place = egui::Key::I;
    frame_at(
        &mut d,
        10.0,
        vec![egui::Event::PointerMoved(egui::pos2(800.0, 450.0))],
    );
    // Hold the place key until the wheel is up.
    frame_at(&mut d, 10.1, vec![key_event(place, true)]);
    frame_at(&mut d, 10.4, vec![]);
    assert!(d.app.wb.pointer.wheel.is_some(), "the wheel is up");
    // Windows delivers a held key's repeats as fresh presses, and the key may
    // drop out for a frame: none of that opens the place menu.
    frame_at(&mut d, 10.5, vec![key_event(place, false)]);
    frame_at(&mut d, 10.6, vec![key_event(place, true)]);
    frame_at(&mut d, 10.7, vec![key_event(place, false)]);
    frame_at(&mut d, 10.8, vec![key_event(place, true)]);
    frame_at(&mut d, 11.2, vec![key_event(place, false)]);
    assert!(
        !d.app.wb.field.is_place_open() || d.app.wb.pointer.wheel.is_none(),
        "never both"
    );
    // Reopen the wheel, then ask for the menu every other way.
    d.app.wb.pointer.wheel = None;
    d.app.run_command(&ctx, "tool.place_wheel", None);
    frame_at(&mut d, 20.0, vec![]);
    assert!(d.app.wb.pointer.wheel.is_some());
    d.app.run_command(&ctx, "tool.place", None);
    d.app.rail_click(&ctx, "tool.place");
    assert!(
        !d.app.wb.field.is_place_open(),
        "commands wait for the wheel"
    );
    d.app
        .wb
        .field
        .open(novo_workflow::palette::Mode::Place, None);
    frame_at(&mut d, 20.1, vec![]);
    assert!(
        d.app.wb.pointer.wheel.is_some() && !d.app.wb.field.is_place_open(),
        "an open menu is closed while the wheel is up"
    );
    // Opening the wheel from a tap-opened menu closes the menu.
    d.app.wb.pointer.wheel = None;
    d.app.run_command(&ctx, "tool.place", None);
    assert!(d.app.wb.field.is_place_open());
    d.app.run_command(&ctx, "tool.place_wheel", None);
    frame_at(&mut d, 21.0, vec![]);
    assert!(d.app.wb.pointer.wheel.is_some() && !d.app.wb.field.is_place_open());
}

#[test]
fn a_refusal_in_the_dock_and_the_place_key_come_from_the_keymap() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.wb.keymap.shortcut_text("tool.place").is_some());
    // A refusal sets the editor's notice; the dock draws it (Error tint and
    // icon) without trouble, and the notice is what tells it apart.
    let view = d.app.canvas.schematic().unwrap();
    assert!(!view.editor.begin_place("no/such/symbol", None));
    assert!(view.editor.notice().is_some());
    d.frame();
    let text = d.app.canvas.schematic().unwrap().status_text();
    assert!(text.is_some_and(|t| t.contains("No symbol")));
}

#[test]
fn a_held_place_key_with_repeats_opens_only_the_wheel() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let place = egui::Key::I;
    let repeat = egui::Event::Key {
        key: place,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: egui::Modifiers::NONE,
    };
    frame_at(
        &mut d,
        10.0,
        vec![egui::Event::PointerMoved(egui::pos2(800.0, 450.0))],
    );
    frame_at(&mut d, 10.1, vec![key_event(place, true)]);
    frame_at(
        &mut d,
        10.2,
        vec![repeat.clone(), egui::Event::Text("i".into())],
    );
    frame_at(
        &mut d,
        10.3,
        vec![repeat.clone(), egui::Event::Text("i".into())],
    );
    frame_at(&mut d, 10.4, vec![repeat, egui::Event::Text("i".into())]);
    assert!(
        d.app.wb.pointer.wheel.is_some(),
        "repeats do not delay the wheel"
    );
    frame_at(&mut d, 10.5, vec![key_event(place, false)]);
    assert!(d.app.wb.pointer.wheel.is_some());
    assert!(
        !d.app.wb.field.is_open(),
        "the part search does not open under the wheel"
    );
}

/// The place key as Windows can deliver it: a held key's repeats arriving as
/// fresh presses (repeat flag false), a stray release between them, and slow
/// frames. A tap must open only the part search, a hold only the wheel.
#[test]
fn q_tap_opens_only_the_search_and_q_hold_only_the_wheel_under_odd_repeats() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let q = egui::Key::Q;
    let both = |d: &Drive| d.app.wb.pointer.wheel.is_some() && d.app.wb.field.is_open();
    frame_at(
        &mut d,
        10.0,
        vec![egui::Event::PointerMoved(egui::pos2(800.0, 450.0))],
    );

    // Tap on a slow frame: press and release land in one frame.
    frame_at(&mut d, 11.0, vec![key_event(q, true), key_event(q, false)]);
    frame_at(&mut d, 11.6, vec![]);
    assert!(d.app.wb.field.is_open() && d.app.wb.pointer.wheel.is_none());
    d.app.wb.field.close();

    // Hold with every repeat delivered as a fresh press, a stray release and
    // press pair after the wheel is up, and a slow frame in between.
    frame_at(&mut d, 20.0, vec![key_event(q, true)]);
    frame_at(&mut d, 20.5, vec![key_event(q, true)]);
    assert!(d.app.wb.pointer.wheel.is_some(), "held past 250 ms");
    assert!(!d.app.wb.field.is_open());
    assert!(
        d.app.wb.pointer.place_hold.is_none(),
        "a press in the frame that opens the wheel does not arm a second decision"
    );
    frame_at(&mut d, 20.55, vec![key_event(q, false), key_event(q, true)]);
    frame_at(&mut d, 20.6, vec![key_event(q, true)]);
    frame_at(&mut d, 20.65, vec![key_event(q, true)]);
    assert!(!both(&d) && d.app.wb.pointer.wheel.is_some());
    frame_at(&mut d, 21.0, vec![key_event(q, false)]);
    assert!(
        !d.app.wb.field.is_open(),
        "the part search does not open under the wheel"
    );
    assert!(d.app.wb.pointer.place_hold.is_none());

    // Fresh-press repeats while the hold is still undecided do not restart
    // it or turn it into a tap.
    d.app.wb.pointer.wheel = None;
    frame_at(&mut d, 21.1, vec![key_event(egui::Key::Escape, true)]);
    frame_at(&mut d, 21.2, vec![]);
    frame_at(&mut d, 21.4, vec![]);
    frame_at(&mut d, 22.0, vec![key_event(q, true)]);
    frame_at(&mut d, 22.1, vec![key_event(q, true)]);
    frame_at(&mut d, 22.2, vec![key_event(q, true)]);
    frame_at(&mut d, 22.3, vec![]);
    assert!(d.app.wb.pointer.wheel.is_some(), "not delayed by repeats");
    frame_at(&mut d, 22.4, vec![key_event(q, false)]);
    assert!(!d.app.wb.field.is_open());

    // The key works again afterwards.
    d.app.wb.pointer.wheel = None;
    frame_at(&mut d, 22.7, vec![key_event(egui::Key::Escape, true)]);
    frame_at(&mut d, 22.8, vec![]);
    frame_at(&mut d, 23.0, vec![]);
    frame_at(&mut d, 30.0, vec![key_event(q, true)]);
    frame_at(&mut d, 30.1, vec![key_event(q, false)]);
    assert!(d.app.wb.field.is_open() && d.app.wb.pointer.wheel.is_none());
}

#[test]
fn a_q_tap_while_the_wheel_is_still_up_does_not_open_the_search() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let q = egui::Key::Q;
    frame_at(
        &mut d,
        10.0,
        vec![egui::Event::PointerMoved(egui::pos2(800.0, 450.0))],
    );
    frame_at(&mut d, 11.0, vec![key_event(q, true)]);
    frame_at(&mut d, 11.5, vec![]);
    frame_at(&mut d, 11.6, vec![key_event(q, false)]);
    frame_at(&mut d, 11.8, vec![]);
    assert!(
        d.app.wb.pointer.wheel.is_some(),
        "the wheel stays up after a hold"
    );
    frame_at(&mut d, 12.0, vec![key_event(q, true)]);
    frame_at(&mut d, 12.05, vec![key_event(q, false)]);
    frame_at(&mut d, 12.1, vec![]);
    assert!(!d.app.wb.field.is_open(), "a tap opens no search");
    assert!(
        d.app.wb.pointer.wheel.is_some(),
        "the wheel stays until Esc"
    );
}

#[test]
fn tab_and_q_steer_a_wire_in_progress_from_the_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let a = d.place("mcb3", 80.0, 60.0);
    let b = d.place("mcb3", 160.0, 60.0);
    let wires = d.doc().project().wires().count();

    // Start on a pin of A, then hold the pointer over the middle of B.
    d.app.run_command(&ctx, "tool.connect", None);
    let start = d.pin(a, true);
    d.click(start);
    let page = d.page();
    let origin = d.doc().project().symbol(b).unwrap().placement.origin;
    let body = Point::new(origin.x + 4.0, origin.y + 4.0);
    {
        let app = &mut d.app;
        let view = app.canvas.schematic().expect("the editor canvas");
        let doc = app.backend.document_mut().expect("a project");
        view.editor.hover(doc, page, body, TOL);
    }
    assert!(d.app.canvas.schematic_ref().unwrap().editor.is_wiring());

    // The keymap hands Q and Tab to the wire while it is in progress.
    d.key(egui::Key::Tab, egui::Modifiers::NONE);
    assert!(
        matches!(
            d.app.canvas.schematic_ref().unwrap().editor.target(),
            Some(novo_editor::geometry::Target::Endpoint(
                novo_core::Endpoint::Pin { symbol, .. },
                _
            )) if symbol == b
        ),
        "Tab aims at a pin of the part under the pointer"
    );
    d.key(egui::Key::Q, egui::Modifiers::NONE);
    assert_eq!(d.doc().project().wires().count(), wires + 1);
    assert!(!d.app.wb.field.is_open(), "Q did not open the part search");
}
