//! A click on a wire's line is enough for the wire commands (re-walk RW-03, tin213-wire-number-locks s2:
//! "number wire 105" stayed greyed with "Nothing is selected" after a single click on the wire; only a
//! double click worked).
use super::verify_cables_tests::Lv;

/// Clicks along the wire's longest run, Esc between clicks; returns the fractions at which the
/// command was available and "number wire 105" numbered that wire.
fn clicks_that_command(lv: &mut Lv, number: &str) -> Vec<f64> {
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
        let enabled = lv.d.app.command_context().selection > 0;
        lv.d.app.set_wire_number(Some("105"));
        lv.frames(2);
        let typed = lv
            .project()
            .wire(wire)
            .is_some_and(|w| w.number.as_deref() == Some("105"));
        if enabled && typed {
            opened.push(t);
        }
        lv.d.app.set_wire_number_of(wire, number);
    }
    opened
}

#[test]
fn a_single_click_on_a_pump_station_wire_lets_number_wire_act_on_it() {
    for number in ["16", "17"] {
        let mut lv = Lv::blank();
        assert_eq!(
            clicks_that_command(&mut lv, number),
            vec![0.3, 0.7],
            "wire {number}: one click on its line must be enough for the wire commands"
        );
    }
}
