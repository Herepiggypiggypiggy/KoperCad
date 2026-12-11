//! The custom terminal configurator's model (Q, Terminal, 8 and the tap-Q
//! place surface): a draft of a [`TerminalBlockDef`] that the user shapes,
//! with presets, a shape-aware editing surface, plain-language problems, the
//! pin names the block will have, and one step to save it into the project.
//!
//! Pure: no UI. The window only calls these functions, so scripts and tests
//! get the same behaviour.

use novo_core::{
    BlockLevel, BlockShape, MAX_LEVELS, MAX_OUTPUTS, PartId, PotentialKind, Result,
    TerminalBlockDef, TerminalBlockId, TerminalId, Tx,
};

/// A ready-made starting point, in the order the picker lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Bar(u8),
    Chain(u8),
    /// Distribution comb with this many outputs (7 gives a to g).
    Comb(u8),
    /// L1 L2 L3 N PE.
    Stack5,
    /// An empty single-level block to build from.
    Custom,
}

/// Every preset the picker offers.
pub const PRESETS: [Preset; 10] = [
    Preset::Bar(2),
    Preset::Bar(3),
    Preset::Bar(4),
    Preset::Chain(2),
    Preset::Chain(3),
    Preset::Chain(4),
    Preset::Comb(7),
    Preset::Comb(4),
    Preset::Stack5,
    Preset::Custom,
];

/// Colours of the stack levels (IEC conductor colours on screen).
pub const COLOUR_L: [u8; 3] = [120, 80, 50];
pub const COLOUR_N: [u8; 3] = [60, 120, 220];
pub const COLOUR_PE: [u8; 3] = [90, 170, 70];

/// The letters a comb names its outputs with.
const LETTERS: &str = "abcdefghijklmnop";

impl Preset {
    /// The picker's short name.
    pub fn name(self) -> String {
        match self {
            Preset::Bar(n) => format!("Bar {n}"),
            Preset::Chain(n) => format!("Chain {n}"),
            Preset::Comb(n) => format!("Comb {n}"),
            Preset::Stack5 => "Stack L1 L2 L3 N PE".to_owned(),
            Preset::Custom => "Custom".to_owned(),
        }
    }

    /// The definition this preset stands for (id 0 until saved).
    pub fn def(self) -> TerminalBlockDef {
        let (shape, levels) = match self {
            Preset::Bar(n) => (BlockShape::Bar, vec![BlockLevel::new("", 1, n)]),
            Preset::Chain(n) => (BlockShape::Chain, vec![BlockLevel::new("", 1, n)]),
            Preset::Comb(n) => (BlockShape::Comb, vec![BlockLevel::new("", 1, n)]),
            Preset::Stack5 => (
                BlockShape::Stack,
                vec![
                    level("L1", PotentialKind::Line, COLOUR_L),
                    level("L2", PotentialKind::Line, COLOUR_L),
                    level("L3", PotentialKind::Line, COLOUR_L),
                    level("N", PotentialKind::Neutral, COLOUR_N),
                    level("PE", PotentialKind::ProtectiveEarth, COLOUR_PE),
                ],
            ),
            Preset::Custom => (BlockShape::Bar, vec![BlockLevel::new("", 1, 2)]),
        };
        TerminalBlockDef {
            id: TerminalBlockId(0),
            name: self.name(),
            shape,
            part: None,
            levels,
        }
    }
}

fn level(label: &str, potential: PotentialKind, colour: [u8; 3]) -> BlockLevel {
    BlockLevel {
        label: label.to_owned(),
        potential: Some(potential),
        colour: Some(colour),
        inputs: 1,
        outputs: 3,
    }
}

/// The definition being edited. `def.id` is 0 for a new block.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub def: TerminalBlockDef,
}

impl Draft {
    pub fn from_preset(preset: Preset) -> Self {
        Draft { def: preset.def() }
    }

    /// Edit a saved definition.
    pub fn from_def(def: TerminalBlockDef) -> Self {
        Draft { def }
    }

    pub fn is_new(&self) -> bool {
        self.def.id.0 == 0
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.def.name = name.into();
    }

