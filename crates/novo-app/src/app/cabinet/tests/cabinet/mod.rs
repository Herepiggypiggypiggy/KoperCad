//! The Cabinet canvas: plate, place all as one undo step.

use eframe::egui;
use novo_core::{CabinetPlacement, DeviceTag, Project, Rail, Value};

use crate::actions::Action;
use crate::app::cabinet::Ask;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

pub(in crate::app) fn add_cabinet(d: &mut Drive) {
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Cabinet", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            for tag in ["=A1+CAB1-K1", "=A1+CAB1-K2", "=A1+CAB1-Q1"] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(device, part)?;
            }
            Ok(())
        })
        .unwrap();
}

fn layout_of(d: &Drive, cab: novo_core::StructureId) -> Option<novo_layout::state::CabinetLayout> {
    novo_layout::model::load(project(d), cab)
}

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

/// Cabinet with one placed, selected device and the plate on screen.
fn selected_on_plate(d: &mut Drive) -> (novo_core::StructureId, u64) {
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let device = novo_layout::model::candidates(project(d), cab)[0].id;
    let l = layout_of(d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    d.frame();
    d.app.cabinet_ask(Ask::Select(device), Some(cab), None, &[]);
    d.frame();
    (cab, device)
}

fn press(d: &mut Drive, key: egui::Key) {
    d.frame_with(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
}

/// Starts the lesson `id` and skips to the step `step`.
pub(in crate::app) fn lesson_at(d: &mut Drive, dir: &std::path::Path, id: &str, step: &str) {
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.join("learn.json"));
    d.app.start_lesson(id);
    d.frame();
    while d
        .app
        .learn
        .run
        .as_ref()
        .and_then(|r| r.step())
        .is_some_and(|s| s.id != step)
    {
        assert!(d.app.learn.run.as_mut().unwrap().skip());
    }
}

pub(in crate::app) fn step_done(d: &mut Drive, step: &str) -> bool {
    d.frame();
    d.app.learn.run.as_ref().unwrap().is_done(step)
}

/// The cooling tower report: a contactor, a motor and a push button with no
/// location in their tags, in the project's only cabinet, which has a door.
fn cabinet_with_motor_and_button(d: &mut Drive) -> novo_core::StructureId {
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            for tag in ["-K1", "-M1", "-S1"] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(device, part)?;
            }
            novo_layout::model::set_plate(
                tx,
                cab,
                novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                },
            )?;
            novo_layout::model::set_enclosure(
                tx,
                cab,
                &novo_layout::enclosure::Enclosure {
                    width: 650.0,
                    height: 850.0,
                    depth: 300.0,
                    plate_setback: 20.0,
                    door: Some(novo_layout::enclosure::Door::default()),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            Ok(cab)
        })
        .unwrap()
        .0
}

fn device_named(d: &Drive, code: &str) -> u64 {
    project(d)
        .all::<novo_core::Device>()
        .find(|dev| dev.tag.device_code() == Some(code))
        .unwrap()
        .id
        .raw()
}

/// Where the QA fixture of the cabinet sites scenarios lives.
fn sites_fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/cabinet-sites.novo")
}

/// A cooling tower style cabinet: contactor, 4 kW drive, push button and
/// lamp not placed yet; a motor already (wrongly) on the plate.
fn build_sites_fixture(doc: &mut novo_core::Document) {
    doc.transact("Cabinet sites", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
        let part = tx.add_part("ACME", "C1")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
        tx.set_property(part, "depth_mm", Some(Value::Float(70.0)))?;
        let mut ids = Vec::new();
        for tag in ["-K1", "-T1", "-S1", "-H1", "-M1"] {
            let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            if tag != "-T1" {
                tx.assign_part(device, part)?;
            } else {
                tx.set_property(device, "power_kw", Some(Value::Float(4.0)))?;
            }
            ids.push(device);
        }
        novo_layout::model::set_plate(
            tx,
            cab,
            novo_core::MountingPlate {
                width: 750.0,
                height: 950.0,
                margin: 10.0,
            },
        )?;
        novo_layout::model::set_enclosure(
            tx,
            cab,
            &novo_layout::enclosure::Enclosure {
                width: 800.0,
                height: 1000.0,
                depth: 300.0,
                plate_setback: 20.0,
                door: Some(novo_layout::enclosure::Door::default()),
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        // The motor was put on the plate by hand, before it was a field device.
        let motor = ids[4];
        tx.place_device(motor, cab, novo_core::Point::new(660.0, 30.0), false, None)?;
        Ok(())
    })
    .unwrap();
}

/// Where the QA fixtures of the plate follow scenario live.
fn plate_follow_fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures")
        .join(name)
}

/// A cabinet with devices and no mounting plate, and one with a 600 x 800
/// plate that has two full width rails and a full height duct.
fn build_plate_follow_fixture(doc: &mut novo_core::Document, with_plate: bool) {
    doc.transact("Plate follow", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
        let part = tx.add_part("ACME", "C1")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
        for tag in ["-K1", "-K2", "-Q1"] {
            let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            tx.assign_part(device, part)?;
        }
        if with_plate {
            novo_layout::model::set_plate(
                tx,
                cab,
                novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                },
            )?;
            for (x, y, length, vertical, kind, width, height) in [
                (
                    10.0,
                    300.0,
                    580.0,
                    false,
                    novo_core::RailKind::DinRail,
                    0.0,
                    0.0,
                ),
                (
                    10.0,
                    550.0,
                    580.0,
                    false,
                    novo_core::RailKind::DinRail,
                    0.0,
                    0.0,
                ),
                (
                    300.0,
                    10.0,
                    780.0,
                    true,
                    novo_core::RailKind::Duct,
                    25.0,
                    60.0,
                ),
            ] {
                tx.execute(novo_core::Command::AddRail {
                    structure: cab,
                    x,
                    y,
                    length,
                    kind,
                    vertical,
                    width,
                    height,
                })?;
            }
        }
        Ok(())
    })
    .unwrap();
}

fn overflow_fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/cabinet-overflow.novo")
}

/// A cabinet whose 800 x 1000 mm inside cannot hold its 40 devices of
/// 200 x 200 mm on any plate: Place all offers a new cabinet, not a plate.
fn build_overflow_fixture(doc: &mut novo_core::Document) {
    doc.transact("Cabinet overflow", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
        let part = tx.add_part("ACME", "BIG")?;
        tx.set_property(part, "width_mm", Some(Value::Float(200.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(200.0)))?;
        for n in 1..=40 {
            let device = tx.add_device(DeviceTag::parse(&format!("-K{n}")).unwrap(), "")?;
            tx.assign_part(device, part)?;
        }
        novo_layout::model::set_plate(
            tx,
            cab,
            novo_core::MountingPlate {
                width: 750.0,
                height: 950.0,
                margin: 10.0,
            },
        )?;
        novo_layout::model::set_enclosure(
            tx,
            cab,
            &novo_layout::enclosure::Enclosure {
                width: 800.0,
                height: 1000.0,
                depth: 300.0,
                plate_setback: 20.0,
                door: Some(novo_layout::enclosure::Door::default()),
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        Ok(())
    })
    .unwrap();
}

mod exports;
mod fixtures;
mod inspector;
mod lessons;
mod place_all;
mod plate_edit;
mod table;
mod workspace_heat;
