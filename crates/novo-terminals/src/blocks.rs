//! Physical terminal blocks: what a strip is bought and counted as.
//!
//! The schematic and the netlist see one record per clamp. A real strip is
//! built from blocks: a 3 or 4 position terminal, a comb, a stacked block
//! is one article and one device. Reports (bill of materials, terminal
//! plan, labels) count these blocks, never the clamps.
//!
//! Rules (handoff `terminal-block-qol/MODEL.md`):
//!
//! - An article states how many positions it has with the part property
//!   [`POSITIONS_KEY`] (a whole number, default 1).
//! - Consecutive clamps of one strip that sit in the same jumper group (one
//!   potential) and share one article are cut into blocks of that many
//!   positions, in strip order. A last block with fewer clamps than the
//!   article has positions still counts as one block and is flagged
//!   [`Block::partial`], so the order is rounded up and the user is told.
//! - A clamp outside a jumper group, or of a one position article, is one
//!   block of its own.
//! - A record built as a bar with several positions (`Terminal.positions`),
//!   a comb or a stack (`Terminal.block`, a `TerminalBlockDef`) is one block
//!   by itself, whatever its jumper group: all its pins are one device. Its
//!   article is the record's own part, else the part of its definition,
//!   else the strip's.
//!
//! Nothing here changes the model: the blocks are derived on demand.

use novo_core::{
    BlockShape, DeviceId, PartId, Project, Terminal, TerminalBlockId, TerminalId, Value,
};

/// The part property that holds the number of positions of the article.
pub const POSITIONS_KEY: &str = "positions";

/// The largest block the counting accepts; bigger values are read as 1.
pub const MAX_POSITIONS: u32 = 64;

/// One physical block on a strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub strip: DeviceId,
    /// The clamps the block carries, in strip order.
    pub terminals: Vec<TerminalId>,
    /// The article, when the clamps have one.
    pub part: Option<PartId>,
    /// Positions of the article (1 when it does not say).
    pub positions: u32,
    /// The block has fewer clamps than the article has positions.
    pub partial: bool,
    /// The shape when the record is built from a definition (or a bar with
    /// several positions); `None` for ordinary clamps.
    pub shape: Option<BlockShape>,
    /// The definition the record uses, if any.
    pub def: Option<TerminalBlockId>,
    /// The block is one record that carries all its pins (bar with
    /// positions, comb, stack); such a block never takes neighbours.
    pub single: bool,
}

impl Block {
    /// A one-word designation: `1`, or `1-3` for the first and last clamp.
    pub fn designation(&self, project: &Project) -> String {
        let name = |id: &TerminalId| project.terminal(*id).map(|t| t.name.clone());
        match (
            self.terminals.first().and_then(name),
            self.terminals.last().and_then(name),
        ) {
            (Some(a), Some(b)) if self.terminals.len() > 1 => format!("{a}-{b}"),
            (Some(a), _) => a,
            _ => String::new(),
        }
    }
}

/// Positions an article has: its [`POSITIONS_KEY`], at least 1.
pub fn article_positions(project: &Project, part: PartId) -> u32 {
    let Some(part) = project.part(part) else {
        return 1;
    };
    match part.properties.get(POSITIONS_KEY) {
        Some(Value::Int(n)) if (1..=i64::from(MAX_POSITIONS)).contains(n) => *n as u32,
        Some(Value::Float(f))
            if f.fract() == 0.0 && (1.0..=f64::from(MAX_POSITIONS)).contains(f) =>
        {
            *f as u32
        }
        Some(Value::Text(t)) => t
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=MAX_POSITIONS).contains(n))
            .unwrap_or(1),
        _ => 1,
    }
}

/// The physical blocks of a strip, in strip order.
pub fn blocks(project: &Project, strip: DeviceId) -> Vec<Block> {
    let defs = project.block_defs();
    let mut out: Vec<Block> = Vec::new();
    let mut last_group: Option<u32> = None;
    for t in project.terminals_of_strip(strip) {
        let def = t.block.and_then(|id| defs.iter().find(|d| d.id == id));
        // The record's own article, else its definition's, else the strip's
        // default for the kind.
        let part = t
            .part
            .filter(|&p| project.part(p).is_some())
            .or_else(|| {
                def.and_then(|d| d.part)
                    .filter(|&p| project.part(p).is_some())
            })
            .or_else(|| crate::terminal_part(project, t.id));
        let shape = def.map(|d| d.shape);
        // Bars with several positions, combs and stacks are one device each.
        let standalone = !(matches!(shape, Some(BlockShape::Chain) | None) && t.positions == 1);
        if standalone {
            out.push(Block {
                strip,
                terminals: vec![t.id],
                part,
                positions: pins_of(t, def),
                partial: false,
                shape: shape.or(Some(BlockShape::Bar)),
                def: t.block,
                single: true,
            });
            last_group = None;
            continue;
        }
        let mut positions = part.map_or(1, |p| article_positions(project, p));
        if let Some(d) = def.filter(|d| d.shape == BlockShape::Chain) {
            positions = positions.max(u32::from(d.levels[0].outputs));
        }
        let joins = t.jumper.is_some()
            && t.jumper == last_group
            && out.last().is_some_and(|b| {
                !b.single
                    && b.part == part
                    && b.positions > 1
                    && (b.terminals.len() as u32) < b.positions
            });
        if joins {
            out.last_mut().expect("open block").terminals.push(t.id);
        } else {
            out.push(Block {
                strip,
                terminals: vec![t.id],
                part,
                positions,
                partial: false,
                shape,
                def: t.block,
                single: false,
            });
        }
        last_group = t.jumper;
    }
    for b in &mut out {
        b.partial = !b.single && b.positions > 1 && (b.terminals.len() as u32) < b.positions;
    }
    out
}

/// Pins of a standalone record: its positions for a bar, every pin of the
/// definition for a comb or stack.
fn pins_of(t: &Terminal, def: Option<&novo_core::TerminalBlockDef>) -> u32 {
    match def {
        Some(d) if matches!(d.shape, BlockShape::Comb | BlockShape::Stack) => d.pin_count() as u32,
        _ => u32::from(t.positions).max(1),
    }
}

/// The block a clamp belongs to.
pub fn block_of(project: &Project, terminal: TerminalId) -> Option<Block> {
    let strip = project.terminal(terminal)?.strip;
    blocks(project, strip)
        .into_iter()
        .find(|b| b.terminals.contains(&terminal))
}