    pub fn set_part(&mut self, part: Option<PartId>) {
        self.def.part = part;
    }

    /// Changes the shape and fixes the levels so the result is valid: single
    /// level shapes keep the first level, a comb gets one feed, a chain at
    /// least two clamps, a stack at least two levels.
    pub fn set_shape(&mut self, shape: BlockShape) {
        self.def.shape = shape;
        match shape {
            BlockShape::Stack => {
                while self.def.levels.len() < 2 {
                    let n = self.def.levels.len() + 1;
                    let mut l = BlockLevel::new(format!("L{n}"), 1, 3);
                    if let Some(first) = self.def.levels.first() {
                        l.outputs = first.outputs.max(1);
                    }
                    self.def.levels.push(l);
                }
            }
            _ => {
                self.def.levels.truncate(1);
                if self.def.levels.is_empty() {
                    self.def.levels.push(BlockLevel::new("", 1, 2));
                }
                let l = &mut self.def.levels[0];
                if shape == BlockShape::Comb {
                    l.inputs = 1;
                }
                if shape == BlockShape::Chain {
                    l.outputs = l.outputs.max(2);
                }
            }
        }
    }

    /// Adds a level to a stack (the next free `L<n>`); false when full or
    /// the shape has one level.
    pub fn add_level(&mut self) -> bool {
        if self.def.shape != BlockShape::Stack || self.def.levels.len() >= MAX_LEVELS {
            return false;
        }
        let outputs = self.def.levels.last().map_or(3, |l| l.outputs);
        let n = (1..)
            .find(|n| {
                let want = format!("L{n}");
                !self.def.levels.iter().any(|l| l.label == want)
            })
            .unwrap_or(1);
        self.def
            .levels
            .push(BlockLevel::new(format!("L{n}"), 1, outputs));
        true
    }

    /// Removes a level of a stack, keeping at least two.
    pub fn remove_level(&mut self, index: usize) -> bool {
        if self.def.shape != BlockShape::Stack
            || self.def.levels.len() <= 2
            || index >= self.def.levels.len()
        {
            return false;
        }
        self.def.levels.remove(index);
        true
    }

    /// Moves a level one place up (`-1`) or down (`1`); false at the ends.
    pub fn move_level(&mut self, index: usize, delta: i32) -> bool {
        let to = index as i64 + i64::from(delta);
        if index >= self.def.levels.len() || to < 0 || to as usize >= self.def.levels.len() {
            return false;
        }
        self.def.levels.swap(index, to as usize);
        true
    }

    /// Sets the output count of one level, clamped to what the shape allows.
    /// With `all` every level gets it (a stack usually wants equal rows).
    pub fn set_outputs(&mut self, index: usize, outputs: u8, all: bool) {
        let min = if self.def.shape == BlockShape::Chain {
            2
        } else {
            1
        };
        let outputs = outputs.clamp(min, MAX_OUTPUTS);
        for (i, l) in self.def.levels.iter_mut().enumerate() {
            if all || i == index {
                l.outputs = outputs;
            }
        }
    }

    /// Sets the feed count of a level; a comb is always one feed.
    pub fn set_inputs(&mut self, index: usize, inputs: u8) {
        if self.def.shape == BlockShape::Comb {
            return;
        }
        if let Some(l) = self.def.levels.get_mut(index) {
            l.inputs = inputs.min(MAX_OUTPUTS);
        }
    }

    pub fn set_label(&mut self, index: usize, label: impl Into<String>) {
        if let Some(l) = self.def.levels.get_mut(index) {
            l.label = label.into();
        }
    }

    /// Sets a level's potential. A potential brings its usual colour when the
    /// level has none, so a new `N` level comes out blue without a second step.
    pub fn set_potential(&mut self, index: usize, potential: Option<PotentialKind>) {
        if let Some(l) = self.def.levels.get_mut(index) {
            l.potential = potential;
            if l.colour.is_none() {
                l.colour = potential.and_then(default_colour);
            }
        }
    }

    pub fn set_colour(&mut self, index: usize, colour: Option<[u8; 3]>) {
        if let Some(l) = self.def.levels.get_mut(index) {
            l.colour = colour;
        }
    }

