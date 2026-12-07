//! The 3D workspace's toolbar and commands: layers, wires and the door.

use eframe::egui;
use novo_core::{CableCore, DeviceTag, PotentialKind, Wire, WireId};
use novo_view3d::build::DOOR_HINGE;
use novo_view3d::{ItemKind, Scene};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::test_support::drive_with_cabinet;
use crate::app::workspace::Workspace;

fn scene(d: &Drive) -> &Scene {
    &d.app.view3d.built.as_ref().expect("a scene").2
}

fn has(scene: &Scene, kind: ItemKind) -> bool {
    scene.items.iter().any(|i| i.id.kind == kind)
}

/// The wires drawn in the scene, as project wire ids.
fn wire_ids(d: &Drive) -> Vec<WireId> {
    scene(d)
        .wires
        .iter()
        .map(|w| WireId::from(w.id.raw))
        .collect()
}

/// One frame with `key` pressed, as the app sees a keystroke.
fn press(d: &mut Drive, key: egui::Key, modifiers: egui::Modifiers) {
    d.frame_with(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }]);
}

/// One frame at egui time `time` seconds.
fn frame_at(d: &mut Drive, time: f64) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 900.0),
        )),
        time: Some(time),
        ..Default::default()
    };
    let app = &mut d.app;
    let mut output = d.ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
}

/// World-space bounding box of an item's local box.
fn world_bounds(item: &novo_view3d::scene::Item) -> (glam::Vec3, glam::Vec3) {
    let m = item.pose.matrix();
    let (hx, hy, sz) = (item.size.x / 2.0, item.size.y / 2.0, item.size.z);
    let mut lo = glam::Vec3::splat(f32::MAX);
    let mut hi = glam::Vec3::splat(f32::MIN);
    for x in [-hx, hx] {
        for y in [-hy, hy] {
            for z in [0.0, sz] {
                let p = m.transform_point3(glam::Vec3::new(x, y, z));
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    (lo, hi)
}

/// K1 of the starter: its device id and one of its symbols.
fn k1(d: &Drive) -> (novo_core::DeviceId, novo_core::SymbolId) {
    let project = d.app.backend.document().unwrap().project();
    let device = project.devices_by_tag(&DeviceTag::parse("=A1+CAB-K1").unwrap())[0];
    let symbol = project
        .symbols()
        .find(|s| s.device() == Some(device))
        .expect("K1 is drawn")
        .id;
    (device, symbol)
}

/// Opens the drawing on the device's main symbol, selected.
fn draw_selected(d: &mut Drive, device: novo_core::DeviceId) {
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.schematic", None);
    let place = d.app.device_main(device).expect("K1 is drawn");
    d.app.jump(place, false);
    for _ in 0..4 {
        d.frame();
    }
}

mod camera_view;
mod door_layers;
mod heat_sim_build;
mod keys_lessons;
mod selection_show;
mod wires;
