//! Helpers shared by the app tests of several areas, so a test never has to
//! import another area's test file (lane 6 of the restructure).

use novo_core::{DeviceTag, MountingPlate, Point, RailKind};
use novo_layout::enclosure::{Door, Enclosure, Hinge};
use novo_layout::model::set_enclosure;
use novo_tests::motor_starter;

use super::gate1_tests::Drive;
use super::workspace::Workspace;
use crate::actions::Action;

/// A project with the motor starter, two of its devices on a plate with a
/// duct, and a door that opens to 100 degrees.
pub(super) fn drive_with_cabinet(dir: &std::path::Path) -> Drive {
    let mut d = Drive::new(&dir.join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let doc = d.app.backend.document_mut().unwrap();
    let h = motor_starter(doc).expect("fixture builds");
    doc.transact("Cabinet", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 800.0,
                height: 600.0,
                margin: 10.0,
            }),
        )?;
        tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
        tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
        let duct = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
        tx.set_rail_size(duct, 700.0, 50.0, 60.0)?;
        set_enclosure(
            tx,
            cab,
            &Enclosure {
                width: 800.0,
                height: 600.0,
                depth: 300.0,
                plate_setback: 40.0,
                door: Some(Door {
                    hinge: Hinge::Left,
                    max_angle: 100.0,
                    inner_depth: 0.0,
                }),
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        Ok(())
    })
    .expect("cabinet");
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    d
}

/// Runs `check` on every item, side by side on all cores. A failing assert in one item fails
/// the test with its own message.
pub(super) fn for_each_side_by_side<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|_| {
                let work = || {
                    while let Some(item) =
                        items.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        check(item);
                    }
                };
                // A test thread gets 2 MiB; building and drawing an example in a debug build
                // is given the 8 MiB a main thread has, so it cannot overflow here only.
                std::thread::Builder::new()
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(scope, work)
                    .expect("start a test thread")
            })
            .collect();
        for worker in running {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
    });
}
