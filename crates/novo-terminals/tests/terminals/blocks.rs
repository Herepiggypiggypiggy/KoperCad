//! Multi-position blocks in the strip editor and on the connection screen.

use super::*;
use novo_core::{BlockLevel, BlockShape, TerminalBlockDef, TerminalBlockId};

fn def(name: &str, shape: BlockShape, levels: Vec<BlockLevel>) -> TerminalBlockDef {
    TerminalBlockDef {
        id: TerminalBlockId(0),
        name: name.into(),
        shape,
        part: None,
        levels,
    }
}

fn comb() -> TerminalBlockDef {
    def("Comb 8", BlockShape::Comb, vec![BlockLevel::new("", 1, 7)])
}

fn stack() -> TerminalBlockDef {
    def(
        "Stack 5",
        BlockShape::Stack,
        ["L1", "L2", "L3", "N", "PE"]
            .into_iter()
            .map(|l| BlockLevel::new(l, 1, 3))
            .collect(),
    )
}

/// A strip -X5 with an ordinary terminal 1, a comb 2 and a stack 3.
fn strip_with_blocks() -> (Document, DeviceId) {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Draw", |tx| {
            let strip = tx.add_terminal_strip(tag("-X5"))?;
            tx.add_terminal(strip, "1")?;
            let b = tx.add_terminal(strip, "2")?;
            let c = tx.add_terminal(strip, "3")?;
            let comb = tx.add_block_def(comb())?;
            let stack = tx.add_block_def(stack())?;
            tx.set_terminal_block(b, Some(comb), 1)?;
            tx.set_terminal_block(c, Some(stack), 1)?;
            Ok(strip)
        })
        .unwrap();
    (doc, strip)
}

#[test]
fn a_block_is_one_row_that_says_what_it_is() {
    let (doc, strip) = strip_with_blocks();
    let view = strip_view(doc.project(), strip);
    assert_eq!(view.rows.len(), 3);
    assert!(view.rows[0].block.is_none());
    let comb = view.rows[1].block.as_ref().unwrap();
    assert_eq!(comb.label, "Comb: 1 in, 7 out (a to g)");
    assert_eq!((comb.shape, comb.pins), (BlockShape::Comb, 8));
    let stack = view.rows[2].block.as_ref().unwrap();
    assert_eq!(stack.label, "Stack: L1 L2 L3 N PE");
    assert_eq!((stack.levels.len(), stack.pins), (5, 20));
}

#[test]
fn a_terminal_whose_definition_was_freed_shows_as_ordinary() {
    let (mut doc, strip) = strip_with_blocks();
    let t = doc.project().terminals_of_strip(strip)[1].id;
    doc.transact("Free", |tx| {
        tx.set_terminal_block(t, None, 1)?;
        tx.remove_block_def(TerminalBlockId(1))
    })
    .unwrap();
    let view = strip_view(doc.project(), strip);
    assert!(view.rows[1].block.is_none());
    assert!(view.rows[2].block.is_some());
}

#[test]
fn the_screen_gets_a_block_column_only_when_a_block_is_on_the_strip() {
    let (doc, strip) = strip_with_blocks();
    let text = screen(doc.project(), strip).to_text();
    assert!(text.contains("Block"), "{text}");
    assert!(text.contains("Comb: 1 in, 7 out (a to g)"), "{text}");
    let mut plain = Document::default();
    let (s, _) = plain
        .transact("Draw", |tx| {
            let s = tx.add_terminal_strip(tag("-X1"))?;
            tx.add_terminal(s, "1")?;
            Ok(s)
        })
        .unwrap();
    assert!(!screen(plain.project(), s).to_text().contains("Block"));
}

