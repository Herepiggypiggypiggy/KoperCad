//! Multi-position terminal blocks: how a terminal is built and drawn.
//!
//! A block definition says what shape a terminal has (a bar with N pins, a
//! chain of clamps, a distribution comb, a stack of potential levels) and
//! what its levels carry. The electrical truth stays in the netlist; this
//! only describes the physical block, so reports can count blocks and the
//! editor can draw them.
//!
//! Definitions are kept in the project info properties under
//! [`BLOCK_DEFS_KEY`], so they are saved with the file, change through one
//! undo step and need no schema change. An ordinary terminal has no block
//! and one position.

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::entity::Terminal;
use crate::{ModelError, PartId, PotentialKind, Project, Result, TerminalId, Tx, Value};

/// The project info property that holds the block definitions (JSON text).
pub const BLOCK_DEFS_KEY: &str = "terminals.block_defs";

/// Most outputs on one level, and most levels in one stack.
pub const MAX_OUTPUTS: u8 = 16;
pub const MAX_LEVELS: usize = 8;

/// Id of a block definition, unique in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TerminalBlockId(pub u64);

/// How the block is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockShape {
    /// One terminal, one bar, N pins on one side and one on the other.
    #[default]
    Bar,
    /// N clamps in a row on one line with the bridge marked in the middle.
    /// Electrically one jumper group of N records.
    Chain,
    /// One feed and up to 16 lettered outputs (a to g by default).
    Comb,
    /// Several potential levels (L1 L2 L3 N PE) in one device.
    Stack,
}

/// One level of a block: a potential and its pins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockLevel {
    /// `L1`, `N`, `PE`; empty for a single-level block.
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential: Option<PotentialKind>,
    /// Display colour (red, green, blue).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<[u8; 3]>,
    /// Feed pins on this level.
    pub inputs: u8,
    /// Output pins on this level.
    pub outputs: u8,
}

impl BlockLevel {
    pub fn new(label: impl Into<String>, inputs: u8, outputs: u8) -> Self {
        BlockLevel {
            label: label.into(),
            potential: None,
            colour: None,
            inputs,
            outputs,
        }
    }
}

/// A block definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalBlockDef {
    pub id: TerminalBlockId,
    pub name: String,
    pub shape: BlockShape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<PartId>,
    pub levels: Vec<BlockLevel>,
}

impl TerminalBlockDef {
    /// Physical clamps the block offers: inputs plus outputs of all levels.
    pub fn pin_count(&self) -> usize {
        self.levels
            .iter()
            .map(|l| usize::from(l.inputs) + usize::from(l.outputs))
            .sum()
    }

    /// Whether the definition is consistent with its shape.
    pub fn check(&self) -> Result<()> {
        let bad = |what: &str| {
            Err(ModelError::Refused {
                what: "Terminal block".into(),
                reason: format!("{}: {what}", self.name),
            })
        };
        if self.name.trim().is_empty() {
            return bad("needs a name");
        }
        match self.shape {
            BlockShape::Stack => {
                if !(2..=MAX_LEVELS).contains(&self.levels.len()) {
                    return bad("a stack has 2 to 8 levels");
                }
            }
            _ => {
                if self.levels.len() != 1 {
                    return bad("this shape has exactly one level");
                }
            }
        }
        for l in &self.levels {
            if l.outputs == 0 || l.outputs > MAX_OUTPUTS {
                return bad("outputs per level are 1 to 16");
            }
            if l.inputs > MAX_OUTPUTS {
                return bad("inputs per level are 0 to 16");
            }
            if self.shape == BlockShape::Comb && l.inputs != 1 {
                return bad("a comb has one feed");
            }
        }
        if self.shape == BlockShape::Chain && self.levels[0].outputs < 2 {
            return bad("a chain has at least 2 clamps");
        }
        Ok(())
    }
}

impl Project {
    /// The block definitions of the project, in id order.
    pub fn block_defs(&self) -> Vec<TerminalBlockDef> {
        let Some(Value::Text(text)) = self.info().properties.get(BLOCK_DEFS_KEY) else {
            return Vec::new();
        };
        let mut defs: Vec<TerminalBlockDef> = serde_json::from_str(text).unwrap_or_default();
        defs.sort_by_key(|d| d.id);
        defs
    }

    pub fn block_def(&self, id: TerminalBlockId) -> Option<TerminalBlockDef> {
        self.block_defs().into_iter().find(|d| d.id == id)
    }

    /// Terminals that use a definition.
    pub fn terminals_with_block(&self, id: TerminalBlockId) -> Vec<TerminalId> {
        self.terminals()
            .filter(|t| t.block == Some(id))
            .map(|t| t.id)
            .collect()
    }
}

