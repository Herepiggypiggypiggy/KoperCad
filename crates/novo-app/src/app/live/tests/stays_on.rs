//! Walk rows R2B65-2 (Escape for a drawing tool must not switch the live view off) and B5-69 (a
//! click on a fuse's dot picks it, it does not pull it).

use crate::app::gate1_tests::Drive;
use crate::app::live::{badge_paint_centre, coil_badges, is_fuse, operators, pole_badges};
use eframe::egui;

fn started() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::OpenStarterExample);
    d.frame();
    d.app.toggle_live();
    for _ in 0..3 {
        d.frame_with(Vec::new());
    }
    (dir, d)
}

fn escape(d: &mut Drive) {
    let key = |pressed| egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![key(true)]);
    d.frame_with(vec![key(false)]);
}

#[test]
fn escape_that_puts_the_wire_tool_away_keeps_the_live_view_on() {
    let (_dir, mut d) = started();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "tool.connect", None);
    d.frame_with(Vec::new());
    let tool = |d: &Drive| d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    assert!(
        matches!(tool(&d), novo_editor::Tool::Wire(_)),
        "{:?}",
        tool(&d)
    );
    // The learner's pointer is on the drawing, as when wiring.
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("a canvas");
    d.frame_with(vec![egui::Event::PointerMoved(canvas.center())]);
    d.frame_with(Vec::new());
    escape(&mut d);
    assert!(
        matches!(tool(&d), novo_editor::Tool::Select),
        "{:?}",
        tool(&d)
    );
    assert!(d.app.wb.live.on, "the live view stays on");
    // With no tool in hand Escape leaves the live view, and says so.
    escape(&mut d);
    assert!(!d.app.wb.live.on);
    assert!(
        d.app
            .messages
            .iter()
            .any(|m| m.text.contains("Shift+L to switch it on again"))
    );
}

#[test]
fn a_fuse_is_recognised_and_pulling_it_says_so() {
    let (_dir, mut d) = started();
    let page = d.app.current_page.expect("a page is open");
    let project = d.app.backend.document().unwrap().project();
    let poles = novo_sim::rest_state(project);
    let fuse = pole_badges(project, page, &poles)
        .into_iter()
        .find(|b| is_fuse(project, b.symbol))
        .expect("the starter has a fuse on its first page");
    d.app.live_pole_clicked(fuse.symbol, fuse.group, true);
    assert!(d.app.messages.iter().any(|m| m.text.contains("is pulled")));
    d.app.live_pole_clicked(fuse.symbol, fuse.group, true);
    assert!(d.app.messages.iter().any(|m| m.text.contains("is back in")));
}

#[test]
fn switching_the_live_view_off_and_on_drops_a_sealed_in_contactor() {
    let (_dir, mut d) = started();
    // The start button sits on the control circuit page.
    let project = d.app.backend.document().unwrap().project();
    let poles = novo_sim::rest_state(project);
    let (page, start) = project
        .pages()
        .find_map(|p| {
            operators(project, p.id, &poles)
                .into_iter()
                .find(|o| o.momentary && o.label.ends_with("-S1"))
                .map(|o| (p.id, o.symbol))
        })
        .expect("the start button");
    d.app.show_page(page);
    d.frame_with(Vec::new());
    let coils = |d: &mut Drive| {
        for _ in 0..3 {
            d.frame_with(Vec::new());
        }
        let project = d.app.backend.document().unwrap().project().clone();
        d.app.wb.live.solved(&project, 0.0).settled.energized.len()
    };
    assert_eq!(coils(&mut d), 0, "at rest");
    d.app.live_pole_pressed(start, 0);
    assert!(coils(&mut d) > 0, "start pulls the contactor in");
    let project = d.app.backend.document().unwrap().project().clone();
    d.app.wb.live.release(&project);
    assert!(coils(&mut d) > 0, "the contactor seals itself in");
    d.app.toggle_live();
    d.app.toggle_live();
    assert_eq!(coils(&mut d), 0, "the plant is at rest again");
}

#[test]
fn the_badge_of_a_vertical_pole_is_painted_left_of_the_cross_reference() {
    let (_dir, d) = started();
    let page = d.app.current_page.expect("a page is open");
    let project = d.app.backend.document().unwrap().project();
    let badges = pole_badges(project, page, &novo_sim::rest_state(project));
    assert!(!badges.is_empty());
    assert!(
        badges.iter().all(|b| b.vertical),
        "the starter's main circuit runs top to bottom"
    );
    let target = egui::pos2(100.0, 100.0);
    assert!(badge_paint_centre(target, true).x < target.x);
    assert_eq!(badge_paint_centre(target, false), target);
}