    /// What is wrong with the draft, in plain words; empty when it can be
    /// saved. `existing` are the other definitions of the project.
    pub fn problems(&self, existing: &[TerminalBlockDef]) -> Vec<String> {
        let mut out = Vec::new();
        if let Err(e) = self.def.check() {
            out.push(e.to_string());
        }
        let name = self.def.name.trim();
        if existing
            .iter()
            .any(|d| d.id != self.def.id && d.name.trim().eq_ignore_ascii_case(name))
        {
            out.push("Another block has this name".to_owned());
        }
        if self.def.shape == BlockShape::Stack {
            let mut seen: Vec<&str> = Vec::new();
            for l in &self.def.levels {
                if l.label.trim().is_empty() {
                    out.push("Every level needs a label".to_owned());
                    break;
                }
                if seen.contains(&l.label.as_str()) {
                    out.push(format!("Level {} appears twice", l.label));
                    break;
                }
                seen.push(&l.label);
            }
        }
        out.dedup();
        out
    }

    /// Pin names per level for a terminal called `terminal`: feeds are
    /// numbered, outputs of a comb are lettered (`X5:a`), bar and chain
    /// positions are numbered (`X5:1`), stack pins carry the level
    /// (`X6:L2.c`).
    pub fn pin_names(&self, terminal: &str) -> Vec<LevelPins> {
        self.def
            .levels
            .iter()
            .map(|l| {
                let prefix = if self.def.shape == BlockShape::Stack && !l.label.is_empty() {
                    format!("{terminal}:{}.", l.label)
                } else {
                    format!("{terminal}:")
                };
                let inputs = (1..=l.inputs)
                    .map(|i| {
                        format!(
                            "{prefix}in{}",
                            if l.inputs > 1 {
                                i.to_string()
                            } else {
                                String::new()
                            }
                        )
                    })
                    .collect();
                let outputs = (0..l.outputs)
                    .map(|i| match self.def.shape {
                        BlockShape::Comb | BlockShape::Stack => {
                            format!(
                                "{prefix}{}",
                                LETTERS.chars().nth(usize::from(i)).unwrap_or('?')
                            )
                        }
                        _ => format!("{prefix}{}", i + 1),
                    })
                    .collect();
                LevelPins {
                    label: l.label.clone(),
                    inputs,
                    outputs,
                }
            })
            .collect()
    }

    /// Saves the draft: adds it, or updates the definition it came from.
    /// Returns its id. Refused with the first problem when invalid.
    pub fn save(&self, tx: &mut Tx<'_>) -> Result<TerminalBlockId> {
        let existing = tx.project().block_defs();
        if let Some(first) = self.problems(&existing).into_iter().next() {
            return Err(novo_core::ModelError::Refused {
                what: "Terminal block".into(),
                reason: first,
            });
        }
        let mut def = self.def.clone();
        def.name = def.name.trim().to_owned();
        if self.is_new() {
            tx.add_block_def(def)
        } else {
            let id = def.id;
            tx.update_block_def(def)?;
            Ok(id)
        }
    }
}

/// The pin names of one level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelPins {
    pub label: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// The usual colour of a potential, if it has one.
pub fn default_colour(p: PotentialKind) -> Option<[u8; 3]> {
    match p {
        PotentialKind::Line => Some(COLOUR_L),
        PotentialKind::Neutral => Some(COLOUR_N),
        PotentialKind::ProtectiveEarth | PotentialKind::Pen => Some(COLOUR_PE),
        _ => None,
    }
}

/// A name for a new block that no saved block has: `Bar 3`, `Bar 3 (2)`.
pub fn unique_name(base: &str, existing: &[TerminalBlockDef]) -> String {
    let taken = |n: &str| existing.iter().any(|d| d.name.eq_ignore_ascii_case(n));
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|i| format!("{base} ({i})"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| base.to_owned())
}

/// A terminal that no longer fits the draft it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misfit {
    pub terminal: TerminalId,
    pub positions: u8,
    /// How many clamps the edited definition offers on its first level.
    pub allowed: u8,
}

