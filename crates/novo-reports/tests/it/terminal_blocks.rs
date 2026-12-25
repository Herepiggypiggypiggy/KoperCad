//! Multi-position terminals are counted as physical blocks (issue 2667):
//! a 3 or 4 position terminal is one article in the bill of materials.

use novo_core::{
    BlockLevel, BlockShape, DeviceId, DeviceTag, PartId, Project, TerminalBlockDef,
    TerminalBlockId, TerminalId, Value,
};
use novo_reports::{BillOfMaterials, Cell, Report};
use novo_terminals::{POSITIONS_KEY, blocks, set_jumper, set_strip_style, strip_style};

struct Fix {
    p: Project,
    strip: DeviceId,
    t: Vec<TerminalId>,
}

/// A strip of `n` clamps, article with `positions` positions.
fn fixture(n: usize, positions: Option<i64>) -> Fix {
    let mut p = Project::new("t");
    let ((strip, t), _) = p
        .transact("strip", |tx| {
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
            let part = tx.add_part("Phoenix", "3044076")?;
            if let Some(n) = positions {
                tx.set_property(part, POSITIONS_KEY, Some(Value::Int(n)))?;
            }
            let mut style = strip_style(tx.project(), strip, Default::default());
            style.part = Some(part);
            set_strip_style(tx, strip, Default::default(), &style)?;
            let mut t = Vec::new();
            for i in 0..n {
                t.push(tx.add_terminal(strip, (i + 1).to_string())?);
            }
            Ok((strip, t))
        })
        .unwrap();
    Fix { p, strip, t }
}

fn bridge(f: &mut Fix, range: std::ops::Range<usize>, group: u32) {
    let ids: Vec<_> = f.t[range].to_vec();
    f.p.transact("bridge", |tx| set_jumper(tx, &ids, Some(group)))
        .unwrap();
}

fn bom_qty(p: &Project) -> Vec<i64> {
    let out = BillOfMaterials.generate(p);
    let parts = out.sections.iter().find(|s| s.key == "parts").unwrap();
    parts
        .rows
        .iter()
        .filter_map(|r| match r.cells[1] {
            Cell::Int(n) => Some(n),
            _ => None,
        })
        .collect()
}

fn sizes(f: &Fix) -> Vec<usize> {
    blocks(&f.p, f.strip)
        .iter()
        .map(|b| b.terminals.len())
        .collect()
}

#[test]
fn one_position_article_counts_every_clamp() {
    let f = fixture(5, None);
    assert_eq!(bom_qty(&f.p), vec![5]);
    assert_eq!(sizes(&f), vec![1; 5]);
}

#[test]
fn bridged_clamps_of_a_three_position_article_are_one_block() {
    let mut f = fixture(3, Some(3));
    bridge(&mut f, 0..3, 1);
    assert_eq!(sizes(&f), vec![3]);
    assert_eq!(bom_qty(&f.p), vec![1]);
    assert!(!blocks(&f.p, f.strip)[0].partial);
}

#[test]
fn a_remainder_rounds_up_and_is_flagged() {
    let mut f = fixture(5, Some(3));
    bridge(&mut f, 0..5, 1);
    assert_eq!(sizes(&f), vec![3, 2]);
    assert_eq!(bom_qty(&f.p), vec![2]);
    let b = blocks(&f.p, f.strip);
    assert!(!b[0].partial && b[1].partial);
}

#[test]
fn unbridged_clamps_stay_separate_blocks() {
    let f = fixture(4, Some(4));
    assert_eq!(sizes(&f), vec![1; 4]);
    assert_eq!(bom_qty(&f.p), vec![4]);
}

#[test]
fn two_groups_next_to_each_other_do_not_merge() {
    let mut f = fixture(6, Some(3));
    bridge(&mut f, 0..3, 1);
    bridge(&mut f, 3..6, 2);
    assert_eq!(sizes(&f), vec![3, 3]);
    assert_eq!(bom_qty(&f.p), vec![2]);
}

#[test]
fn designation_names_first_and_last_clamp() {
    let mut f = fixture(4, Some(4));
    bridge(&mut f, 0..4, 1);
    let b = &blocks(&f.p, f.strip)[0];
    assert_eq!(b.designation(&f.p), "1-4");
}

#[test]
fn nonsense_positions_read_as_one() {
    for v in [0, -3, 500] {
        let mut f = fixture(3, Some(v));
        bridge(&mut f, 0..3, 1);
        assert_eq!(sizes(&f), vec![1; 3], "positions {v}");
    }
}

// ---- The QA fixture (qa/fixtures/terminal-blocks.novo) ----

