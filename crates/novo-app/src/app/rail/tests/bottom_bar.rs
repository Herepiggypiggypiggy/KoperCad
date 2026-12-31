//! The bottom tool bar of the Schematic workspace: it is what a new
//! installation shows, it holds the rail's rows along the bottom edge, it
//! fits both screen sizes, a click on a tool picks it, and the person can
//! move the tools to the left edge and back.

use eframe::egui;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::rail::bar;

fn open(size: egui::Vec2) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.settings.tools_left = false;
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    (dir, d)
}

fn click(d: &mut Drive, size: egui::Vec2, at: egui::Pos2) {
    let ev = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(size, vec![egui::Event::PointerMoved(at)]);
    d.frame_sized(size, Vec::new());
    d.frame_sized(size, vec![ev(true)]);
    d.frame_sized(size, vec![ev(false)]);
    d.frame_sized(size, Vec::new());
}

#[test]
fn the_bottom_bar_is_the_default() {
    assert!(!crate::settings::Settings::default().tools_left);
}

#[test]
fn the_bar_lies_along_the_bottom_and_every_tool_is_inside_it() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let (_dir, d) = open(size);
        assert!(d.app.wb.rail_rect.is_none(), "no left rail beside the bar");
        for id in ["dock.select", "dock.place", "dock.connect", "dock.cable"] {
            let at = d.app.learn_anchor(id).unwrap_or_else(|| panic!("{id}"));
            assert!(at.bottom() <= size.y, "{size:?} {id} {at:?}");
            assert!(
                at.height() <= bar::HEIGHT && at.top() > size.y - 80.0,
                "{size:?} {id} {at:?}"
            );
            assert!(at.left() >= 0.0 && at.right() <= size.x, "{id} {at:?}");
        }
    }
}

#[test]
fn a_click_on_connect_picks_the_wire_tool_and_select_returns() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let tool = |d: &Drive| d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    let connect = d.app.learn_anchor("dock.connect").unwrap();
    click(&mut d, size, connect.center());
    assert!(matches!(tool(&d), novo_editor::Tool::Wire(_)));
    let select = d.app.learn_anchor("dock.select").unwrap();
    click(&mut d, size, select.center());
    assert!(matches!(tool(&d), novo_editor::Tool::Select));
}

#[test]
fn the_end_button_moves_the_tools_left_and_the_rail_foot_brings_them_back() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    // The last button of the bar is at its right end.
    let at = egui::pos2(size.x - 8.0 - 17.0, size.y - 22.0 - 24.0);
    click(&mut d, size, at);
    assert!(d.app.settings.tools_left, "the end button moves the tools");
    let rail = d.app.wb.rail_rect.expect("the rail is shown");
    // The lowest rail entry is the expand button; the one above it moves
    // the tools back to the bottom edge.
    let at = egui::pos2(
        rail.center().x,
        rail.bottom() - 6.0 - 3.0 * (super::super::ENTRY + 2.0) / 2.0,
    );
    click(&mut d, size, at);
    assert!(!d.app.settings.tools_left, "the rail foot moves them back");
}

#[test]
fn the_bar_flyout_opens_above_it() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let connect = d.app.learn_anchor("dock.connect").unwrap();
    // The notch asks for the card.
    let notch = egui::pos2(connect.left() + 30.0, connect.bottom() - 6.0);
    click(&mut d, size, notch);
    let card = d
        .ctx
        .memory(|m| m.area_rect(egui::Id::new("rail_flyout_card")))
        .expect("the flyout card is open");
    assert!(card.bottom() <= connect.top(), "{card:?} over {connect:?}");
}

#[test]
fn live_view_button_switches_the_view_and_follows_it_in_both_places() {
    let size = egui::vec2(1366.0, 768.0);
    for left in [false, true] {
        let (_dir, mut d) = open(size);
        d.app.settings.tools_left = left;
        d.frame_sized(size, Vec::new());
        d.frame_sized(size, Vec::new());
        let lit = |d: &mut Drive| d.app.rail_entry_shown("sim.live").active;
        let at = d
            .app
            .learn_anchor("dock.live")
            .expect("the button")
            .center();
        assert!(!lit(&mut d));
        click(&mut d, size, at);
        assert!(d.app.wb.live.on, "left={left}: the click switches it on");
        assert!(lit(&mut d));
        let at = d.app.learn_anchor("dock.live").unwrap().center();
        click(&mut d, size, at);
        assert!(!d.app.wb.live.on, "left={left}: and the next one off");
        assert!(!lit(&mut d));
        // Switched another way (key, menu, lesson): the button follows.
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "sim.live", None);
        d.frame_sized(size, Vec::new());
        assert!(lit(&mut d), "left={left}");
    }
}

#[test]
fn live_view_button_says_its_name_key_and_what_it_does() {
    let (_dir, mut d) = open(egui::vec2(1366.0, 768.0));
    let entry = d.app.rail_entry_shown("sim.live");
    assert_eq!(entry.label, "Live view");
    assert_eq!(
        entry.tip,
        "Live view · Shift+L\nClose and open contacts and see what every wire carries"
    );
}

#[test]
fn a_click_on_the_live_button_while_on_switches_it_off_and_keeps_the_card_shut() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let at = d.app.learn_anchor("dock.live").unwrap().center();
    click(&mut d, size, at);
    click(&mut d, size, at);
    assert!(!d.app.wb.live.on);
    assert!(crate::app::rail::open_flyout(&d.ctx).is_none());
}

#[test]
fn the_live_and_show_cards_hold_their_rows() {
    let (_dir, mut d) = open(egui::vec2(1366.0, 768.0));
    let ids = |d: &mut Drive, row: &str| -> Vec<&'static str> {
        d.app
            .rail_entry_shown(row)
            .flyout
            .iter()
            .map(|f| f.id)
            .collect()
    };
    assert_eq!(
        ids(&mut d, "sim.live"),
        ["sim.why", "sim.defects", "sim.recorder"]
    );
    assert_eq!(
        ids(&mut d, "rail.show"),
        [
            "rail.show_part_numbers",
            "rail.show_references",
            "view.changes"
        ]
    );
}

#[test]
fn show_switches_part_numbers_and_cross_references_and_brings_them_back() {
    use crate::settings::XrefView;
    let (_dir, mut d) = open(egui::vec2(1366.0, 768.0));
    let ctx = d.ctx.clone();
    d.app.settings.xref_view = XrefView::Faded.id().into();
    d.app.rail_click(&ctx, "rail.show_references");
    assert_eq!(d.app.settings.xref_view(), XrefView::Hidden);
    d.app.rail_click(&ctx, "rail.show_references");
    assert_eq!(d.app.settings.xref_view(), XrefView::Faded);
    let was = d.app.settings.part_numbers_off;
    d.app.rail_click(&ctx, "rail.show_part_numbers");
    assert_eq!(d.app.settings.part_numbers_off, !was);
}

#[test]
fn a_lesson_can_point_at_a_button_that_left_the_menus() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let (_dir, d) = open(size);
        let id = "cmd.view.terminals_drawer";
        let at = d
            .app
            .learn_anchor(id)
            .unwrap_or_else(|| panic!("{size:?} no anchor for {id}"));
        assert!(at.top() > size.y - 80.0, "{size:?} {id} {at:?}");
    }
}
