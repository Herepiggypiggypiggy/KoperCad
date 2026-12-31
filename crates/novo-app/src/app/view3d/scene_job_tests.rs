//! The 3D scene build on a worker (T15): same result as the synchronous
//! build, the old scene stays while it runs, a burst costs one job in flight.

use super::scene_job::{self, Polled};
use crate::app::gate1_tests::Drive;
use crate::app::test_support::drive_with_cabinet;

fn request(d: &Drive) -> (novo_core::StructureId, scene_job::Request<'static>) {
    let project = d.app.backend.document().unwrap().project().clone();
    let id = super::enclosure(&project, d.app.cabinet.location.as_ref()).expect("a cabinet");
    (
        id,
        scene_job::Request {
            project: std::borrow::Cow::Owned(project),
            id,
            layers_wires: true,
            want_fill: true,
            lineup: false,
            with_steps: true,
            cached_wires: None,
            cached_fills: None,
            wire_it_wires: None,
        },
    )
}

fn wait(job: &scene_job::SceneJob) -> Polled {
    for _ in 0..2000 {
        match job.poll() {
            Polled::Waiting => std::thread::sleep(std::time::Duration::from_millis(5)),
            other => return other,
        }
    }
    panic!("the scene worker never finished");
}

#[test]
fn a_bundle_built_on_a_worker_equals_the_synchronous_one() {
    let dir = tempfile::tempdir().unwrap();
    let d = drive_with_cabinet(dir.path());
    let (id, req) = request(&d);
    let sync = scene_job::build(&req);
    let key = scene_job::Key {
        explode: false,
        id,
        revision: 0,
        layers: novo_view3d::Layers::default(),
        assembly: None,
        wire_it: None,
        hidden: Default::default(),
        duct_fill: true,
        lineup: false,
        models: 0,
    };
    let job = scene_job::SceneJob::start(key, req, d.ctx.clone());
    let Polled::Done(worker) = wait(&job) else {
        panic!("the worker failed");
    };
    let (a, b) = (sync.scene.expect("scene"), worker.scene.expect("scene"));
    assert_eq!(a.items, b.items);
    assert_eq!(a.wires.len(), b.wires.len());
    assert!(!a.wires.is_empty(), "the cabinet has routed wires");
    assert_eq!(sync.steps, worker.steps);
    assert_eq!(sync.fills, worker.fills);
}

#[test]
fn a_slow_build_keeps_the_old_scene_and_a_burst_is_one_job() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!d.app.view3d.built.as_ref().unwrap().2.wires.is_empty());
    // The last build was slow, so the next one goes to the worker.
    d.app.view3d.force_sync = false;
    d.app.view3d.stats.build.scene_ms = 500.0;
    d.app.run_command(&ctx, "view.3d_wires", None);
    d.frame();
    assert!(d.app.view3d.scene_job.is_some(), "a worker was started");
    assert!(
        !d.app.view3d.built.as_ref().unwrap().2.wires.is_empty(),
        "the old scene stays on screen while it runs"
    );
    // A second and third edit in the burst: still one job, the last one wins.
    d.app.run_command(&ctx, "view.3d_wires", None);
    d.frame();
    d.app.run_command(&ctx, "view.3d_wires", None);
    for _ in 0..600 {
        d.frame();
        let done = d.app.view3d.scene_job.is_none();
        if done && d.app.view3d.built.as_ref().unwrap().2.wires.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(d.app.view3d.scene_job.is_none());
    assert!(
        d.app.view3d.built.as_ref().unwrap().2.wires.is_empty(),
        "the newest choice (wires off) is what ends up drawn"
    );
}

#[test]
fn the_build_order_strip_waits_for_its_steps_instead_of_claiming_no_layout() {
    // A slow build goes to the worker; the strip must not show "no layout"
    // while the steps are on their way, and the Next control must appear once
    // they land (the lessons click it, on any machine speed).
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.view3d.force_sync = false;
    d.app.view3d.stats.build.scene_ms = 500.0;
    d.app.run_command(&ctx, "view.3d_assembly", None);
    d.frame();
    assert!(d.app.view3d.scene_job.is_some(), "a worker was started");
    assert!(
        d.app.learn_drawn("build_order.show_all").is_none(),
        "no strip while the steps are pending"
    );
    for _ in 0..600 {
        d.frame();
        if d.app.view3d.scene_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    d.frame();
    d.frame();
    assert!(d.app.learn_drawn("build_order.next").is_some());
}

#[test]
fn the_lineup_of_a_project_with_one_enclosure_is_the_single_scene() {
    let dir = tempfile::tempdir().unwrap();
    let d = drive_with_cabinet(dir.path());
    let (_, mut req) = request(&d);
    let single = scene_job::build(&req).scene.expect("scene");
    req.lineup = true;
    let asked = scene_job::build(&req);
    assert!(asked.sections.is_empty(), "no lineup of one section");
    assert_eq!(asked.scene.expect("scene").items, single.items);
}