impl Draft {
    /// Terminals using this definition whose position count exceeds what the
    /// draft offers (the clamps of a bar or chain; the outputs of one level
    /// for comb and stack records). Empty for a new draft.
    pub fn misfits(&self, project: &novo_core::Project) -> Vec<Misfit> {
        if self.is_new() {
            return Vec::new();
        }
        let allowed = self.def.levels.first().map_or(1, |l| l.outputs);
        project
            .terminals_with_block(self.def.id)
            .into_iter()
            .filter_map(|id| {
                let t = project.terminal(id)?;
                (t.positions > allowed).then_some(Misfit {
                    terminal: id,
                    positions: t.positions,
                    allowed,
                })
            })
            .collect()
    }

    /// Saves and, in the same undo step, cuts the position count of every
    /// misfit down to what the definition now offers. Returns the terminals
    /// that were changed so the window can say so.
    pub fn save_and_fix(&self, tx: &mut Tx<'_>) -> Result<(TerminalBlockId, Vec<Misfit>)> {
        let misfits = self.misfits(tx.project());
        let id = self.save(tx)?;
        for m in &misfits {
            tx.set_terminal_block(m.terminal, Some(id), m.allowed)?;
        }
        Ok((id, misfits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Document;

    #[test]
    fn every_preset_is_valid() {
        for p in PRESETS {
            assert!(p.def().check().is_ok(), "{}", p.name());
        }
    }

    #[test]
    fn shape_change_keeps_def_valid() {
        let shapes = [
            BlockShape::Bar,
            BlockShape::Chain,
            BlockShape::Comb,
            BlockShape::Stack,
        ];
        for from in PRESETS {
            for a in shapes {
                for b in shapes {
                    let mut d = Draft::from_preset(from);
                    d.set_shape(a);
                    d.set_shape(b);
                    assert!(d.def.check().is_ok(), "{} {a:?} {b:?}", from.name());
                }
            }
        }
    }

    #[test]
    fn stack_level_edits() {
        let mut d = Draft::from_preset(Preset::Stack5);
        assert!(d.add_level());
        assert_eq!(d.def.levels.len(), 6);
        assert_eq!(d.def.levels[5].label, "L4");
        assert!(d.move_level(5, -1));
        assert_eq!(d.def.levels[4].label, "L4");
        assert!(!d.move_level(0, -1));
        while d.remove_level(0) {}
        assert_eq!(d.def.levels.len(), 2);
        d.set_shape(BlockShape::Stack);
        for _ in 0..10 {
            d.add_level();
        }
        assert_eq!(d.def.levels.len(), MAX_LEVELS);
        assert!(d.def.check().is_ok());
    }

    #[test]
    fn single_level_shapes_refuse_levels() {
        let mut d = Draft::from_preset(Preset::Comb(7));
        assert!(!d.add_level());
        assert!(!d.remove_level(0));
        d.set_inputs(0, 3);
        assert_eq!(d.def.levels[0].inputs, 1);
    }

    #[test]
    fn outputs_clamp() {
        let mut d = Draft::from_preset(Preset::Chain(3));
        d.set_outputs(0, 0, false);
        assert_eq!(d.def.levels[0].outputs, 2);
        d.set_outputs(0, 99, false);
        assert_eq!(d.def.levels[0].outputs, MAX_OUTPUTS);
        let mut s = Draft::from_preset(Preset::Stack5);
        s.set_outputs(0, 5, true);
        assert!(s.def.levels.iter().all(|l| l.outputs == 5));
    }

    #[test]
    fn potential_brings_colour() {
        let mut d = Draft::from_preset(Preset::Stack5);
        d.set_colour(3, None);
        d.set_potential(3, Some(PotentialKind::Neutral));
        assert_eq!(d.def.levels[3].colour, Some(COLOUR_N));
        d.set_colour(3, Some([1, 2, 3]));
        d.set_potential(3, Some(PotentialKind::Line));
        assert_eq!(d.def.levels[3].colour, Some([1, 2, 3]));
    }

    #[test]
    fn pin_names() {
        let comb = Draft::from_preset(Preset::Comb(7)).pin_names("X5");
        assert_eq!(comb[0].inputs, vec!["X5:in"]);
        assert_eq!(comb[0].outputs[0], "X5:a");
        assert_eq!(comb[0].outputs[6], "X5:g");
        let bar = Draft::from_preset(Preset::Bar(3)).pin_names("X5");
        assert_eq!(bar[0].outputs, vec!["X5:1", "X5:2", "X5:3"]);
        let stack = Draft::from_preset(Preset::Stack5).pin_names("X6");
        assert_eq!(stack[1].outputs[2], "X6:L2.c");
        assert_eq!(stack[4].label, "PE");
    }

    #[test]
    fn problems_are_plain() {
        let mut d = Draft::from_preset(Preset::Stack5);
        assert!(d.problems(&[]).is_empty());
        d.set_label(1, "L1");
        assert_eq!(d.problems(&[]), vec!["Level L1 appears twice"]);
        d.set_label(1, " ");
        assert_eq!(d.problems(&[]), vec!["Every level needs a label"]);
        d.set_label(1, "L2");
        d.set_name("  ");
        assert!(!d.problems(&[]).is_empty());
        let mut other = Preset::Bar(2).def();
        other.id = TerminalBlockId(1);
        let mut e = Draft::from_preset(Preset::Bar(2));
        e.set_name("bar 2");
        assert_eq!(e.problems(&[other]), vec!["Another block has this name"]);
    }

    #[test]
    fn unique_names() {
        let a = Preset::Bar(3).def();
        assert_eq!(unique_name("Bar 3", std::slice::from_ref(&a)), "Bar 3 (2)");
        let mut b = a.clone();
        b.name = "Bar 3 (2)".into();
        assert_eq!(unique_name("Bar 3", &[a, b]), "Bar 3 (3)");
        assert_eq!(unique_name("Comb 7", &[]), "Comb 7");
    }

    #[test]
    fn save_adds_then_updates_with_undo() {
        let mut doc = Document::default();
        let id = doc
            .transact("Add block", |tx| {
                Draft::from_preset(Preset::Comb(7)).save(tx)
            })
            .unwrap()
            .0;
        assert_eq!(doc.project().block_defs().len(), 1);
        let mut draft = Draft::from_def(doc.project().block_def(id).unwrap());
        assert!(!draft.is_new());
        draft.set_outputs(0, 5, false);
        doc.transact("Edit block", |tx| draft.save(tx)).unwrap();
        assert_eq!(doc.project().block_def(id).unwrap().levels[0].outputs, 5);
        assert_eq!(doc.project().block_defs().len(), 1);
        // the same name twice is refused and leaves the project alone
        let dup = Draft::from_def(Preset::Comb(7).def());
        let mut dup = dup;
        dup.def.id = TerminalBlockId(0);
        assert!(doc.transact("Dup", |tx| dup.save(tx)).is_err());
        assert_eq!(doc.project().block_defs().len(), 1);
        doc.undo().unwrap();
        assert_eq!(doc.project().block_def(id).unwrap().levels[0].outputs, 7);
    }

    #[test]
    fn shrinking_a_block_fixes_its_terminals() {
        let mut doc = Document::default();
        let (id, t) = doc
            .transact("Setup", |tx| {
                let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
                let id = Draft::from_preset(Preset::Bar(4)).save(tx)?;
                let t = tx.add_terminal(strip, "1")?;
                tx.set_terminal_block(t, Some(id), 4)?;
                Ok((id, t))
            })
            .unwrap()
            .0;
        let mut d = Draft::from_def(doc.project().block_def(id).unwrap());
        d.set_outputs(0, 2, false);
        let m = d.misfits(doc.project());
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].positions, m[0].allowed), (4, 2));
        let fixed = doc.transact("Edit", |tx| d.save_and_fix(tx)).unwrap().0.1;
        assert_eq!(fixed.len(), 1);
        assert_eq!(doc.project().terminal(t).unwrap().positions, 2);
        assert!(d.misfits(doc.project()).is_empty());
        doc.undo().unwrap();
        assert_eq!(doc.project().terminal(t).unwrap().positions, 4);
        assert_eq!(doc.project().block_def(id).unwrap().levels[0].outputs, 4);
    }
}
