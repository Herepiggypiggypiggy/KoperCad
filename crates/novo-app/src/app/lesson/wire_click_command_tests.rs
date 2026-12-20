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

/// The picked wire run is what the wire commands act on, so it must go when the person lets go of
/// it: Esc, a click on empty canvas, a page change.
#[test]
fn the_picked_wire_goes_on_escape_on_an_empty_click_and_on_a_page_change() {
    let mut lv = Lv::blank();
    let ctx = lv.d.ctx.clone();
    lv.d.app.run(&ctx, crate::app::Action::OpenPumpExample);
    lv.frames(4);
    let project = lv.project().clone();
    let wire = project
        .wires()
        .find(|w| w.number.as_deref() == Some("16"))
        .expect("wire 16")
        .id;
    let pages: Vec<_> = project.pages().map(|p| p.id).collect();
    let page = project
        .pages()
        .find(|pg| project.page_contents(pg.id).wires.contains(&wire))
        .expect("the wire's page")
        .id;
    let other = *pages.iter().find(|p| **p != page).expect("a second page");
    let route = novo_editor::geometry::wire_points(&project, wire).expect("route");
    let (a, b) = route
        .windows(2)
        .map(|p| (p[0], p[1]))
        .max_by(|x, y| {
            let l = |p: &(novo_core::Point, novo_core::Point)| (p.0.x - p.1.x).hypot(p.0.y - p.1.y);
            l(x).total_cmp(&l(y))
        })
        .expect("a run");
    let picked = |lv: &mut Lv| lv.d.app.command_context().selection;
    let pick = |lv: &mut Lv| {
        lv.d.app.show_page(page);
        lv.frames(3);
        lv.click_world(a.x + (b.x - a.x) * 0.3, a.y + (b.y - a.y) * 0.3);
        lv.frames(3);
    };
    // Picked by a click.
    pick(&mut lv);
    assert_eq!(picked(&mut lv), 1, "a click on the wire line picks it");
    // Esc lets go.
    lv.key(eframe::egui::Key::Escape, eframe::egui::Modifiers::NONE);
    lv.frames(2);
    assert_eq!(picked(&mut lv), 0, "Esc must clear the picked wire");
    // A click on empty canvas lets go.
    pick(&mut lv);
    assert_eq!(picked(&mut lv), 1);
    lv.click_world(a.x + 400.0, a.y + 400.0);
    lv.frames(3);
    assert_eq!(picked(&mut lv), 0, "a click on empty canvas must clear it");
    // A page change lets go.
    pick(&mut lv);
    assert_eq!(picked(&mut lv), 1);
    lv.d.app.show_page(other);
    lv.frames(4);
    assert_eq!(picked(&mut lv), 0, "a page change must clear it");
}
