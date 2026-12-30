//! A value typed in Check > Electrical inputs is kept however the box is left: a click in
//! another box, Tab, Enter, a button or closing the window (CHW-89). These tests drive the
//! whole app. The same for the other boxes of the program that once lost what was typed.

use eframe::egui;
use novo_checks::protection::earth_fault::{EARTH_ELECTRODE_OHM, IT_FIRST_FAULT_MA};
use novo_core::Value;

use super::gate1_tests::Drive;
use crate::actions::Action;

const SIZE: egui::Vec2 = egui::vec2(1600.0, 900.0);

fn open() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.app.toggle_electrical();
    settle(&mut d);
    (dir, d)
}

fn settle(d: &mut Drive) {
    for _ in 0..40 {
        d.frame_sized(SIZE, vec![]);
    }
}

fn click(d: &mut Drive, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(SIZE, vec![egui::Event::PointerMoved(pos)]);
    d.frame_sized(SIZE, vec![button(true)]);
    d.frame_sized(SIZE, vec![button(false)]);
    settle(d);
}

fn key(d: &mut Drive, key: egui::Key) {
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(SIZE, vec![event(true)]);
    d.frame_sized(SIZE, vec![event(false)]);
    settle(d);
}

/// The box of the plant section with this property key, scrolled into view.
fn box_of(d: &mut Drive, anchor: &'static str, key: &'static str) -> egui::Rect {
    d.app.wb.engineering.electrical.as_mut().unwrap().reveal = Some(anchor);
    settle(d);
    d.ctx.read_response(egui::Id::new(key)).expect(key).rect
}

