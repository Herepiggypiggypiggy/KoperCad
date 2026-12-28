//! The tool rail: its rows are real, it fits the windows we support, it
//! expands, its flyout opens and closes, and the keyboard reaches it.

use eframe::egui;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::rail::schematic::{
    ANALYSIS, ASSISTS, CONNECT_FLYOUT, HISTORY, LIVE_FLYOUT, PANELS, SHOW_FLYOUT, TOOLS, anchor_of,
    look,
};
use crate::app::rail::{self, MAX_PER_ZONE};

fn open(size: egui::Vec2) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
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
fn every_row_is_real_and_a_zone_holds_at_most_six() {
    for (name, zone) in [
        ("tools", TOOLS),
        ("assists", ASSISTS),
        ("analysis", ANALYSIS),
        ("panels", PANELS),
        ("history", HISTORY),
    ] {
        assert!(zone.len() <= MAX_PER_ZONE, "{name} has {}", zone.len());
        let mut seen = std::collections::HashSet::new();
        for &id in zone {
            assert!(seen.insert(id), "{name}: {id} twice");
            assert!(look(id).is_some(), "{name}: {id} has no picture or name");
            if !id.starts_with("rail.") {
                assert!(
                    novo_workflow::commands::is_known(id),
                    "{name}: {id} is not a command"
                );
            }
            if let Some(a) = anchor_of(id) {
                assert!(crate::app::learn::ANCHORS.contains(&a), "{id}: anchor {a}");
            }
        }
    }
    for &id in CONNECT_FLYOUT.iter().chain(LIVE_FLYOUT).chain(SHOW_FLYOUT) {
        let (_, label, _) = look(id).unwrap_or_else(|| panic!("{id} has no look"));
        assert!(label.chars().count() <= novo_theme::presentation::MAX_SHORT);
    }
    // Every command row is on the Draw side of the registry or a panel toggle.
    let rows = TOOLS.iter().chain(ASSISTS).chain(ANALYSIS).chain(PANELS);
    for &id in rows.chain(HISTORY) {
        if let Some((_, label, _)) = look(id) {
            assert!(
                label.chars().count() <= novo_theme::presentation::MAX_SHORT,
                "{id}"
            );
        }
    }
}

#[test]
fn the_rail_fits_without_scrolling_at_both_screen_sizes() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let (_dir, d) = open(size);
        let rail_rect = d.app.wb.rail_rect.expect("the rail is shown");
        let (_, canvas) = d.app.wb.pointer.canvas_area.unwrap();
        assert!(rail_rect.left() <= 1.0, "{rail_rect:?}");
        assert!(rail_rect.right() <= canvas.left() + 1.0);
        assert!(
            (rail_rect.width() - rail::WIDTH).abs() < 2.0,
            "{rail_rect:?}"
        );
        let rows = TOOLS.len() + ASSISTS.len() + ANALYSIS.len() + PANELS.len();
        // The expand button and the button back to the bottom bar.
        let rows = rows + HISTORY.len() + 2;
        let height = if size.y < 900.0 { 28.0 } else { rail::ENTRY };
        let need = rows as f32 * (height + 2.0) + 4.0 * 9.0 + 8.0;
        assert!(
            need <= rail_rect.height(),
            "{size:?}: rail needs {need} of {}",
            rail_rect.height()
        );
        // Every row has a spot on screen: the last panel entry is inside.
        let devices = d.app.learn_anchor("dock.select").expect("Select");
        assert!(rail_rect.contains_rect(devices));
    }
}