/// -X1 with eight clamps of one 3 position article: 1-3 and 4-6 bridged,
/// 7 and 8 loose. Blocks: two of three, two single, four in all.
fn qa_fixture() -> Fix {
    let mut f = fixture(8, Some(3));
    bridge(&mut f, 0..3, 1);
    bridge(&mut f, 3..6, 2);
    f
}

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../qa/fixtures/terminal-blocks.novo"
);

#[test]
fn qa_fixture_counts_four_blocks_for_eight_clamps() {
    let f = qa_fixture();
    assert_eq!(sizes(&f), vec![3, 3, 1, 1]);
    assert_eq!(bom_qty(&f.p), vec![4]);
}

/// The committed fixture still holds what the scenario expects.
#[test]
fn committed_qa_fixture_is_current() {
    let p = novo_storage::ProjectFile::read(FIXTURE).expect("fixture file");
    assert_eq!(bom_qty(&p), vec![4]);
    let out = BillOfMaterials.generate(&p);
    let parts = out.sections.iter().find(|s| s.key == "parts").unwrap();
    let used = format!("{:?}", parts.rows[0].cells[7]);
    assert!(
        used.contains("-X1:1-3") && used.contains("-X1:4-6"),
        "{used}"
    );
}

/// Regenerates the fixture: `WRITE_FIXTURE=1 cargo test -p novo-reports --test terminal_blocks write_qa_fixture`.
#[test]
fn write_qa_fixture() {
    if std::env::var_os("WRITE_FIXTURE").is_none() {
        return;
    }
    let _ = std::fs::remove_file(FIXTURE);
    novo_storage::ProjectFile::create(FIXTURE, &qa_fixture().p).unwrap();
}

// ---- Model shapes: bar with positions, comb, stack, chain definition ----

fn def(shape: BlockShape, levels: Vec<BlockLevel>, part: Option<PartId>) -> TerminalBlockDef {
    TerminalBlockDef {
        id: TerminalBlockId(0),
        name: format!("{shape:?}"),
        shape,
        part,
        levels,
    }
}

/// Gives clamp `i` a definition and a number of positions.
fn build(f: &mut Fix, i: usize, d: TerminalBlockDef, positions: u8) {
    let t = f.t[i];
    f.p.transact("block", |tx| {
        let id = tx.add_block_def(d)?;
        tx.set_terminal_block(t, Some(id), positions)
    })
    .unwrap();
}

#[test]
fn a_bar_with_positions_is_one_block_whatever_its_jumper() {
    let mut f = fixture(3, None);
    f.p.transact("bar", |tx| tx.set_terminal_block(f.t[1], None, 4))
        .unwrap();
    bridge(&mut f, 0..3, 1);
    assert_eq!(sizes(&f), vec![1, 1, 1]);
    let b = blocks(&f.p, f.strip);
    assert_eq!(b[1].positions, 4);
    assert!(b.iter().all(|b| !b.partial));
    assert_eq!(bom_qty(&f.p), vec![3]);
}

#[test]
fn a_comb_counts_once_with_all_its_pins() {
    let mut f = fixture(2, None);
    build(
        &mut f,
        0,
        def(BlockShape::Comb, vec![BlockLevel::new("", 1, 7)], None),
        7,
    );
    let b = blocks(&f.p, f.strip);
    assert_eq!(b.len(), 2);
    assert_eq!(b[0].shape, Some(BlockShape::Comb));
    assert_eq!(b[0].positions, 8);
    assert_eq!(bom_qty(&f.p), vec![2]);
}

#[test]
fn a_five_level_stack_is_one_device_with_the_article_of_its_definition() {
    let mut p = Project::new("t");
    let (strip, t, part) = p
        .transact("strip", |tx| {
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X2")?)?;
            let part = tx.add_part("Wago", "2002-3201")?;
            let t = tx.add_terminal(strip, "1")?;
            Ok((strip, t, part))
        })
        .unwrap()
        .0;
    let levels = ["L1", "L2", "L3", "N", "PE"]
        .into_iter()
        .map(|l| BlockLevel::new(l, 1, 2))
        .collect();
    p.transact("stack", |tx| {
        let id = tx.add_block_def(def(BlockShape::Stack, levels, Some(part)))?;
        tx.set_terminal_block(t, Some(id), 1)
    })
    .unwrap();
    let b = blocks(&p, strip);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].part, Some(part));
    assert_eq!(b[0].positions, 15);
    assert_eq!(bom_qty(&p), vec![1]);
}

