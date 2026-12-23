//! Walk rows R2B65-2 (Escape for a drawing tool must not switch the live view off) and B5-69 (a
//! click on a fuse's dot picks it, it does not pull it).

use crate::app::gate1_tests::Drive;
use crate::app::live::{is_fuse, pole_badges};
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