#[test]
fn the_foot_button_expands_the_rail_and_the_choice_is_kept() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let narrow = d.app.wb.rail_rect.unwrap();
    assert!(!d.app.settings.rail_expanded);
    // The expand button is the lowest entry of the rail.
    let at = egui::pos2(narrow.center().x, narrow.bottom() - 6.0 - rail::ENTRY / 2.0);
    click(&mut d, size, at);
    assert!(d.app.settings.rail_expanded);
    let wide = d.app.wb.rail_rect.unwrap();
    assert!(
        (wide.width() - rail::WIDTH_EXPANDED).abs() < 2.0,
        "{wide:?}"
    );
    // And back.
    let at = egui::pos2(wide.left() + 20.0, wide.bottom() - 6.0 - rail::ENTRY / 2.0);
    click(&mut d, size, at);
    assert!(!d.app.settings.rail_expanded);
}

#[test]
fn connect_opens_its_flyout_and_a_row_sets_the_wiring_mode() {
    use novo_editor::tool::WiringMode;
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let ctx = d.ctx.clone();
    let connect = d.app.learn_anchor("dock.connect").unwrap();
    // A plain click starts the wire tool, as the dock's button did.
    click(&mut d, size, connect.center());
    let tool = |d: &Drive| d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    assert!(
        matches!(tool(&d), novo_editor::Tool::Wire(_)),
        "{:?}",
        tool(&d)
    );
    assert!(
        rail::open_flyout(&ctx).is_none(),
        "a plain click opens no card"
    );
    // A click on the tool in hand opens the card.
    click(&mut d, size, connect.center());
    assert_eq!(rail::open_flyout(&ctx).as_deref(), Some("tool.connect"));
    // The flyout shows Corners and Lines where the lessons look for them.
    let lines = d.app.learn_anchor("dock.lines").unwrap();
    assert!(
        lines.left() > connect.right(),
        "{lines:?} beside {connect:?}"
    );
    click(&mut d, size, lines.center());
    assert!(rail::open_flyout(&ctx).is_none(), "picking a row closes it");
    assert_eq!(d.app.settings.wiring_mode(), WiringMode::Lines);
    assert!(matches!(tool(&d), novo_editor::Tool::Wire(_)));

    // The tool is in hand: a click on it opens the card, a second shuts it.
    let connect = d.app.learn_anchor("dock.connect").unwrap();
    click(&mut d, size, connect.center());
    assert!(rail::open_flyout(&ctx).is_some());
    click(&mut d, size, connect.center());
    assert!(rail::open_flyout(&ctx).is_none());
    // The corner notch opens it too, tool in hand or not.
    let notch = egui::pos2(connect.left() + 26.0, connect.bottom() - 4.0);
    click(&mut d, size, notch);
    assert!(rail::open_flyout(&ctx).is_some());
    // A click elsewhere closes it too.
    let (_, canvas) = d.app.wb.pointer.canvas_area.unwrap();
    click(&mut d, size, canvas.center());
    assert!(rail::open_flyout(&ctx).is_none());
}

#[test]
fn a_click_on_a_tool_starts_it_and_the_keys_stay_with_the_drawing() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let ctx = d.ctx.clone();
    let cable = d.app.learn_anchor("dock.cable").unwrap();
    click(&mut d, size, cable.center());
    let tool = d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    assert!(matches!(tool, novo_editor::Tool::Cable(_)), "{tool:?}");
    assert_eq!(d.app.key_focus(&ctx), novo_workflow::keymap::Focus::Canvas);
    let select = d.app.learn_anchor("dock.select").unwrap();
    click(&mut d, size, select.center());
    let tool = d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    assert!(matches!(tool, novo_editor::Tool::Select), "{tool:?}");
}

#[test]
fn accept_proposals_waits_for_a_proposal() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let rail = d.app.schematic_rail(0);
    let accept = rail
        .assists
        .iter()
        .find(|e| e.id == "proposal.accept_all")
        .expect("the row");
    assert!(!accept.enabled);
    assert!(accept.tip.contains("No proposals"), "{}", accept.tip);
    let rail = d.app.schematic_rail(3);
    let accept = rail
        .assists
        .iter()
        .find(|e| e.id == "proposal.accept_all")
        .unwrap();
    assert_eq!(accept.badge.map(|b| b.count), Some(3));
    assert!(accept.tip.contains("3 proposals"), "{}", accept.tip);
    // The issues badge is the only warning coloured one.
    let issues = rail
        .panels
        .iter()
        .find(|e| e.id == "check.problems")
        .unwrap();
    assert!(issues.badge.is_some_and(|b| b.warn));
    assert!(
        rail.tools
            .iter()
            .chain(&rail.assists)
            .chain(&rail.history)
            .all(|e| e.badge.is_none_or(|b| !b.warn))
    );
}

