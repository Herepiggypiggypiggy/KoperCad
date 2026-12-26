//! Paste, duplicate and `edit.snap_to_grid` through the whole window, headless:
//! parts that stand off the grid end up on it, so their pins meet.

use eframe::egui;
use novo_core::{AnyId, Point, SymbolId, SymbolInstance};

use super::gate1_tests::Drive;
use crate::actions::Action;

const GRID: f64 = novo_symbols::GRID;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    (dir, d)
}

fn select(d: &mut Drive, symbols: &[SymbolId]) {
    let view = d.app.canvas.schematic().expect("editor");
    view.canvas.selection.clear();
    view.canvas.selection.apply(
        symbols
            .iter()
            .map(|&s| novo_canvas::model::item_id(AnyId::Symbol(s)))
            .collect::<Vec<_>>(),
        novo_canvas::SelectOp::Replace,
    );
    d.frame();
}

/// The number of symbols whose origin or any pin is off the grid.
fn off_grid(d: &Drive) -> usize {
    let off = |v: f64| ((v / GRID).round() * GRID - v).abs() > 1e-6;
    d.doc()
        .project()
        .symbols()
        .filter(|s| {
            off(s.placement.origin.x)
                || off(s.placement.origin.y)
                || (0..s.pins.len()).any(|i| {
                    let at = s.pin_position(i as u16).unwrap();
                    off(at.x) || off(at.y)
                })
        })
        .count()
}

/// A part placed on the grid and pushed 2 mm off it, as an old project or a
/// macro drawn at odd coordinates has it.
fn push_off(d: &mut Drive, id: SymbolId) {
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("push off the grid", |tx| {
            tx.update::<SymbolInstance>(id, |s| {
                s.placement.origin = s.placement.origin + Point::new(2.0, 2.0)
            })
        })
        .unwrap();
    d.frame();
}

#[test]
fn duplicating_a_part_that_is_off_the_grid_puts_the_copy_on_it() {
    let (_dir, mut d) = drive();
    let a = d.place("mcb3", 80.0, 48.0);
    push_off(&mut d, a);
    assert_eq!(off_grid(&d), 1);
    select(&mut d, &[a]);
    d.app.run_command(&d.ctx.clone(), "edit.duplicate", None);
    d.frame();
    assert_eq!(d.doc().project().symbols().count(), 2);
    assert_eq!(
        off_grid(&d),
        1,
        "the original was not touched, the copy is on the grid"
    );
}

#[test]
fn pasting_a_part_that_is_off_the_grid_puts_the_paste_on_it() {
    let (_dir, mut d) = drive();
    let a = d.place("mcb3", 80.0, 48.0);
    push_off(&mut d, a);
    select(&mut d, &[a]);
    d.frame_with(vec![egui::Event::Copy]);
    let clip = d.app.wb.clip.last.clone().expect("copied");
    d.frame_with(vec![egui::Event::Paste(clip.to_text())]);
    d.click(Point::new(80.0, 300.0));
    assert_eq!(d.doc().project().symbols().count(), 2);
    assert_eq!(off_grid(&d), 1, "only the original is off the grid");
}

#[test]
fn the_snap_command_repairs_the_page_in_one_undo_step_and_undoes() {
    let (_dir, mut d) = drive();
    let a = d.place("mcb3", 80.0, 48.0);
    let b = d.place("coil", 200.0, 144.0);
    push_off(&mut d, a);
    push_off(&mut d, b);
    assert_eq!(off_grid(&d), 2);
    // Nothing selected: the command takes the whole page.
    select(&mut d, &[]);
    let depth = d.doc().undo_depth();
    d.app.run_command(&d.ctx.clone(), "edit.snap_to_grid", None);
    d.frame();
    assert_eq!(off_grid(&d), 0);
    assert_eq!(d.doc().undo_depth(), depth + 1);
    // Nothing left: no new undo step.
    d.app.run_command(&d.ctx.clone(), "edit.snap_to_grid", None);
    d.frame();
    assert_eq!(d.doc().undo_depth(), depth + 1);
    d.app.undo_redo(false);
    d.frame();
    assert_eq!(off_grid(&d), 2);
}

