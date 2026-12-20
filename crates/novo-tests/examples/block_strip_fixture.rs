//! Writes `qa/fixtures/block-strip.novo`: a strip -X5 with ordinary terminals and one of each
//! multi-position block (bar of 3, chain of 4, comb of 8, stack of 5 levels), for the strip editor
//! scenarios.
//!
//! `cargo run -p novo-tests --example block_strip_fixture -- qa/fixtures/block-strip.novo`

use novo_core::{
    BlockLevel, BlockShape, DeviceTag, Project, Terminal, TerminalBlockDef, TerminalBlockId,
    TerminalKind,
};

fn def(name: &str, shape: BlockShape, levels: Vec<BlockLevel>) -> TerminalBlockDef {
    TerminalBlockDef {
        id: TerminalBlockId(0),
        name: name.into(),
        shape,
        part: None,
        levels,
    }
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "block-strip.novo".into());
    let mut p = Project::new("Block strip");
    p.transact("setup", |tx| {
        let strip = tx.add_terminal_strip(DeviceTag::parse("-X5").unwrap())?;
        let bar = tx.add_block_def(def(
            "Bar 3",
            BlockShape::Bar,
            vec![BlockLevel::new("", 1, 3)],
        ))?;
        let chain = tx.add_block_def(def(
            "Chain 4",
            BlockShape::Chain,
            vec![BlockLevel::new("", 0, 4)],
        ))?;
        let comb = tx.add_block_def(def(
            "Comb 8",
            BlockShape::Comb,
            vec![BlockLevel::new("", 1, 7)],
        ))?;
        let stack = tx.add_block_def(def(
            "Stack 5",
            BlockShape::Stack,
            ["L1", "L2", "L3", "N", "PE"]
                .into_iter()
                .map(|l| BlockLevel::new(l, 1, 3))
                .collect(),
        ))?;
        let rows = [
            ("1", None, 1, TerminalKind::Feedthrough),
            ("2", Some(bar), 3, TerminalKind::Feedthrough),
            ("3", Some(chain), 4, TerminalKind::Feedthrough),
            ("4", Some(comb), 1, TerminalKind::Feedthrough),
            ("5", Some(stack), 1, TerminalKind::Feedthrough),
            ("6", None, 1, TerminalKind::ProtectiveEarth),
        ];
        for (i, (name, block, positions, kind)) in rows.into_iter().enumerate() {
            let t = tx.add_terminal(strip, name)?;
            tx.update::<Terminal>(t, |t| {
                t.kind = kind;
                t.order = i as i64;
            })?;
            if block.is_some() {
                tx.set_terminal_block(t, block, positions)?;
            }
        }
        Ok(())
    })
    .unwrap();
    novo_storage::ProjectFile::create(std::path::Path::new(&out), &p).expect("save");
    println!("wrote {out}");
}
