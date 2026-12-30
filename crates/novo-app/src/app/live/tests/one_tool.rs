//! Walk row B7-56: with the meter open the wire tool was lit, but every click went to the meter.

use crate::app::gate1_tests::Drive;
use eframe::egui;
use novo_editor::Tool;

fn started() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::OpenStarterExample);
    d.frame();
    d.app.toggle_live();
    for _ in 0..3 {
        d.frame_with(Vec::new());
    }
    (dir, d)
}

fn tool(d: &Drive) -> Tool {
    d.app.canvas.schematic_ref().unwrap().editor.tool().clone()
}

fn click(d: &mut Drive, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(pos)]);
    d.frame_with(Vec::new());
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![button(false)]);
    d.frame_with(Vec::new());
}

/// Where the first pin of a device with a tag stands on screen.
fn a_pin(d: &Drive) -> egui::Pos2 {
    let page = d.app.current_page.expect("a page is open");
    let project = d.app.backend.document().unwrap().project();
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("a canvas");
    let view = d.app.canvas.schematic_ref().unwrap();
    project
        .symbols()
        .filter(|s| s.page == page && s.device().is_some())
        .filter_map(|s| s.pin_position(0))
        .map(|p| {
            let at = view
                .canvas
                .viewport
                .world_to_screen(novo_canvas::vec2(p.x as f32, p.y as f32));
            canvas.min + egui::vec2(at.x, at.y)
        })
        .find(|p| canvas.shrink(60.0).contains(*p))
        .expect("a pin on screen")
}

#[test]
fn taking_the_wire_tool_closes_the_meter_and_says_so() {
    let (_dir, mut d) = started();
    let ctx = d.ctx.clone();
    d.app.wb.live.measure.on = true;
    d.app.wb.live.why_mode = true;
    d.frame_with(Vec::new());
    assert!(d.app.wb.live.measure.on, "nothing is in hand yet");
    d.app.run_command(&ctx, "tool.connect", None);
    d.frame_with(Vec::new());
    assert!(matches!(tool(&d), Tool::Wire(_)));
    assert!(!d.app.wb.live.measure.on && !d.app.wb.live.why_mode);
    assert!(d.app.wb.live.on, "the live view stays on");
    assert!(d.app.tool_hint().text.starts_with("Measure closed"));
    // The click starts a wire now.
    let pin = a_pin(&d);
    click(&mut d, pin);
    assert!(
        matches!(tool(&d), Tool::Wire(w) if w.start.is_some()),
        "{:?}",
        tool(&d)
    );
}

#[test]
fn asking_why_puts_the_wire_tool_away() {
    let (_dir, mut d) = started();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "tool.connect", None);
    d.frame_with(Vec::new());
    d.app.ask_why();
    d.frame_with(Vec::new());
    assert!(matches!(tool(&d), Tool::Select), "{:?}", tool(&d));
    assert!(d.app.wb.live.why_mode);
}

#[test]
fn a_reading_leaves_no_wire_tool_in_hand_and_the_meter_open() {
    let (_dir, mut d) = started();
    d.app.wb.live.measure.on = true;
    let pin = a_pin(&d);
    for _ in 0..2 {
        click(&mut d, pin);
        assert!(matches!(tool(&d), Tool::Select), "{:?}", tool(&d));
        assert!(d.app.wb.live.measure.on);
    }
}

/// Right after a click on the Measure button the pointer is still on the Live card. The editor
/// reads W only with the pointer on the drawing, so the key did nothing there.
#[test]
fn the_wire_key_works_with_the_pointer_beside_the_drawing() {
    let (_dir, mut d) = started();
    d.app.wb.live.measure.on = true;
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("a canvas");
    let beside = egui::pos2(canvas.center().x, canvas.min.y - 12.0);
    assert!(!canvas.contains(beside));
    d.frame_with(vec![egui::Event::PointerMoved(beside)]);
    d.frame_with(Vec::new());
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::W,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    d.frame_with(Vec::new());
    assert!(matches!(tool(&d), Tool::Wire(_)), "{:?}", tool(&d));
    assert!(!d.app.wb.live.measure.on);
}

#[test]
fn the_texts_of_the_drawing_keep_off_the_leads() {
    let (_dir, mut d) = started();
    d.frame_with(Vec::new());
    let badges = |d: &Drive| d.app.canvas.schematic_ref().unwrap().canvas.badges.len();
    let before = badges(&d);
    d.app.wb.live.measure.on = true;
    let pin = a_pin(&d);
    click(&mut d, pin);
    assert_eq!(badges(&d), before + 1);
}
