//! Clicking a wire's line opens the wire Inspector (lesson walk AC-18: on the pump station a click
//! on wire 16 showed nothing, because a click on a wire's line picks only one run of it and the
//! Inspector waited for the wire's number or a double click).
use super::verify_cables_tests::Lv;

/// Clicks along the middle of the wire's longest run, Esc between clicks; returns the fractions
/// at which the wire Inspector showed that wire.
fn clicks_that_open(lv: &mut Lv, number: &str) -> Vec<f64> {
    let ctx = lv.d.ctx.clone();
    lv.d.app.run(&ctx, crate::app::Action::OpenPumpExample);
    lv.frames(4);
    let project = lv.project().clone();
    let wire = project
        .wires()
        .find(|w| w.number.as_deref() == Some(number))
        .unwrap_or_else(|| panic!("no wire {number}"))
        .id;
    let page = project
        .pages()
        .find(|pg| project.page_contents(pg.id).wires.contains(&wire))
        .expect("the wire's page")
        .id;
    lv.d.app.show_page(page);
    lv.frames(3);
    let route = novo_editor::geometry::wire_points(&project, wire).expect("route");
    let (a, b) = route
        .windows(2)
        .map(|p| (p[0], p[1]))
        .max_by(|x, y| {
            let l = |p: &(novo_core::Point, novo_core::Point)| (p.0.x - p.1.x).hypot(p.0.y - p.1.y);
            l(x).total_cmp(&l(y))
        })
        .expect("a run");
    let mut opened = vec![];
    for t in [0.3, 0.7] {
        lv.key(eframe::egui::Key::Escape, eframe::egui::Modifiers::NONE);
        lv.frames(2);
        lv.click_world(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        lv.frames(3);
        if lv.d.app.wb.wire_panel.wire == Some(wire) {
            opened.push(t);
        }
    }
    opened
}

#[test]
fn clicking_a_pump_station_wire_line_opens_the_wire_inspector() {
    for number in ["16", "17"] {
        let mut lv = Lv::blank();
        assert_eq!(
            clicks_that_open(&mut lv, number),
            vec![0.3, 0.7],
            "wire {number}: a click on its line must open the wire Inspector"
        );
    }
}
