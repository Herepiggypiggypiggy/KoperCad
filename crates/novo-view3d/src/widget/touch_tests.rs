//! Fingers on the view. `show` only queues its paint callback, so with the
//! "installed" flag set its input handling runs without a GPU.

use super::*;
use egui::{Event, TouchPhase};

struct Harness {
    ctx: egui::Context,
    view: View3d,
    scene: Arc<Scene>,
    library: Arc<MeshLibrary>,
}

const SIZE: Vec2 = Vec2::new(800.0, 600.0);

impl Harness {
    fn new() -> Self {
        stats::INSTALLED.store(true, Ordering::Relaxed);
        let mut h = Harness {
            ctx: egui::Context::default(),
            view: View3d::new(9001),
            scene: Arc::new(Scene::new(crate::scene::PlateFrame {
                width: 600.0,
                height: 800.0,
            })),
            library: Arc::new(MeshLibrary::new()),
        };
        h.frame(Vec::new());
        h.frame(Vec::new());
        h
    }

    fn frame(&mut self, events: Vec<Event>) -> View3dOutput {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            events,
            ..Default::default()
        };
        let (view, scene, library) = (&mut self.view, &self.scene, &self.library);
        let mut out = None;
        let mut full = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    out = Some(view.show(
                        ui,
                        scene,
                        library,
                        &Look::default(),
                        ViewOptions::default(),
                    ));
                });
        });
        full.textures_delta.clear();
        out.expect("the view was shown")
    }
}

fn finger(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(id),
        phase,
        pos,
        force: None,
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

const A: Pos2 = Pos2::new(300.0, 300.0);
const B: Pos2 = Pos2::new(420.0, 340.0);

#[test]
fn a_finger_drag_turns_the_view_and_a_mouse_drag_boxes() {
    let mut h = Harness::new();
    let before = h.view.camera;
    h.frame(vec![Event::PointerMoved(A), button(A, true)]);
    h.frame(vec![Event::PointerMoved(B)]);
    let out = h.frame(vec![button(B, false)]);
    assert!(out.marquee.is_some(), "a mouse drag is a box select");
    assert_eq!(h.view.camera, before);

    h.frame(vec![
        finger(1, TouchPhase::Start, A),
        Event::PointerMoved(A),
        button(A, true),
    ]);
    h.frame(vec![finger(1, TouchPhase::Move, B), Event::PointerMoved(B)]);
    let out = h.frame(vec![
        finger(1, TouchPhase::End, B),
        button(B, false),
        Event::PointerGone,
    ]);
    assert!(out.marquee.is_none());
    assert_ne!(h.view.camera, before, "the view turned");
}

#[test]
fn a_second_finger_stops_the_turn() {
    let mut h = Harness::new();
    h.frame(vec![
        finger(1, TouchPhase::Start, A),
        Event::PointerMoved(A),
        button(A, true),
    ]);
    h.frame(vec![finger(2, TouchPhase::Start, B)]);
    let held = h.view.camera;
    // Only the pointer finger's events move the pointer; the gesture itself
    // is not moving here.
    h.frame(vec![Event::PointerMoved(B)]);
    let out = h.frame(vec![
        finger(1, TouchPhase::End, B),
        finger(2, TouchPhase::End, B),
        button(B, false),
        Event::PointerGone,
    ]);
    assert!(out.marquee.is_none() && out.clicked.is_none());
    assert_eq!(h.view.camera, held);
}

/// winit takes the pointer away in the same frame as the lift.
#[test]
fn a_finger_tap_is_a_click_and_a_lift_still_has_a_place() {
    let mut h = Harness::new();
    h.frame(vec![
        finger(1, TouchPhase::Start, A),
        Event::PointerMoved(A),
        button(A, true),
    ]);
    let out = h.frame(vec![
        finger(1, TouchPhase::End, A),
        button(A, false),
        Event::PointerGone,
    ]);
    assert!(out.clicked.is_some());
}

#[test]
fn a_part_dragged_by_finger_is_put_down_where_it_lifts() {
    use crate::scene::{Item, Pose, Shape};
    let mut h = Harness::new();
    let mut scene = Scene::new(crate::scene::PlateFrame {
        width: 1000.0,
        height: 1000.0,
    });
    let id = ItemId::new(ItemKind::Device, 1);
    let at = Vec3::new(500.0, 500.0, 0.0);
    scene.push(Item::new(id, Shape::Box, Pose::at(at), Vec3::splat(100.0)));
    h.scene = Arc::new(scene);
    h.view.drag_items = true;
    h.view.request_fit();
    h.frame(Vec::new());
    h.frame(Vec::new());
    let rect = Rect::from_min_size(Pos2::ZERO, SIZE);
    let from = h
        .view
        .project(rect, &h.scene, at + Vec3::new(0.0, 0.0, 50.0))
        .expect("on screen");
    let to = from + Vec2::new(80.0, 0.0);
    h.frame(vec![
        finger(1, TouchPhase::Start, from),
        Event::PointerMoved(from),
        button(from, true),
    ]);
    h.frame(vec![
        finger(1, TouchPhase::Move, to),
        Event::PointerMoved(to),
    ]);
    let out = h.frame(vec![
        finger(1, TouchPhase::End, to),
        button(to, false),
        Event::PointerGone,
    ]);
    let drag = out.item_drag.expect("the drop is reported");
    assert!(drag.done && drag.id == id, "{drag:?}");
}
