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

/// The text boxes of a window, top one first.
fn boxes_in(d: &mut Drive, window: &str) -> Vec<egui::Rect> {
    let area = d
        .ctx
        .memory(|m| m.area_rect(egui::Id::new(Some(window))))
        .expect("the window is shown");
    d.ctx.enable_accesskit();
    let mut update = None;
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            ..Default::default()
        };
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        update = out.platform_output.accesskit_update.or(update);
    }
    let mut boxes: Vec<egui::Rect> = update
        .expect("accesskit")
        .nodes
        .iter()
        .filter(|(_, n)| {
            use egui::accesskit::Role;
            matches!(n.role(), Role::TextInput | Role::MultilineTextInput)
        })
        .filter_map(|(_, n)| n.bounds())
        .map(|r| {
            egui::Rect::from_min_max(
                egui::pos2(r.x0 as f32, r.y0 as f32),
                egui::pos2(r.x1 as f32, r.y1 as f32),
            )
        })
        .filter(|r| area.contains(r.center()))
        .collect();
    boxes.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    boxes
}

/// The window is drawn after the drawing, which had already cleared the selection (PW-C-094).
#[test]
fn properties_of_the_selection_keeps_the_value_when_the_drawing_is_clicked() {
    let (_dir, mut d) = on_a_motor();
    let id = d.app.wb.inspector.device.expect("a device");
    d.app.open_selection_sheet();
    settle(&mut d);
    let open = boxes_in(&mut d, "Properties of the selection");
    // The filter, the tag, then the description.
    let description = open[2];
    click(&mut d, description.center());
    d.frame_sized(SIZE, vec![egui::Event::Text("Feed pump".into())]);
    settle(&mut d);
    click(&mut d, EMPTY_SHEET);
    let device = d.doc().project().device(id).expect("the device");
    assert!(
        format!("{device:?}").contains("Feed pump"),
        "the value was thrown away: {device:?}"
    );
}

/// The window's close button: a value being typed is an unsaved change like any other.
#[test]
fn the_close_button_takes_the_value_in_first() {
    let (_dir, mut d) = on_a_motor();
    let id = d.app.wb.inspector.device.expect("a device");
    let rect = rect_of(&d, egui::Id::new("inspector_description"));
    click(&mut d, rect.center());
    d.frame_sized(SIZE, vec![egui::Event::Text("Feed pump".into())]);
    settle(&mut d);
    let frame = |d: &mut Drive, close: bool| {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            ..Default::default()
        };
        if close {
            let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            root.events.push(egui::ViewportEvent::Close);
        }
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| {
            app.answer_the_close_button(ui.ctx());
            app.show(ui);
        });
        out.textures_delta.clear();
        out.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .clone()
    };
    assert!(frame(&mut d, true).contains(&egui::ViewportCommand::CancelClose));
    let device = d.doc().project().device(id).expect("the device");
    assert!(format!("{device:?}").contains("Feed pump"));
    assert!(frame(&mut d, false).contains(&egui::ViewportCommand::Close));
}

#[test]
fn a_command_key_waits_until_the_box_is_left() {
    let (_dir, mut d) = on_a_motor();
    let rect = rect_of(&d, egui::Id::new("inspector_description"));
    click(&mut d, rect.center());
    d.frame_sized(SIZE, vec![egui::Event::Text("Feed pump".into())]);
    settle(&mut d);
    let save = egui::Event::Key {
        key: egui::Key::S,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    let mut raw = egui::RawInput {
        events: vec![save.clone()],
        ..Default::default()
    };
    d.app.shape_input(&d.ctx.clone(), &mut raw);
    assert!(raw.events.is_empty(), "held: {:?}", raw.events);
    let mut raw = egui::RawInput::default();
    d.app.shape_input(&d.ctx.clone(), &mut raw);
    assert_eq!(raw.events, vec![save]);
}

/// Every place where a box hears that it was left, which is where a typed value is taken or
/// lost: the file, how many, and how the value is taken.
///
/// All of them are covered by one rule, `hold_what_would_take_the_box_away`: whatever would
/// take a box away (a press outside it, a command key, the close button) waits until the box
/// has been drawn once more. So a box that takes its value when it is left cannot lose it.
/// A new box adds itself here, and says which of the two it is.
const BOXES: &[(&str, usize, Takes)] = {
    use Takes::{OnAButton as B, OnLeaving as L};
    &[
        ("app/assembly_doc/mod.rs", 1, L),
        ("app/cabinet/busbar_card.rs", 1, L),
        ("app/cabinet/door.rs", 1, L),
        ("app/cabinet/panel.rs", 2, L),
        ("app/cabinet/rails.rs", 3, L),
        ("app/cabinet/routes.rs", 7, L),
        ("app/cabinet/rules_panel.rs", 2, L),
        ("app/cable/controls.rs", 1, L),
        ("app/cable/cores.rs", 1, L),
        ("app/calculations/energy.rs", 1, L),
        ("app/centre/mod.rs", 1, B),
        ("app/commissioning/mod.rs", 1, B),
        ("app/controller/card.rs", 2, L),
        ("app/custom_device/mod.rs", 1, B),
        ("app/design_review/mod.rs", 1, B),
        ("app/drawers.rs", 1, B),
        ("app/electrical.rs", 1, L),
        ("app/electrical_plant.rs", 3, L),
        ("app/eplan/import.rs", 1, L),
        ("app/eplan/parts.rs", 1, L),
        ("app/floor_plan/mod.rs", 1, L),
        ("app/inspector.rs", 2, L),
        ("app/languages/drawings.rs", 1, L),
        ("app/languages/mod.rs", 1, L),
        ("app/learn/suite/space_pages.rs", 1, B),
        ("app/macros/actions.rs", 1, B),
        ("app/macros/browser.rs", 1, B),
        ("app/numbering/mod.rs", 2, L),
        ("app/outline/mod.rs", 2, L),
        ("app/potentials.rs", 1, L),
        ("app/project_settings.rs", 1, L),
        ("app/protection/mod.rs", 1, L),
        ("app/revisions.rs", 2, B),
        ("app/shapes.rs", 1, L),
        ("app/sizing.rs", 1, L),
        ("app/terminal_edit.rs", 1, B),
        ("app/title_block.rs", 1, L),
        ("app/variants/mod.rs", 2, L),
        ("app/view3d/nudge.rs", 1, L),
        ("app/wire/panel.rs", 3, L),
    ]
};

#[derive(Clone, Copy)]
enum Takes {
    /// When the box is left (Tab, Enter, a click elsewhere).
    OnLeaving,
    /// By a button or Enter; the text stays in the box until then.
    OnAButton,
}

fn boxes_found(dir: &std::path::Path, root: &std::path::Path, found: &mut Vec<(String, usize)>) {
    for entry in std::fs::read_dir(dir).expect("the source folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            boxes_found(&path, root, found);
            continue;
        }
        let name = path.strip_prefix(root).expect("inside").to_string_lossy();
        let name = name.replace('\\', "/");
        if !name.ends_with(".rs") || name.contains("test") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file");
        let count = text.matches(concat!("lost_focus", "()")).count();
        if count > 0 {
            found.push((name, count));
        }
    }
}

#[test]
fn every_box_that_takes_a_value_is_listed() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    boxes_found(&root, &root, &mut found);
    found.sort();
    let listed: Vec<(String, usize)> = BOXES.iter().map(|b| (b.0.to_owned(), b.1)).collect();
    assert_eq!(found, listed, "add the new box to BOXES");
    let _ = BOXES.iter().map(|b| b.2 as u8).count();
}
