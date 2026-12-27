//! Gate 1 window tests: selection.

use super::*;

#[test]
/// A real pointer click on a symbol (moved, press, release) selects it
/// through the whole window. Under Xvfb a single click was reported not to
/// select; this pins the path down without X.
fn a_click_on_a_symbol_selects_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.run(&d.ctx.clone(), Action::NewProject);
    d.frame();
    let q1 = d.place("mcb3", 80.0, 48.0);
    d.frame();
    let item = novo_canvas::model::item_id(AnyId::Symbol(q1));
    let sym = d.doc().project().symbol(q1).unwrap().placement.origin;
    let local = {
        let view = d.app.canvas.schematic().unwrap();
        view.canvas
            .viewport
            .world_to_screen(novo_canvas::Vec2::new(sym.x as f32, sym.y as f32))
    };
    // Where the canvas sits in the window: hover until the symbol lights.
    let mut at = None;
    'scan: for oy in 0..80 {
        for ox in [0.0f32, 248.0] {
            let p = egui::pos2(local.x + ox, local.y + oy as f32);
            d.frame_with(vec![egui::Event::PointerMoved(p)]);
            let hovered = d.app.canvas.schematic().unwrap().canvas.hovered();
            if hovered == Some(item) {
                at = Some(p);
                break 'scan;
            }
        }
    }
    let p = at.expect("the symbol can be hovered");
    let btn = |pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    d.frame_with(vec![btn(true)]);
    d.frame_with(vec![btn(false)]);
    d.frame();
    let sel = d
        .app
        .canvas
        .schematic()
        .unwrap()
        .canvas
        .selection
        .ids()
        .to_vec();
    assert_eq!(sel, vec![item]);
}

#[test]
fn the_inspector_edits_the_selected_device_in_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let inspector = || ctx.memory(|m| m.area_rect(super::super::panel::id("inspector")));
    let k = d.place("km3", 80.0, 96.0);
    d.editor_leave();
    d.app.canvas.schematic().unwrap().canvas.selection.clear();
    d.frame();
    d.frame();
    let layer = egui::LayerId::new(egui::Order::Middle, super::super::panel::id("inspector"));
    let shown = |ctx: &egui::Context| ctx.memory(|m| m.areas().visible_last_frame(&layer));
    assert!(!shown(&ctx), "nothing selected, no inspector");

    d.select(k);
    d.frame();
    assert!(shown(&ctx), "{:?}", inspector());
    // A row wider than the panel would make the window grow every frame.
    for _ in 0..20 {
        d.frame();
    }
    let width = inspector().expect("the inspector").width();
    assert!(width < 400.0, "the inspector stays its width: {width}");
    let device = novo_editor::edit::device_of(d.doc().project(), AnyId::Symbol(k)).unwrap();
    let before = d
        .doc()
        .project()
        .device(device)
        .unwrap()
        .description
        .clone();

    // Type into the description and press Enter.
    ctx.memory_mut(|m| m.request_focus(egui::Id::new("inspector_description")));
    d.frame();
    d.frame_with(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        egui::Event::Text("Pump contactor".into()),
    ]);
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    let now = d
        .doc()
        .project()
        .device(device)
        .unwrap()
        .description
        .clone();
    assert_eq!(now, "Pump contactor");

    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(
        d.doc().project().device(device).unwrap().description,
        before
    );
}

#[test]
fn a_double_click_on_a_device_puts_the_cursor_in_its_tag() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let coil = d.place("coil", 200.0, 144.0);
    d.frame();

    // The coil's body, on screen.
    let origin = d.doc().project().symbol(coil).unwrap().placement.origin;
    let view = d.app.canvas.schematic().unwrap();
    let at = view.canvas.viewport.world_to_screen(novo_canvas::Vec2::new(
        origin.x as f32 + 4.0,
        origin.y as f32 + 8.0,
    ));
    let rect = d.app.wb.pointer.canvas_area.unwrap().1;
    let pos = rect.min + egui::vec2(at.x, at.y);

    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame_at(&mut d, 50.0, vec![egui::Event::PointerMoved(pos)]);
    for (i, t) in [50.1, 50.15, 50.2, 50.25].into_iter().enumerate() {
        frame_at(&mut d, t, vec![button(i % 2 == 0)]);
    }
    frame_at(&mut d, 50.3, vec![]);
    frame_at(&mut d, 50.35, vec![]);
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(egui::Id::new("inspector_tag")),
        "the tag field has the cursor"
    );
}

