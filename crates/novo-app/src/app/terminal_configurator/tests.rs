//! The custom terminal configurator: reached from the Place wheel (item 8),
//! from Q and from Ctrl+K; saves, edits, shrinks and removes definitions as
//! one undo step each.

use novo_core::{BlockShape, TerminalBlockId};
use novo_terminals::configurator::{Draft, Preset};
use novo_workflow::palette::{Kind, Mode, Target};

use super::Action;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    d.frame();
    (dir, d)
}

fn defs(d: &Drive) -> Vec<novo_core::TerminalBlockDef> {
    d.app.backend.document().unwrap().project().block_defs()
}

fn save(d: &mut Drive) {
    let existing = defs(d);
    d.app.apply_terminal_config(
        Action {
            save: Some(false),
            ..Default::default()
        },
        &existing,
    );
}

#[test]
fn the_command_is_registered_runs_and_the_window_draws() {
    assert!(crate::app::workbench::app_runs("terminal.custom"));
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "terminal.custom", None);
    assert!(d.app.wb.terminal_config.open);
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(d.app.wb.terminal_config.draft.def.name, "Bar 3");
}

#[test]
fn item_8_of_the_terminal_wheel_is_custom_and_always_last() {
    let (_dir, d) = drive();
    let items = d.app.wheel_items(0);
    assert_eq!(items.last().map(|i| i.0), Some("@custom_terminal"));
    assert_eq!(items.len(), 8, "{items:?}");
    // Other wedges never carry it.
    for wedge in 1..5 {
        assert!(
            d.app
                .wheel_items(wedge)
                .iter()
                .all(|i| i.0 != "@custom_terminal")
        );
    }
}

#[test]
fn saving_adds_a_block_in_one_undo_step_and_the_preset_keeps_a_unique_name() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "terminal.custom", None);
    save(&mut d);
    assert_eq!(defs(&d).len(), 1);
    assert_eq!(defs(&d)[0].name, "Bar 3");
    // A second save with the same name is refused, nothing changes.
    d.app.wb.terminal_config.draft = Draft::from_preset(Preset::Bar(3));
    save(&mut d);
    assert_eq!(defs(&d).len(), 1);
    d.app.wb.terminal_config.name_typed = false;
    // A comb through the preset button.
    let existing = defs(&d);
    d.app.apply_terminal_config(
        Action {
            preset: Some(Preset::Comb(7)),
            ..Default::default()
        },
        &existing,
    );
    save(&mut d);
    assert_eq!(defs(&d).len(), 2);
    assert_eq!(defs(&d)[1].shape, BlockShape::Comb);
    d.app.run(&ctx, crate::app::Action::Undo);
    assert_eq!(defs(&d).len(), 1);
}

#[test]
fn editing_a_saved_block_updates_it_and_cuts_terminals_that_no_longer_fit() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "terminal.custom", None);
    d.app.wb.terminal_config.draft = Draft::from_preset(Preset::Bar(4));
    save(&mut d);
    let id = defs(&d)[0].id;
    let t = {
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("setup", |tx| {
            let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            let t = tx.add_terminal(strip, "1")?;
            tx.set_terminal_block(t, Some(id), 4)?;
            Ok(t)
        })
        .unwrap()
        .0
    };
    // Edit through the window's own path.
    let existing = defs(&d);
    d.app.apply_terminal_config(
        Action {
            edit: Some(id),
            ..Default::default()
        },
        &existing,
    );
    d.app.wb.terminal_config.draft.set_outputs(0, 2, false);
    save(&mut d);
    let doc = d.app.backend.document().unwrap();
    assert_eq!(doc.project().terminal(t).unwrap().positions, 2);
    assert_eq!(doc.project().block_def(id).unwrap().levels[0].outputs, 2);
    assert_eq!(defs(&d).len(), 1);
    // Removal is refused while a terminal uses it.
    let existing = defs(&d);
    d.app.apply_terminal_config(
        Action {
            remove: Some(id),
            ..Default::default()
        },
        &existing,
    );
    assert_eq!(defs(&d).len(), 1);
    // One undo gives back both the block and the terminal.
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::Undo);
    let doc = d.app.backend.document().unwrap();
    assert_eq!(doc.project().terminal(t).unwrap().positions, 4);
    assert_eq!(doc.project().block_def(id).unwrap().levels[0].outputs, 4);
}

