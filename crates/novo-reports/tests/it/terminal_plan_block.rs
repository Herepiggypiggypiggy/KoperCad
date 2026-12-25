//! The terminal diagram (terminal plan) has a Block column that says what a
//! multi-position terminal is built as (issue 2667, strip editor lane).

use novo_core::Project;
use novo_reports::{Cell, Report, TerminalDiagram};

const SHAPES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../qa/fixtures/terminal-block-shapes.novo"
);

fn block_cells(p: &Project) -> Vec<String> {
    let out = TerminalDiagram.generate(p);
    let mut cells = Vec::new();
    for section in &out.sections {
        let at = section
            .columns
            .iter()
            .position(|c| c.key == "block")
            .expect("a Block column");
        for row in &section.rows {
            if let Cell::Text(t) = &row.cells[at]
                && !t.is_empty()
            {
                cells.push(t.clone());
            }
        }
    }
    cells
}

#[test]
fn the_terminal_plan_names_the_block_of_each_multi_position_terminal() {
    let p = novo_storage::ProjectFile::read(SHAPES).expect("fixture file");
    let cells = block_cells(&p);
    assert!(
        cells.iter().any(|c| c.starts_with("Comb:")),
        "no comb in {cells:?}"
    );
    assert!(
        cells.iter().any(|c| c.starts_with("Stack:")),
        "no stack in {cells:?}"
    );
}

#[test]
fn a_strip_without_blocks_has_an_empty_block_column() {
    let mut p = Project::new("plain");
    p.transact("strip", |tx| {
        let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
        tx.add_terminal(strip, "1")?;
        Ok(())
    })
    .unwrap();
    assert!(block_cells(&p).is_empty());
}