/// Coil-wont-pull-in on build 6: a wire dragged from the start button's pin also pressed the
/// button, so the contactor pulled in and sealed with nothing pressed.
#[test]
fn a_wire_dragged_from_a_pushbutton_pin_does_not_press_it() {
    let (_dir, mut d) = started();
    let project = d.app.backend.document().unwrap().project();
    let poles = novo_sim::rest_state(project);
    let (page, start) = project
        .pages()
        .find_map(|p| {
            operators(project, p.id, &poles)
                .into_iter()
                .find(|o| o.momentary && o.label.ends_with("-S1"))
                .map(|o| (p.id, o.symbol))
        })
        .expect("the start button");
    let pins: Vec<_> = (0..2)
        .map(|i| {
            project
                .symbol(start)
                .and_then(|s| s.pin_position(i))
                .expect("two pins")
        })
        .collect();
    d.app.show_page(page);
    for _ in 0..3 {
        d.frame_with(Vec::new());
    }
    for pin in pins {
        let (_, canvas) = d.app.wb.pointer.canvas_area.expect("a canvas");
        let view = d.app.canvas.schematic_ref().unwrap();
        let at = view
            .canvas
            .viewport
            .world_to_screen(novo_canvas::vec2(pin.x as f32, pin.y as f32));
        let pos = canvas.min + egui::vec2(at.x as f32, at.y as f32);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        d.frame_with(vec![egui::Event::PointerMoved(pos)]);
        d.frame_with(Vec::new());
        d.frame_with(vec![button(true)]);
        d.frame_with(Vec::new());
        assert!(!d.app.wb.live.hold_is_down(), "pin press at {pin:?}");
        d.frame_with(vec![button(false)]);
        escape_tool(&mut d);
    }
}

fn escape_tool(d: &mut Drive) {
    let tool = d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    if !matches!(tool, novo_editor::Tool::Select) {
        escape(d);
    }
}

/// B7-23: a Live card folded up earlier opens again when the person switches Live on.
#[test]
fn switching_live_on_opens_its_folded_card() {
    let (_dir, mut d) = started();
    let ctx = d.ctx.clone();
    d.app.toggle_live();
    crate::app::panel_dock::set_folded(&ctx, "live_card", true);
    d.app.run_command(&ctx, "sim.live", None);
    d.frame_with(Vec::new());
    assert!(!crate::app::panel_dock::is_folded(&ctx, "live_card"));
}

/// Walk row B7-13: a plain click on a contactor's coil pushed it in and left it in, whatever its
/// circuit. A click only picks it; holding pushes it in, and letting go lets it drop.
#[test]
fn a_click_on_a_coil_picks_it_and_only_a_hold_pushes_it_in() {
    let (_dir, mut d) = started();
    let project = d.app.backend.document().unwrap().project();
    let (page, coil) = project
        .pages()
        .find_map(|p| {
            coil_badges(project, p.id, &Default::default(), &Default::default())
                .into_iter()
                .find(|b| !b.output)
                .map(|b| (p.id, b))
        })
        .expect("a coil");
    d.app.show_page(page);
    for _ in 0..3 {
        d.frame_with(Vec::new());
    }
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("a canvas");
    let view = d.app.canvas.schematic_ref().unwrap();
    let at = view
        .canvas
        .viewport
        .world_to_screen(novo_canvas::vec2(coil.at.x, coil.at.y));
    let pos = canvas.min + egui::vec2(at.x as f32, at.y as f32);
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(pos)]);
    d.frame_with(Vec::new());
    d.frame_with(vec![button(true)]);
    d.frame_with(vec![button(false)]);
    d.frame_with(Vec::new());
    assert!(d.app.wb.live.forced.is_empty(), "a click pushes nothing in");

    d.frame_with(vec![button(true)]);
    for _ in 0..40 {
        d.frame_with(Vec::new());
    }
    assert!(d.app.wb.live.forced.contains(&coil.symbol), "held in");
    d.frame_with(vec![button(false)]);
    d.frame_with(Vec::new());
    assert!(d.app.wb.live.forced.is_empty(), "it springs back");
}
