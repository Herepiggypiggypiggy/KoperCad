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