#[test]
fn an_inspector_edit_is_kept_when_the_selection_clears() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let k = d.place("km3", 80.0, 96.0);
    d.editor_leave();
    d.select(k);
    d.frame();
    let device = novo_editor::edit::device_of(d.doc().project(), AnyId::Symbol(k)).unwrap();

    // Type into the description, then click away on empty canvas without
    // pressing Enter.
    ctx.memory_mut(|m| m.request_focus(egui::Id::new("inspector_description")));
    d.frame();
    d.frame_with(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        egui::Event::Text("Pump contactor".into()),
    ]);
    d.app.canvas.schematic().unwrap().canvas.selection.clear();
    d.frame();
    d.frame();
    assert_eq!(
        d.doc().project().device(device).unwrap().description,
        "Pump contactor",
        "the edit survives the selection clearing"
    );
}

#[test]
fn dragging_a_selection_box_reports_how_many_it_would_take() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.place("coil", 200.0, 144.0);
    let band = |d: &mut Drive| d.app.canvas.schematic().unwrap().band_count();
    assert_eq!(band(&mut d), None);

    // Press on empty canvas and drag across the coil.
    let (_, canvas) = d.app.wb.pointer.canvas_area.unwrap();
    let from = canvas.center() - egui::vec2(300.0, 200.0);
    let to = canvas.center() + egui::vec2(300.0, 200.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(from)]);
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![egui::Event::PointerMoved(to)]);
    d.frame_with(vec![egui::Event::PointerMoved(to)]);
    assert!(band(&mut d).is_some(), "a box is being dragged");
    d.frame_with(vec![egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    d.frame();
    assert_eq!(band(&mut d), None, "gone when released");
}

#[test]
fn ctrl_d_copies_the_selection_with_the_next_tag_and_selects_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let coil = d.place("coil", 80.0, 60.0);
    let first = d.tag_of(coil);
    d.select(coil);
    let symbols = |d: &Drive| d.doc().project().symbols().count();
    assert_eq!(symbols(&d), 1);

    d.key(egui::Key::D, egui::Modifiers::COMMAND);
    assert_eq!(symbols(&d), 2, "a copy");
    let copy = match d.app.selection().as_slice() {
        [AnyId::Symbol(s)] => *s,
        other => panic!("the copy is selected, got {other:?}"),
    };
    assert_ne!(copy, coil);
    let second = d.tag_of(copy);
    assert_ne!(second, first, "next free tag");
    let at = |d: &Drive, s: SymbolId| d.doc().project().symbol(s).unwrap().placement.origin;
    assert!(
        at(&d, copy).x > at(&d, coil).x,
        "to the right of the original"
    );

    // Repeating copies the copy, one step further.
    d.key(egui::Key::D, egui::Modifiers::COMMAND);
    assert_eq!(symbols(&d), 3);
    let third = match d.app.selection().as_slice() {
        [AnyId::Symbol(s)] => *s,
        other => panic!("{other:?}"),
    };
    assert!(at(&d, third).x > at(&d, copy).x);
    assert_ne!(d.tag_of(third), second);

    // One undo step per Ctrl+D.
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(symbols(&d), 2);
}

#[test]
fn switching_placed_symbols_follows_the_plan_in_one_undo_step() {
    use novo_core::{Pin, Point, SymbolRole};
    use novo_symbols::Pack;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.page();
    let (coil, _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("setup", |tx| {
            tx.place_symbol(
                page,
                "iec/contacts/no",
                novo_core::Placement::at(Point::new(40.0, 50.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                SymbolRole::Unassigned,
            )
        })
        .unwrap();
    let key = |d: &Drive| d.doc().project().symbol(coil).unwrap().symbol.0.clone();

    // Choosing NFPA alone leaves placed symbols as drawn; the plan lists them.
    d.app.set_standard(Pack::Nfpa);
    d.frame();
    assert_eq!(key(&d), "iec/contacts/no");
    let plan = novo_workflow::switch::plan(d.doc().project(), Pack::Nfpa);
    assert_eq!(plan.rekey.len(), 1);

    d.app.switch_placed_symbols();
    d.frame();
    assert_eq!(key(&d), "nfpa/contacts/no");
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(key(&d), "iec/contacts/no");
    assert_eq!(d.app.standard(), Pack::Nfpa, "undo takes the keys only");
}

#[test]
fn rename_from_the_command_field_puts_the_cursor_in_the_tag() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let k = d.place("km3", 80.0, 96.0);
    d.editor_leave();
    d.select(k);
    d.frame();
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    d.frame_held(
        egui::Modifiers::COMMAND,
        vec![key(egui::Key::K, egui::Modifiers::COMMAND)],
    );
    d.frame_held(
        egui::Modifiers::NONE,
        vec![egui::Event::Text("Rename".into())],
    );
    d.frame_held(
        egui::Modifiers::NONE,
        vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(
        ctx.memory(|m| m.focused()),
        Some(egui::Id::new("inspector_tag")),
        "the tag field has the cursor"
    );
}