#[test]
fn the_snap_command_with_a_selection_leaves_the_other_parts_alone() {
    let (_dir, mut d) = drive();
    let a = d.place("mcb3", 80.0, 48.0);
    let b = d.place("coil", 200.0, 144.0);
    push_off(&mut d, a);
    push_off(&mut d, b);
    select(&mut d, &[a]);
    d.app.run_command(&d.ctx.clone(), "edit.snap_to_grid", None);
    d.frame();
    assert_eq!(off_grid(&d), 1);
}

#[test]
fn the_snap_command_is_in_the_draw_menu_and_the_command_field() {
    let info = novo_workflow::commands::get("edit.snap_to_grid").expect("registered");
    let place = novo_workflow::menus::place(info).expect("has a menu row");
    assert_eq!(place.menu, "Draw");
    assert!(
        novo_workflow::menus::entries("Draw")
            .iter()
            .any(|(c, _)| c.id == "edit.snap_to_grid"),
        "Draw > Snap to grid"
    );
}

#[test]
fn zoom_to_selection_fills_the_view_with_the_selected_part() {
    let (_dir, mut d) = drive();
    let a = d.place("mcb3", 80.0, 48.0);
    d.place("coil", 200.0, 144.0);
    d.frame();
    select(&mut d, &[a]);
    let zoom = |d: &mut Drive| d.app.canvas.schematic().expect("editor").canvas.view().1;
    let before = zoom(&mut d);
    d.app
        .run_command(&d.ctx.clone(), "view.zoom_selection", None);
    for _ in 0..40 {
        d.frame();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(zoom(&mut d) > before, "{} -> {}", before, zoom(&mut d));
}

#[test]
fn shift_on_the_drop_keeps_the_paste_on_the_pointer() {
    let (_dir, mut d) = drive();
    let a = d.place("mcb3", 80.0, 48.0);
    select(&mut d, &[a]);
    d.frame_with(vec![egui::Event::Copy]);
    let clip = d.app.wb.clip.last.clone().expect("copied");
    d.frame_with(vec![egui::Event::Paste(clip.to_text())]);
    let drop = |d: &mut Drive, x: f64, shift: bool| {
        let page = d.app.current_page.expect("a page");
        let view = d.app.canvas.schematic().expect("the editor canvas");
        let doc = d.app.backend.document_mut().expect("a project");
        view.editor.click(doc, page, Point::new(x, 300.0), 1.0);
        let held = if shift {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        d.frame_held(held, Vec::new());
    };
    drop(&mut d, 80.0, true);
    drop(&mut d, 160.0, false);
    assert_eq!(d.doc().project().symbols().count(), 3);
    drop(&mut d, 240.0, false);
    assert_eq!(d.doc().project().symbols().count(), 3, "the paste is over");
}

#[test]
fn a_copy_moves_on_past_a_part_that_is_in_its_way() {
    let (_dir, mut d) = drive();
    let coil = d.place("coil", 80.0, 136.0);
    // A second coil of its own just to the right, where the copy would go.
    d.place("coil", 112.0, 136.0);
    select(&mut d, &[coil]);
    d.app.run_command(&d.ctx.clone(), "edit.duplicate", None);
    d.frame();
    let at: Vec<Point> = d
        .doc()
        .project()
        .symbols()
        .map(|s| s.placement.origin)
        .collect();
    assert_eq!(at.len(), 3);
    for (i, a) in at.iter().enumerate() {
        for b in &at[i + 1..] {
            assert!(a.distance(*b) >= 11.9, "two coils on one spot: {at:?}");
        }
    }
}

#[test]
fn a_command_answers_on_the_bar_while_a_device_is_selected() {
    for id in [
        "draw.tidy",
        "edit.snap_to_grid",
        "parts.remove_unused",
        "plc.renumber_io",
        "proposal.accept",
        "xref.link",
        "cable.restore_proposals",
    ] {
        let (_dir, mut d) = drive();
        let a = d.place("mcb3", 80.0, 48.0);
        select(&mut d, &[a]);
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, id, None);
        d.frame();
        let said = d.app.status_message(&ctx).map(|(text, _)| text);
        let held = d.app.wb.issue_ui.jumped.clone().map(|(text, _)| text);
        eprintln!("{id}: {said:?}");
        assert!(said.is_some() && said == held, "{id}: {said:?} {held:?}");
    }
}