#[test]
fn tab_reaches_the_rail_and_the_arrows_move_between_rows() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let ctx = d.ctx.clone();
    let rail_rect = d.app.wb.rail_rect.unwrap();
    let focused_in_rail = |ctx: &egui::Context| -> Option<egui::Rect> {
        let id = ctx.memory(|m| m.focused())?;
        let rect = ctx.read_response(id)?.rect;
        rail_rect.contains_rect(rect).then_some(rect)
    };
    let mut reached = None;
    for _ in 0..60 {
        d.key(egui::Key::Tab, egui::Modifiers::NONE);
        d.frame_sized(size, Vec::new());
        if let Some(r) = focused_in_rail(&ctx) {
            reached = Some(r);
            break;
        }
    }
    let first = reached.expect("Tab reaches the rail");
    d.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    d.frame_sized(size, Vec::new());
    let next = focused_in_rail(&ctx).expect("focus stays in the rail");
    assert!(next.top() > first.top(), "{first:?} -> {next:?}");
    d.key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    d.frame_sized(size, Vec::new());
    let back = focused_in_rail(&ctx).unwrap();
    assert_eq!(back.top(), first.top());
}

#[test]
fn escape_closes_the_flyout_before_it_does_anything_else() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let ctx = d.ctx.clone();
    let connect = d.app.learn_anchor("dock.connect").unwrap();
    let notch = egui::pos2(connect.left() + 26.0, connect.bottom() - 4.0);
    click(&mut d, size, notch);
    assert!(rail::open_flyout(&ctx).is_some());
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame_sized(size, Vec::new());
    assert!(rail::open_flyout(&ctx).is_none());
}

#[test]
fn the_rail_stays_put_and_clickable_while_a_wire_is_under_way() {
    use novo_editor::Tool;
    // The old dock parked in the corner or moved aside while a wire was
    // drawn (scenarios 796 and 796b). The rail is a side panel: it has no
    // such state, and Select stays where it was and works.
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let before = d.app.wb.rail_rect.unwrap();
    let select_at = d.app.learn_anchor("dock.select").unwrap();
    d.app.canvas.schematic().unwrap().editor.begin_wire();
    d.frame_sized(size, Vec::new());
    let tool = |d: &Drive| d.app.canvas.schematic_ref().unwrap().editor.tool().clone();
    assert!(matches!(tool(&d), Tool::Wire(_)));
    // Start the wire: a click on the sheet.
    let (_, canvas) = d.app.wb.pointer.canvas_area.unwrap();
    click(&mut d, size, canvas.center());
    assert_eq!(
        d.app.wb.rail_rect.unwrap(),
        before,
        "the rail does not move"
    );
    assert_eq!(d.app.learn_anchor("dock.select").unwrap(), select_at);
    click(&mut d, size, select_at.center());
    assert!(matches!(tool(&d), Tool::Select), "{:?}", tool(&d));
}

/// A breaker with a contactor dropped under it: three facing pin pairs wait
/// as proposals (the default "Ask me" mode).
fn three_proposals(d: &mut Drive) {
    let ctx = d.ctx.clone();
    d.place("mcb3", 80.0, 48.0);
    assert!(
        d.app
            .type_command(&ctx, novo_workflow::palette::Mode::Place, "km3")
    );
    d.click(novo_core::Point::new(80.0, 96.0));
    let n = d
        .app
        .canvas
        .schematic_ref()
        .map_or(0, |v| v.editor.proposals().len());
    assert_eq!(n, 3, "three connections proposed");
}