#[test]
fn a_chain_definition_sets_the_block_size_without_a_part_property() {
    let mut f = fixture(4, None);
    build(
        &mut f,
        0,
        def(BlockShape::Chain, vec![BlockLevel::new("", 0, 2)], None),
        1,
    );
    f.p.transact("chain", |tx| {
        let id = TerminalBlockId(1);
        for &t in &f.t[1..4] {
            tx.set_terminal_block(t, Some(id), 1)?;
        }
        Ok(())
    })
    .unwrap();
    bridge(&mut f, 0..4, 1);
    assert_eq!(sizes(&f), vec![2, 2]);
    assert_eq!(bom_qty(&f.p), vec![2]);
}

// ---- The QA fixture for the model shapes (qa/fixtures/terminal-block-shapes.novo) ----

/// -X1: three bridged comb records (article of 3 positions, still three
/// blocks), a four position bar, and a stack whose definition names its
/// own article.
fn qa_shapes() -> Project {
    let mut f = fixture(5, Some(3));
    let comb = def(BlockShape::Comb, vec![BlockLevel::new("", 1, 7)], None);
    f.p.transact("shapes", |tx| {
        let comb_id = tx.add_block_def(comb)?;
        for &t in &f.t[0..3] {
            tx.set_terminal_block(t, Some(comb_id), 7)?;
        }
        tx.set_terminal_block(f.t[3], None, 4)?;
        let own = tx.add_part("Wago", "2002-3201")?;
        let levels = ["L1", "L2", "L3", "N", "PE"]
            .into_iter()
            .map(|l| BlockLevel::new(l, 1, 2))
            .collect();
        let stack_id = tx.add_block_def(def(BlockShape::Stack, levels, Some(own)))?;
        tx.set_terminal_block(f.t[4], Some(stack_id), 1)
    })
    .unwrap();
    bridge(&mut f, 0..3, 1);
    f.p
}

const SHAPES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../qa/fixtures/terminal-block-shapes.novo"
);

#[test]
fn shapes_fixture_counts_five_blocks_in_two_articles() {
    assert_eq!(bom_qty(&qa_shapes()), vec![4, 1]);
}

#[test]
fn committed_shapes_fixture_is_current() {
    let p = novo_storage::ProjectFile::read(SHAPES).expect("fixture file");
    assert_eq!(bom_qty(&p), vec![4, 1]);
}

/// `WRITE_FIXTURE=1 cargo test -p novo-reports --test terminal_blocks write_shapes_fixture`.
#[test]
fn write_shapes_fixture() {
    if std::env::var_os("WRITE_FIXTURE").is_none() {
        return;
    }
    let _ = std::fs::remove_file(SHAPES);
    novo_storage::ProjectFile::create(SHAPES, &qa_shapes()).unwrap();
}

// ---- distribution view (alternate report, issue 2667) ----

use novo_reports::TerminalDistribution;

fn dist_rows(p: &Project) -> Vec<Vec<String>> {
    let out = TerminalDistribution.generate(p);
    let section = out.sections.iter().find(|s| s.key == "-X1").expect("strip");
    section
        .rows
        .iter()
        .map(|r| {
            r.cells
                .iter()
                .map(|c| match c {
                    Cell::Text(t) => t.clone(),
                    Cell::Int(n) => n.to_string(),
                    _ => String::new(),
                })
                .collect()
        })
        .collect()
}

#[test]
fn distribution_lists_blocks_with_positions_used_and_free() {
    let mut f = fixture(5, Some(3));
    bridge(&mut f, 0..5, 1);
    let rows = dist_rows(&f.p);
    assert_eq!(rows.len(), 2, "two physical blocks, as in the BOM");
    // positions, used, free (spare clamps carry nothing)
    assert_eq!(&rows[0][1..3], ["1-3", "chain"]);
    assert_eq!(&rows[0][4..7], ["3", "0", "3"]);
    assert_eq!(&rows[1][4..7], ["3", "0", "3"]);
    assert!(rows[1][10].contains("positions fitted"), "{:?}", rows[1]);
    assert_eq!(rows[0][3], "3044076");
}

#[test]
fn distribution_has_an_overview_per_potential_and_agrees_with_the_bom() {
    let mut f = fixture(6, Some(3));
    bridge(&mut f, 0..3, 1);
    bridge(&mut f, 3..6, 2);
    let out = TerminalDistribution.generate(&f.p);
    assert_eq!(out.sections[0].key, "overview");
    let blocks: i64 = out.sections[0]
        .rows
        .iter()
        .map(|r| match r.cells[1] {
            Cell::Int(n) => n,
            _ => 0,
        })
        .sum();
    assert_eq!(blocks, bom_qty(&f.p).iter().sum::<i64>());
}

#[test]
fn an_empty_project_gives_an_empty_overview_only() {
    let p = Project::new("t");
    let out = TerminalDistribution.generate(&p);
    assert_eq!(out.sections.len(), 1);
    assert!(out.sections[0].rows.is_empty());
}