fn saved(d: &Drive, key: &str) -> Option<String> {
    let doc = d.app.backend.document().unwrap();
    match doc.project().info().properties.get(key) {
        Some(Value::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

const RA: (&str, &str) = ("electrical.earth_electrode_ohm", EARTH_ELECTRODE_OHM);
const IT: (&str, &str) = ("electrical.it_first_fault_ma", IT_FIRST_FAULT_MA);

fn type_in(d: &mut Drive, field: (&'static str, &'static str), text: &str) {
    let rect = box_of(d, field.0, field.1);
    click(d, rect.center());
    d.frame_sized(SIZE, vec![egui::Event::Text(text.into())]);
    settle(d);
}

#[test]
fn a_click_in_a_later_box_keeps_the_typed_value() {
    let (_dir, mut d) = open();
    type_in(&mut d, RA, "1000");
    let next = d.ctx.read_response(egui::Id::new(IT.1)).unwrap().rect;
    click(&mut d, next.center());
    assert_eq!(saved(&d, RA.1).as_deref(), Some("1000"));
}

#[test]
fn a_click_in_an_earlier_box_keeps_the_typed_value() {
    let (_dir, mut d) = open();
    type_in(&mut d, IT, "30");
    let earlier = d.ctx.read_response(egui::Id::new(RA.1)).unwrap().rect;
    click(&mut d, earlier.center());
    assert_eq!(saved(&d, IT.1).as_deref(), Some("30"));
}

#[test]
fn tab_and_enter_keep_the_typed_value() {
    let (_dir, mut d) = open();
    type_in(&mut d, RA, "1000");
    key(&mut d, egui::Key::Tab);
    assert_eq!(saved(&d, RA.1).as_deref(), Some("1000"), "Tab");
    type_in(&mut d, IT, "30");
    key(&mut d, egui::Key::Enter);
    assert_eq!(saved(&d, IT.1).as_deref(), Some("30"), "Enter");
}

#[test]
fn a_button_pressed_straight_after_typing_keeps_the_value() {
    let (_dir, mut d) = open();
    type_in(&mut d, RA, "1000");
    let dropdown = d.app.learn_anchor_rect("electrical.earthing");
    click(&mut d, dropdown.center());
    assert_eq!(saved(&d, RA.1).as_deref(), Some("1000"));
}

#[test]
fn closing_the_window_straight_after_typing_keeps_the_value() {
    let (_dir, mut d) = open();
    type_in(&mut d, RA, "1000");
    let window = d
        .ctx
        .memory(|m| m.area_rect(egui::Id::new(Some("Electrical inputs"))))
        .expect("the window is shown");
    click(&mut d, window.right_top() + egui::vec2(-20.0, 18.0));
    for _ in 0..2 {
        if d.app.wb.engineering.electrical.is_some() {
            key(&mut d, egui::Key::Escape);
        }
    }
    assert!(d.app.wb.engineering.electrical.is_none(), "closed");
    assert_eq!(saved(&d, RA.1).as_deref(), Some("1000"));
}

/// The Inspector on the first motor of the shipped example.
fn on_a_motor() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_example();
    settle(&mut d);
    let motor = {
        let project = d.app.backend.document().unwrap().project();
        project
            .devices()
            .find(|d| d.tag.to_string().contains("-M"))
            .expect("the example has a motor")
            .id
    };
    let place = d.app.device_main(motor).expect("the motor is drawn");
    d.app.jump(place, true);
    settle(&mut d);
    (dir, d)
}

/// The motor the Inspector shows: the one whose symbol is selected.
fn shown(d: &Drive) -> novo_core::Device {
    let project = d.app.backend.document().unwrap().project();
    let id = d
        .app
        .wb
        .inspector
        .device
        .expect("the Inspector shows a device");
    project.device(id).expect("the device").clone()
}

fn rect_of(d: &Drive, id: egui::Id) -> egui::Rect {
    d.ctx.read_response(id).expect("the box").rect
}

#[test]
fn a_calculation_input_of_the_inspector_is_kept_when_the_next_box_is_clicked() {
    let (_dir, mut d) = on_a_motor();
    let first = egui::Id::new(("inspector_input", "power_factor"));
    let next = egui::Id::new(("inspector_input", "load_profile"));
    let before = shown(&d).properties.get("power_factor").cloned();
    let rect = rect_of(&d, first);
    click(&mut d, rect.center());
    d.frame_sized(SIZE, vec![egui::Event::Text("0.5".into())]);
    settle(&mut d);
    let rect = rect_of(&d, next);
    click(&mut d, rect.center());
    assert_ne!(shown(&d).properties.get("power_factor").cloned(), before);
}

#[test]
fn a_tag_is_kept_when_the_description_box_is_clicked() {
    let (_dir, mut d) = on_a_motor();
    let tag = egui::Id::new("inspector_tag");
    let description = egui::Id::new("inspector_description");
    let before = shown(&d).tag.to_string();
    let rect = rect_of(&d, tag);
    click(&mut d, rect.center());
    key(&mut d, egui::Key::End);
    d.frame_sized(SIZE, vec![egui::Event::Text("7".into())]);
    settle(&mut d);
    let rect = rect_of(&d, description);
    click(&mut d, rect.center());
    assert_ne!(shown(&d).tag.to_string(), before);
}

/// A spot on the empty part of the sheet, right of the drawing and left of the Inspector.
const EMPTY_SHEET: egui::Pos2 = egui::pos2(1000.0, 450.0);

#[test]
fn a_description_is_kept_when_the_drawing_is_clicked() {
    let (_dir, mut d) = on_a_motor();
    let id = d.app.wb.inspector.device.expect("a device");
    let rect = rect_of(&d, egui::Id::new("inspector_description"));
    click(&mut d, rect.center());
    d.frame_sized(SIZE, vec![egui::Event::Text("Feed pump".into())]);
    settle(&mut d);
    click(&mut d, EMPTY_SHEET);
    let project = d.app.backend.document().unwrap().project();
    let device = project.device(id).expect("the device");
    assert!(
        format!("{device:?}").contains("Feed pump"),
        "the description was thrown away: {device:?}"
    );
}

/// A click on the drawing takes the selection away as the button goes down: the wire panel was
/// gone before its box heard it had been left, and the typed value with it.
#[test]
fn a_wire_section_is_kept_when_the_drawing_is_clicked() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_example();
    settle(&mut d);
    let wire = d.doc().project().wires().next().expect("a wire").id;
    let view = d.app.canvas.schematic().expect("editor");
    view.canvas.selection.apply(
        [novo_canvas::model::item_id(novo_core::AnyId::Wire(wire))],
        novo_canvas::SelectOp::Replace,
    );
    settle(&mut d);
    let rect = rect_of(&d, egui::Id::new("wire_section"));
    click(&mut d, rect.center());
    d.frame_sized(
        SIZE,
        vec![egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    d.frame_sized(SIZE, vec![egui::Event::Text("6".into())]);
    settle(&mut d);
    click(&mut d, EMPTY_SHEET);
    let section = d.doc().project().wire(wire).unwrap().cross_section_mm2;
    assert_eq!(section, Some(6.0));
}

/// Every widget of one frame: its id, its label and where it is.
fn widgets(d: &mut Drive) -> Vec<(u64, String, egui::Rect)> {
    let mut update = None;
    for _ in 0..30 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            ..Default::default()
        };
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        update = out.platform_output.accesskit_update.or(update);
    }
    update
        .expect("accesskit")
        .nodes
        .iter()
        .filter_map(|(id, n)| {
            let r = n.bounds()?;
            let rect = egui::Rect::from_min_max(
                egui::pos2(r.x0 as f32, r.y0 as f32),
                egui::pos2(r.x1 as f32, r.y1 as f32),
            );
            Some((id.0, n.label().unwrap_or("").to_owned(), rect))
        })
        .collect()
}

/// Wheels the window until the button starting with `label` is in view, and presses it.
fn press(d: &mut Drive, label: &str) {
    let find = |d: &mut Drive| {
        widgets(d)
            .into_iter()
            .find(|w| w.1.starts_with(label))
            .unwrap_or_else(|| panic!("no {label}"))
    };
    let mut at = find(d).2;
    for _ in 0..8 {
        if (100.0..SIZE.y - 150.0).contains(&at.center().y) {
            break;
        }
        let pointer = egui::pos2(at.center().x, SIZE.y / 2.0);
        d.frame_sized(SIZE, vec![egui::Event::PointerMoved(pointer)]);
        d.frame_sized(
            SIZE,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, SIZE.y / 2.0 - at.center().y),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            }],
        );
        at = find(d).2;
    }
    click(d, at.center());
}

/// The list was rebuilt from what was stored on every key, which ate the comma.
#[test]
fn the_pre_test_start_list_can_be_typed_with_commas() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenEstopMachineExample);
    d.ctx.enable_accesskit();
    settle(&mut d);
    let function = novo_checks::safety::functions(d.doc().project())[0]
        .name
        .clone();
    d.app.toggle_safety();
    press(&mut d, "Validation plan");
    let id = egui::Id::new(("safety_pretest_start", &function));
    let rect = rect_of(&d, id);
    click(&mut d, rect.center());
    let mut typed = String::new();
    for c in "S1, S2".chars() {
        typed.push(c);
        d.frame_sized(SIZE, vec![egui::Event::Text(c.to_string())]);
        settle(&mut d);
        let shown = widgets(&mut d);
        assert!(shown.iter().any(|w| w.0 == id.value()), "the box stays");
    }
    let state = egui::TextEdit::load_state(&d.ctx, id).expect("the box was typed in");
    let caret = state.cursor.char_range().expect("a caret").primary.index;
    assert_eq!(
        caret,
        egui::text::CharIndex(typed.len()),
        "nothing typed was taken out again"
    );
}