#[test]
fn reordering_moves_a_block_as_one_row_and_undo_restores_it() {
    let (mut doc, strip) = strip_with_blocks();
    let ids: Vec<_> = doc
        .project()
        .terminals_of_strip(strip)
        .iter()
        .map(|t| t.id)
        .collect();
    doc.transact("Order", |tx| reorder(tx, strip, &[ids[2], ids[0], ids[1]]))
        .unwrap();
    let view = strip_view(doc.project(), strip);
    let shapes: Vec<_> = view
        .rows
        .iter()
        .map(|r| r.block.as_ref().map(|b| b.shape))
        .collect();
    assert_eq!(
        shapes,
        [Some(BlockShape::Stack), None, Some(BlockShape::Comb)]
    );
    doc.undo().unwrap();
    let view = strip_view(doc.project(), strip);
    assert!(view.rows[0].block.is_none());
}

#[test]
fn renumbering_and_renaming_keep_the_blocks() {
    let (mut doc, strip) = strip_with_blocks();
    doc.transact("Rename", |tx| rename(tx, strip, "2", "20").map(|_| ()))
        .unwrap();
    doc.transact("Renumber", |tx| renumber(tx, strip)).unwrap();
    let view = strip_view(doc.project(), strip);
    assert_eq!(view.rows.iter().filter(|r| r.block.is_some()).count(), 2);
}

#[test]
fn pins_are_named_by_the_symbol_contract() {
    let (doc, strip) = strip_with_blocks();
    let view = strip_view(doc.project(), strip);
    let comb = &view.rows[1].block.as_ref().unwrap().pin_names[0];
    assert_eq!(comb.feed, "1");
    assert_eq!(comb.outputs.first().unwrap(), "1a");
    assert_eq!(comb.outputs.len(), 7);
    let stack = &view.rows[2].block.as_ref().unwrap().pin_names;
    assert_eq!(stack[1].feed, "L2");
    assert_eq!(stack[1].outputs, ["L2.a", "L2.b", "L2.c"]);
}

#[test]
fn a_chain_has_clamp_numbers_and_no_feed() {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Draw", |tx| {
            let strip = tx.add_terminal_strip(tag("-X6"))?;
            let t = tx.add_terminal(strip, "1")?;
            let id = tx.add_block_def(def(
                "Chain 4",
                BlockShape::Chain,
                vec![BlockLevel::new("", 0, 4)],
            ))?;
            tx.set_terminal_block(t, Some(id), 4)?;
            Ok(strip)
        })
        .unwrap();
    let b = strip_view(doc.project(), strip).rows[0]
        .block
        .clone()
        .unwrap();
    assert_eq!(b.label, "Chain: 4 clamps");
    assert_eq!(b.pin_names[0].feed, "");
    assert_eq!(b.pin_names[0].outputs, ["1", "2", "3", "4"]);
}

#[test]
fn clamps_of_a_multi_position_article_show_the_block_they_are_bought_in() {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Draw", |tx| {
            let strip = tx.add_terminal_strip(tag("-X7"))?;
            let part = tx.add_part("ACME", "UT 3-pos")?;
            tx.set_property(part, POSITIONS_KEY, Some(Value::Int(3)))?;
            let mut style = strip_style(tx.project(), strip, Default::default());
            style.part = Some(part);
            set_strip_style(tx, strip, Default::default(), &style)?;
            for n in ["1", "2", "3", "4"] {
                let t = tx.add_terminal(strip, n)?;
                tx.update::<novo_core::Terminal>(t, |t| t.jumper = Some(1))?;
            }
            Ok(strip)
        })
        .unwrap();
    let view = strip_view(doc.project(), strip);
    let p = |i: usize| view.rows[i].physical.clone().unwrap();
    assert_eq!(
        (p(0).designation.as_str(), p(0).clamps, p(0).partial),
        ("1-3", 3, false)
    );
    assert_eq!(
        (p(3).designation.as_str(), p(3).clamps, p(3).partial),
        ("4", 1, true)
    );
    let text = screen(doc.project(), strip).to_text();
    assert!(text.contains("3 positions: clamps 1-3"), "{text}");
    assert!(text.contains("(1 of 3 clamps, rounds up)"), "{text}");
}

#[test]
fn a_block_record_is_not_also_shown_as_a_run_of_clamps() {
    let (doc, strip) = strip_with_blocks();
    let view = strip_view(doc.project(), strip);
    assert!(view.rows.iter().all(|r| r.physical.is_none()));
}
