//! The Floor plan commands through the whole window.

use novo_checks::plan;
use novo_core::Value;
use novo_interop::underlay as bg;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    (dir, d)
}

fn number(d: &Drive, key: &str) -> Option<f64> {
    let page = d.app.current_page?;
    match d.doc().project().page(page)?.properties.get(key)? {
        Value::Float(v) => Some(*v),
        _ => None,
    }
}

#[test]
fn a_floor_plan_page_takes_points_and_puts_them_on_a_circuit() {
    let (_dir, mut d) = drive();
    let breaker = d.place("mcb", 80.0, 48.0);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "draw.floor_plan", None);
    d.app.new_floor_plan_page();
    d.frame();
    d.frame();
    assert_eq!(number(&d, plan::KEY_SCALE), Some(50.0));
    let page = d.app.current_page.expect("page");
    assert_eq!(d.doc().project().page(page).unwrap().title, "Floor plan");

    let socket = d.place("socketpe", 120.0, 100.0);
    let lamp = d.place("light", 160.0, 100.0);
    let project = d.doc().project();
    let tag = |s| {
        let device = match project.symbol(s).unwrap().role {
            novo_core::SymbolRole::Device { device, .. } => device,
            _ => panic!("a point is a device"),
        };
        project.device(device).unwrap().tag.to_string()
    };
    assert_eq!((tag(socket), tag(lamp)), ("-XS1".into(), "-E1".into()));
    let circuit = plan::circuits(project)[0].device;
    assert_eq!(
        project.symbol(breaker).map(|s| &s.role),
        Some(&novo_core::SymbolRole::Device {
            device: circuit,
            main: true
        })
    );

    d.app.assign_points(&[socket, lamp], Some(circuit));
    d.frame();
    let c = &plan::circuits(d.doc().project())[0];
    assert_eq!((c.sockets, c.lights, c.switches), (1, 1, 0));
}

#[test]
fn a_drawing_under_a_plan_follows_the_plan_scale() {
    let (_dir, mut d) = drive();
    d.app.new_floor_plan_page();
    d.frame();
    let dxf = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/dxf/skipped-entities.dxf");
    assert!(d.app.import_dxf_background_from(&dxf));
    d.frame();
    assert_eq!(number(&d, bg::KEY_SCALE), Some(0.02), "1:50");
    d.app.set_floor_plan_scale(100.0);
    d.frame();
    assert_eq!(number(&d, plan::KEY_SCALE), Some(100.0));
    assert_eq!(number(&d, bg::KEY_SCALE), Some(0.01), "1:100");
}