#[test]
fn the_rail_button_accepts_all_proposals_in_one_undo_step() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    three_proposals(&mut d);
    let ctx = d.ctx.clone();
    let depth = d.doc().undo_depth();
    d.app.rail_click(&ctx, "proposal.accept_all");
    d.frame_sized(size, Vec::new());
    d.frame_sized(size, Vec::new());
    assert_eq!(d.doc().project().wires().count(), 3, "three wires drawn");
    assert_eq!(d.doc().undo_depth(), depth + 1, "one undo step");
    assert!(
        d.app
            .canvas
            .schematic_ref()
            .is_some_and(|v| v.editor.proposals().is_empty())
    );
}

/// One key press in a frame of the window's own size (a frame of another
/// size moves the view and the pointer with it).
fn press(d: &mut Drive, size: egui::Vec2, key: egui::Key) {
    d.frame_sized(
        size,
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
}

#[test]
fn tab_moves_to_the_next_proposal_and_enter_accepts_that_one() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    three_proposals(&mut d);
    let highlighted = |d: &Drive| {
        d.app
            .canvas
            .schematic_ref()
            .and_then(|v| v.editor.highlighted())
    };
    // The editor reads Tab and Enter while the pointer is on the drawing.
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("the canvas");
    d.frame_sized(
        size,
        vec![egui::Event::PointerMoved(
            canvas.center() + egui::vec2(300.0, 200.0),
        )],
    );
    for _ in 0..30 {
        d.frame_sized(size, Vec::new());
    }
    let first = highlighted(&d);
    press(&mut d, size, egui::Key::Tab);
    d.frame_sized(size, Vec::new());
    let second = highlighted(&d);
    assert_ne!(first, second, "Tab moves the highlight");
    press(&mut d, size, egui::Key::Enter);
    d.frame_sized(size, Vec::new());
    assert_eq!(d.doc().project().wires().count(), 1, "Enter drew one wire");
}

#[test]
fn proposals_dropped_unanswered_say_so_once() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    three_proposals(&mut d);
    d.app.canvas.schematic().unwrap().editor.clear_proposals();
    let said = d.app.canvas.schematic().unwrap().editor.take_dropped_note();
    assert_eq!(
        said.as_deref(),
        Some("3 proposed connections dropped (place the part again to see them)")
    );
    assert!(
        d.app
            .canvas
            .schematic()
            .unwrap()
            .editor
            .take_dropped_note()
            .is_none(),
        "only once"
    );
}

#[test]
fn accepting_all_proposals_is_an_answer_not_a_drop() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    three_proposals(&mut d);
    let ctx = d.ctx.clone();
    d.app.rail_click(&ctx, "proposal.accept_all");
    d.frame_sized(size, Vec::new());
    d.frame_sized(size, Vec::new());
    assert!(
        d.app
            .canvas
            .schematic()
            .unwrap()
            .editor
            .take_dropped_note()
            .is_none()
    );
}

#[test]
fn escape_on_waiting_proposals_leaves_a_message_in_the_log() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    three_proposals(&mut d);
    let (_, canvas) = d.app.wb.pointer.canvas_area.expect("the canvas");
    d.frame_sized(
        size,
        vec![egui::Event::PointerMoved(
            canvas.center() + egui::vec2(300.0, 200.0),
        )],
    );
    press(&mut d, size, egui::Key::Escape);
    d.frame_sized(size, Vec::new());
    d.frame_sized(size, Vec::new());
    assert!(
        d.app
            .messages()
            .iter()
            .any(|m| m.text.starts_with("3 proposed connections dropped")),
        "{:?}",
        d.app.messages().iter().map(|m| &m.text).collect::<Vec<_>>()
    );
}

