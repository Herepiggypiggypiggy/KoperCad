//! PC2-142: a press held on a symbol in the live view dragged and rewired it.

use eframe::egui;
use novo_core::{Point, SymbolId};

use crate::app::gate1_tests::Drive;

fn origin(d: &Drive, s: SymbolId) -> Point {
    d.doc().project().symbol(s).unwrap().placement.origin
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Presses at `from`, drags to `to` and lets go; says whether a selection box was out on the way.
fn drag(d: &mut Drive, from: egui::Pos2, to: egui::Pos2) -> bool {
    d.frame_with(vec![egui::Event::PointerMoved(from)]);
    d.frame_with(vec![button(from, true)]);
    d.frame_with(vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
    d.frame_with(vec![egui::Event::PointerMoved(to)]);
    let boxed = d.app.canvas.schematic().unwrap().band_count().is_some();
    d.frame_with(vec![button(to, false)]);
    d.frame();
    boxed
}

/// Where the sheet point `p` (mm) is on the screen.
fn screen(d: &mut Drive, p: Point) -> egui::Pos2 {
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("the canvas was shown");
    let view = d.app.canvas.schematic().expect("the editor canvas");
    let at = view
        .canvas
        .viewport
        .world_to_screen(novo_canvas::Vec2::new(p.x as f32, p.y as f32));
    canvas.min + egui::vec2(at.x, at.y)
}

#[test]
fn a_drag_in_the_live_view_moves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let fixture = dir.path().join("travel-brake-wind.novo");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../qa/fixtures/travel-brake-wind.novo"),
        &fixture,
    )
    .unwrap();
    d.app.open_path(&fixture);
    for _ in 0..5 {
        d.frame();
    }
    let (push, page) = d
        .doc()
        .project()
        .symbols()
        .find(|s| s.symbol.0.contains("pushbutton"))
        .map(|s| (s.id, s.page))
        .expect("a push button");
    d.app.current_page = Some(page);
    for _ in 0..3 {
        d.frame();
    }
    let at = origin(&d, push);
    // The actuator side of the symbol: its body, away from the pins.
    let grab = Point::new(at.x - 4.0, at.y + 8.0);
    // Centre it, so that no dock covers it.
    d.app.canvas.schematic().unwrap().canvas.viewport.center =
        novo_canvas::Vec2::new(at.x as f32, at.y as f32);
    d.app.wb.live.on = true;
    for _ in 0..3 {
        d.frame();
    }
    let wires = |d: &Drive| d.doc().project().wires().count();
    let before = wires(&d);

    let from = screen(&mut d, grab);
    drag(&mut d, from, from + egui::vec2(-260.0, 110.0));
    assert_eq!(origin(&d, push), at, "live: the button stays");
    assert_eq!(wires(&d), before, "live: nothing is rewired");

    // The selection box on empty sheet still works.
    let empty = screen(&mut d, Point::new(at.x - 60.0, at.y + 30.0));
    assert!(drag(&mut d, empty, empty + egui::vec2(60.0, 40.0)));
    d.app.wb.live.on = false;
    for _ in 0..3 {
        d.frame();
    }
    d.app.canvas.schematic().unwrap().select_ids(&[]);
    d.frame();
    let from = screen(&mut d, grab);
    drag(&mut d, from, from + egui::vec2(-260.0, 110.0));
    assert_ne!(origin(&d, push), at, "not live: the same drag moves it");
}

#[test]
fn a_drag_from_a_pin_in_the_live_view_still_draws_a_wire() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let fixture = dir.path().join("travel-brake-wind.novo");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../qa/fixtures/travel-brake-wind.novo"),
        &fixture,
    )
    .unwrap();
    d.app.open_path(&fixture);
    for _ in 0..5 {
        d.frame();
    }
    let (push, page) = d
        .doc()
        .project()
        .symbols()
        .find(|s| s.symbol.0.contains("pushbutton"))
        .map(|s| (s.id, s.page))
        .expect("a push button");
    d.app.current_page = Some(page);
    for _ in 0..3 {
        d.frame();
    }
    let at = origin(&d, push);
    d.app.canvas.schematic().unwrap().canvas.viewport.center =
        novo_canvas::Vec2::new(at.x as f32, at.y as f32);
    // Cut the wire on the button's first pin, as a fault lesson does, then work the drawing.
    let pin = novo_core::Endpoint::pin(push, 0);
    let (wire, other) = d
        .doc()
        .project()
        .wires()
        .find_map(|w| {
            if w.from == pin {
                Some((w.id, w.to))
            } else if w.to == pin {
                Some((w.id, w.from))
            } else {
                None
            }
        })
        .expect("a wire on the pin");
    d.app
        .backend
        .document_mut()
        .expect("a project is open")
        .transact("Cut", |tx| tx.remove(wire))
        .unwrap();
    d.app.wb.live.on = true;
    for _ in 0..3 {
        d.frame();
    }
    let before = d.doc().project().wires().count();
    let from = d.doc().project().endpoint_position(pin).unwrap();
    let to = d.doc().project().endpoint_position(other).unwrap();
    let (from, to) = (screen(&mut d, from), screen(&mut d, to));
    // Let go over empty sheet, as a slip on a button would: nothing is drawn.
    let empty_end = from + egui::vec2(-90.0, -60.0);
    drag(&mut d, from, empty_end);
    assert_eq!(d.doc().project().wires().count(), before, "no stray wire");
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    d.frame();
    drag(&mut d, from, to);
    assert_eq!(d.doc().project().wires().count(), before + 1, "repaired");
    assert_eq!(origin(&d, push), at, "the button stays");
}