impl Tx<'_> {
    fn write_block_defs(&mut self, defs: &[TerminalBlockDef]) -> Result<()> {
        let mut info = self.project().info().clone();
        if defs.is_empty() {
            info.properties.remove(BLOCK_DEFS_KEY);
        } else {
            let text =
                serde_json::to_string(defs).map_err(|e| ModelError::Format(e.to_string()))?;
            info.properties
                .insert(BLOCK_DEFS_KEY.into(), Value::Text(text));
        }
        self.execute(Command::SetProjectInfo { info }).map(|_| ())
    }

    /// Adds a definition; its `id` is replaced by the next free one.
    pub fn add_block_def(&mut self, mut def: TerminalBlockDef) -> Result<TerminalBlockId> {
        def.check()?;
        let mut defs = self.project().block_defs();
        let id = TerminalBlockId(defs.iter().map(|d| d.id.0).max().map_or(1, |m| m + 1));
        def.id = id;
        defs.push(def);
        self.write_block_defs(&defs)?;
        Ok(id)
    }

    /// Replaces a definition (same id). Terminals keep pointing at it.
    pub fn update_block_def(&mut self, def: TerminalBlockDef) -> Result<()> {
        def.check()?;
        let mut defs = self.project().block_defs();
        let Some(slot) = defs.iter_mut().find(|d| d.id == def.id) else {
            return Err(ModelError::Format(format!(
                "no block definition {}",
                def.id.0
            )));
        };
        *slot = def;
        self.write_block_defs(&defs)
    }

    /// Removes a definition; refused while a terminal uses it.
    pub fn remove_block_def(&mut self, id: TerminalBlockId) -> Result<()> {
        if !self.project().terminals_with_block(id).is_empty() {
            return Err(ModelError::Format(
                "A terminal still uses this block definition".into(),
            ));
        }
        let mut defs = self.project().block_defs();
        defs.retain(|d| d.id != id);
        self.write_block_defs(&defs)
    }

    /// Gives a terminal a block and a position count (or none). Positions
    /// are 1 to 16 and, for a definition, must fit its first level.
    pub fn set_terminal_block(
        &mut self,
        terminal: TerminalId,
        block: Option<TerminalBlockId>,
        positions: u8,
    ) -> Result<()> {
        if positions == 0 || positions > MAX_OUTPUTS {
            return Err(ModelError::Refused {
                what: "Positions".into(),
                reason: "1 to 16".into(),
            });
        }
        if let Some(id) = block
            && self.project().block_def(id).is_none()
        {
            return Err(ModelError::Format(format!("no block definition {}", id.0)));
        }
        self.update::<Terminal>(terminal, |t| {
            t.block = block;
            t.positions = positions;
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeviceTag, Document};

    fn comb(outputs: u8) -> TerminalBlockDef {
        TerminalBlockDef {
            id: TerminalBlockId(0),
            name: "Comb".into(),
            shape: BlockShape::Comb,
            part: None,
            levels: vec![BlockLevel::new("", 1, outputs)],
        }
    }

    fn stack() -> TerminalBlockDef {
        TerminalBlockDef {
            id: TerminalBlockId(0),
            name: "Stack".into(),
            shape: BlockShape::Stack,
            part: None,
            levels: ["L1", "L2", "L3", "N", "PE"]
                .into_iter()
                .map(|l| BlockLevel::new(l, 1, 3))
                .collect(),
        }
    }

    #[test]
    fn definitions_are_saved_in_the_project_and_undo_with_one_step() {
        let mut doc = Document::default();
        let (id, _) = doc.transact("Add", |tx| tx.add_block_def(comb(7))).unwrap();
        assert_eq!(id, TerminalBlockId(1));
        assert_eq!(doc.project().block_def(id).unwrap().pin_count(), 8);
        let (second, _) = doc.transact("Add", |tx| tx.add_block_def(stack())).unwrap();
        assert_eq!(second, TerminalBlockId(2));
        assert_eq!(doc.project().block_defs().len(), 2);
        doc.undo().unwrap();
        assert_eq!(doc.project().block_defs().len(), 1);
    }

    #[test]
    fn bad_definitions_are_refused_and_change_nothing() {
        let mut doc = Document::default();
        for bad in [
            comb(0),
            comb(17),
            {
                let mut s = stack();
                s.levels.truncate(1);
                s
            },
            {
                let mut c = comb(4);
                c.levels[0].inputs = 2;
                c
            },
            {
                let mut c = comb(4);
                c.name = " ".into();
                c
            },
        ] {
            assert!(doc.transact("Add", |tx| tx.add_block_def(bad)).is_err());
        }
        assert!(doc.project().block_defs().is_empty());
        assert!(!doc.project().info().properties.contains_key(BLOCK_DEFS_KEY));
    }

    #[test]
    fn a_terminal_takes_a_block_and_the_definition_cannot_go_while_used() {
        let mut doc = Document::default();
        let ((id, t), _) = doc
            .transact("Draw", |tx| {
                let strip = tx.add_terminal_strip(DeviceTag::parse("-X5").unwrap())?;
                let t = tx.add_terminal(strip, "1")?;
                let id = tx.add_block_def(comb(7))?;
                tx.set_terminal_block(t, Some(id), 4)?;
                Ok((id, t))
            })
            .unwrap();
        let term = doc.project().terminal(t).unwrap();
        assert_eq!((term.block, term.positions), (Some(id), 4));
        assert!(
            doc.transact("Remove", |tx| tx.remove_block_def(id))
                .is_err()
        );
        assert!(
            doc.transact("Bad", |tx| tx.set_terminal_block(
                t,
                Some(TerminalBlockId(99)),
                2
            ))
            .is_err()
        );
        assert!(
            doc.transact("Bad", |tx| tx.set_terminal_block(t, None, 0))
                .is_err()
        );
        doc.transact("Free", |tx| {
            tx.set_terminal_block(t, None, 1)?;
            tx.remove_block_def(id)
        })
        .unwrap();
        assert!(doc.project().block_defs().is_empty());
    }

    #[test]
    fn an_ordinary_terminal_writes_nothing_new() {
        let mut doc = Document::default();
        let ((t,), _) = doc
            .transact("Draw", |tx| {
                let strip = tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())?;
                Ok((tx.add_terminal(strip, "1")?,))
            })
            .unwrap();
        let json = serde_json::to_string(doc.project().terminal(t).unwrap()).unwrap();
        assert!(!json.contains("positions") && !json.contains("block"));
        let back: Terminal = serde_json::from_str(&json).unwrap();
        assert_eq!((back.positions, back.block), (1, None));
    }
}