#[test]
fn every_workspace_rail_keeps_its_foot_apart_from_the_scrolling_zones() {
    use crate::app::workspace::Workspace;
    for size in [
        egui::vec2(900.0, 600.0),
        egui::vec2(1366.0, 768.0),
        egui::vec2(1920.0, 1080.0),
    ] {
        for workspace in Workspace::ALL {
            let (_dir, mut d) = open(size);
            let ctx = d.ctx.clone();
            d.app.run_command(&ctx, workspace.command(), None);
            for _ in 0..4 {
                d.frame_sized(size, Vec::new());
            }
            let rail_rect = d.app.wb.rail_rect.expect("the rail is shown");
            let (zones, foot, scrolls) = d.app.wb.rail_parts.expect("the rail parts are known");
            let what = format!("{workspace:?} {size:?}");
            assert!(
                zones.bottom() <= foot.top() + 0.5,
                "{what}: {zones:?} {foot:?}"
            );
            assert!(
                rail_rect.contains_rect(foot.shrink(0.5)),
                "{what}: foot {foot:?} outside {rail_rect:?}"
            );
            assert!(
                zones.top() >= rail_rect.top() && zones.height() >= rail::ENTRY - 0.5,
                "{what}: zones {zones:?}"
            );
            if size.y >= 768.0 && matches!(workspace, Workspace::Schematic) {
                assert!(!scrolls, "{what}: the schematic rail needs no scrolling");
            }
            // The expand button is the lowest thing in the rail at any size,
            // and a click on it works.
            let at = egui::pos2(
                rail_rect.center().x,
                rail_rect.bottom() - 6.0 - rail::ENTRY / 2.0,
            );
            assert!(foot.contains(at), "{what}: {at:?} not in {foot:?}");
            let was = d.app.settings.rail_expanded;
            click(&mut d, size, at);
            assert_ne!(d.app.settings.rail_expanded, was, "{what}: expand click");
        }
    }
}

#[test]
fn rail_sentences_name_no_key_and_the_gesture_tools_have_a_picture() {
    let ids = TOOLS
        .iter()
        .chain(ASSISTS)
        .chain(ANALYSIS)
        .chain(PANELS)
        .chain(HISTORY)
        .chain(CONNECT_FLYOUT)
        .chain(LIVE_FLYOUT)
        .chain(SHOW_FLYOUT);
    for &id in ids {
        let Some((_, _, sentence)) = look(id) else {
            continue;
        };
        for typed in ["Shift+", "Ctrl+", "Alt+", "Enter ", "Delete ", "Esc "] {
            assert!(!sentence.contains(typed), "{id}: {sentence}");
        }
    }
    for id in [
        "rail.select",
        "tool.place",
        "tool.connect",
        "tool.cable",
        "rail.wire_corners",
        "rail.wire_lines",
        "rail.auto_draw",
        "cabinet.place-all",
        "cabinet.rails",
        "view.3d_measure",
        "view.3d_section",
    ] {
        assert!(rail::picture_of(id).is_some(), "{id} has no picture");
    }
}

#[test]
fn the_wire_shape_rows_show_the_key_the_keymap_has() {
    let size = egui::vec2(1366.0, 768.0);
    let (_dir, mut d) = open(size);
    let want = d.app.wb.keymap.shortcut_text("wire.mode");
    assert!(want.is_some());
    let rail = d.app.schematic_rail(0);
    let connect = rail.tools.iter().find(|e| e.id == "tool.connect").unwrap();
    for row in &connect.flyout {
        let shape = matches!(row.id, "rail.wire_corners" | "rail.wire_lines");
        assert_eq!(
            row.key,
            if shape { want.clone() } else { None },
            "{}",
            row.id
        );
    }
}

#[test]
fn touch_density_makes_the_rail_rows_finger_sized() {
    let size = egui::vec2(1920.0, 1080.0);
    let (_dir, mut d) = open(size);
    let row = |d: &Drive| d.app.learn_anchor("dock.select").expect("Select").height();
    assert!(row(&d) < 36.0, "{}", row(&d));
    d.app.settings.appearance_density = "touch".into();
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(row(&d) >= 36.0, "{}", row(&d));
}