#[test]
fn an_unused_block_can_be_removed() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "terminal.custom", None);
    save(&mut d);
    let id = defs(&d)[0].id;
    let existing = defs(&d);
    d.app.apply_terminal_config(
        Action {
            remove: Some(id),
            ..Default::default()
        },
        &existing,
    );
    assert!(defs(&d).is_empty());
    let _ = TerminalBlockId(0);
}

#[test]
fn q_and_ctrl_k_find_the_configurator_and_saved_blocks() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "terminal.custom", None);
    d.app.wb.terminal_config.draft = Draft::from_preset(Preset::Comb(7));
    save(&mut d);
    d.frame();
    for mode in [Mode::Place, Mode::All] {
        for q in ["comb", "custom terminal", "distrib"] {
            d.app.wb.field.open(mode, None);
            d.app.wb.field.type_text(q);
            d.frame();
            let rows = d.app.with_field(|f, src| f.rows(src));
            assert!(
                rows.iter()
                    .any(|r| r.target == Target::Command("terminal.custom")),
                "{mode:?} {q}: {rows:?}"
            );
            if q == "comb" {
                assert!(rows.iter().any(|r| r.kind == Kind::Block), "{mode:?} {q}");
            }
            d.app.wb.field.close();
        }
    }
}

#[test]
fn picking_a_saved_block_puts_its_symbol_on_the_pointer() {
    let (_dir, mut d) = drive();
    save(&mut d);
    let id = defs(&d)[0].id;
    for _ in 0..3 {
        d.frame();
    }
    let ctx = d.ctx.clone();
    d.app.place_terminal_block(&ctx, id);
    let want = novo_terminals::configurator::symbol_id_of(&defs(&d)[0]);
    let view = d.app.canvas.schematic().unwrap();
    match view.editor.tool() {
        novo_editor::Tool::Place(p) => assert_eq!(p.symbol, want),
        other => panic!("not placing: {other:?}"),
    }
}

#[test]
fn a_saved_block_shows_its_own_symbol_in_the_palette_and_keeps_its_article() {
    let (_dir, mut d) = drive();
    // An article of the project, picked in the window, ends up on the block.
    let part = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("part", |tx| tx.add_part("Acme", "CLAMP-7"))
        .unwrap()
        .0;
    d.app.wb.terminal_config.draft.set_part(Some(part));
    save(&mut d);
    let def = defs(&d).remove(0);
    assert_eq!(def.part, Some(part));
    for _ in 0..3 {
        d.frame();
    }
    let library = d
        .app
        .canvas
        .schematic_ref()
        .unwrap()
        .editor
        .catalog
        .library()
        .clone();
    let row = novo_workflow::palette::terminal_block_rows(
        "",
        d.app.backend.document().unwrap().project(),
        false,
    )
    .into_iter()
    .find(|r| matches!(r.target, Target::Block(_)))
    .unwrap();
    let symbol =
        crate::place_palette::row_symbol(&row, Some(&library)).expect("the block's symbol");
    assert_eq!(
        novo_terminals::configurator::def_of_symbol_id(&symbol.id),
        Some(def.id)
    );
}

#[test]
fn the_terminals_drawer_draws_with_the_custom_button() {
    let (_dir, mut d) = drive();
    d.app
        .toggle_drawer(crate::app::workbench::Drawer::Terminals);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(
        d.app.wb.drawer,
        Some(crate::app::workbench::Drawer::Terminals)
    );
}
