//! Multi-position terminal blocks: four parametric symbol shapes.
//!
//! The library files hold single clamps and fixed stacks. A block that is
//! built from a position or level count (a bar with 2 to 4 pins, a chain of
//! clamps, a distribution comb, a stack of coloured potential levels) is
//! generated here from a [`BlockSpec`], so any count and any level list
//! gives a symbol that passes [`crate::validate`] and sits on the 4 mm grid.
//!
//! | Shape | Drawing | Electrical meaning |
//! | --- | --- | --- |
//! | [`BlockShape::Bar`] | one feed above a heavy bar with 2 to 16 pins below | all pins are one node |
//! | [`BlockShape::Chain`] | one continuous line, open circles for the clamps, one pair of bridge dots | one jumper group, one pin per clamp |
//! | [`BlockShape::Comb`] | feed on the left end of the bar, outputs a to p below | all pins are one node |
//! | [`BlockShape::Stack`] | one coloured bar per level, a feed circle on the left and a circle per output | every level is its own node |
//!
//! Pin names: a level has a prefix, its label (`L1`, `PE`) or, without a
//! label, its number (`1`). The feed pin is the prefix; output `i` is the
//! prefix, a `.` when the level has a label, and the letter `a`, `b`, ...
//! (`1a`, `L2.c`). A chain has no feed: its pins are the clamp numbers
//! `1`, `2`, ...
//!
//! The generated library entries (`iec/terminals/block_*`) are written by
//! `cargo run -p novo-symbols --example terminal_blocks` and checked against
//! this generator by a test, so the picker and the generator never differ.

use std::fmt;
use std::ops::Range;

use crate::symbol::{
    Align, Anchor, Behavior, Connection, Direction, FORMAT_VERSION, Graphic, Point, Stroke, Symbol,
    Tint,
};

/// Distance between neighbouring pins, in mm.
pub const PITCH: f64 = 8.0;
/// Most outputs on one level: the letters `a` to `p`.
pub const MAX_OUTPUTS: u8 = 16;
/// Most clamps in a chain.
pub const MAX_CHAIN: u8 = 16;
/// Most levels in a stack.
pub const MAX_LEVELS: usize = 12;
/// Longest level label.
pub const MAX_LABEL: usize = 8;

const CLAMP_R: f64 = 1.2;
const BAR: f64 = 0.8;
const DOT_R: f64 = 0.55;

/// The four drawn shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockShape {
    /// One terminal with 2 to 16 pins on a bar (shape A).
    Bar,
    /// A chain of jumpered clamps (shape B).
    Chain,
    /// A distribution comb: one feed, outputs a to p (shape C).
    Comb,
    /// Stacked potential levels (shape D).
    Stack,
}

impl BlockShape {
    /// Short name used in ids and file names.
    pub fn key(self) -> &'static str {
        match self {
            BlockShape::Bar => "bar",
            BlockShape::Chain => "chain",
            BlockShape::Comb => "comb",
            BlockShape::Stack => "stack",
        }
    }

    /// Display name.
    pub fn title(self) -> &'static str {
        match self {
            BlockShape::Bar => "Terminal block, bar",
            BlockShape::Chain => "Terminal block, chain",
            BlockShape::Comb => "Distribution comb",
            BlockShape::Stack => "Terminal block, potential stack",
        }
    }

    /// Reads [`BlockShape::key`] back.
    pub fn from_key(key: &str) -> Option<BlockShape> {
        [
            BlockShape::Bar,
            BlockShape::Chain,
            BlockShape::Comb,
            BlockShape::Stack,
        ]
        .into_iter()
        .find(|s| s.key() == key)
    }
}

/// One level of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelSpec {
    /// `L1`, `N`, `PE`; empty for an unlabelled level (named by its number).
    pub label: String,
    /// Output pins (clamps on a bar or chain), 1 to [`MAX_OUTPUTS`].
    pub outputs: u8,
    /// Colour of the level's bar, `[r, g, b]`; absent draws in the sheet ink.
    pub colour: Option<[u8; 3]>,
}

impl LevelSpec {
    /// An unlabelled, uncoloured level.
    pub fn plain(outputs: u8) -> LevelSpec {
        LevelSpec {
            label: String::new(),
            outputs,
            colour: None,
        }
    }

    /// A labelled level, coloured by [`default_colour`] when the label is a known potential.
    pub fn labelled(label: &str, outputs: u8) -> LevelSpec {
        LevelSpec {
            label: label.to_string(),
            outputs,
            colour: default_colour(label),
        }
    }
}

/// The colour a level label gets in the presets: L1 brown, L2 red, L3 grey,
/// N blue, PE yellow (colours that read on a light and a dark sheet).
pub fn default_colour(label: &str) -> Option<[u8; 3]> {
    match label.to_ascii_uppercase().as_str() {
        "L1" | "L+" | "+24V" => Some([0x9a, 0x6a, 0x3a]),
        "L2" => Some([0xc2, 0x41, 0x41]),
        "L3" => Some([0x8a, 0x8a, 0x8a]),
        "N" | "L-" | "0V" | "M" => Some([0x3b, 0x82, 0xe0]),
        "PE" => Some([0xd4, 0xb8, 0x00]),
        _ => None,
    }
}

/// What to draw: a shape and its levels. Bar, chain and comb take exactly
/// one level; a stack takes one or more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSpec {
    pub shape: BlockShape,
    pub levels: Vec<LevelSpec>,
}

/// Why a [`BlockSpec`] cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockError {
    /// The shape takes one level, not this many.
    LevelCount(BlockShape, usize),
    /// A stack with no levels or more than [`MAX_LEVELS`].
    StackLevels(usize),
    /// Outputs outside the range the shape allows.
    Outputs { shape: BlockShape, outputs: u8 },
    /// A label that is too long or holds a character other than letters,
    /// digits, `+`, `-` and `_`.
    Label(String),
    /// Two levels of a stack share a label.
    DuplicateLabel(String),
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlockError::LevelCount(s, n) => {
                write!(f, "a {} block has one level, not {n}", s.key())
            }
            BlockError::StackLevels(n) => {
                write!(f, "a stack has 1 to {MAX_LEVELS} levels, not {n}")
            }
            BlockError::Outputs { shape, outputs } => {
                let (lo, hi) = output_range(*shape);
                write!(
                    f,
                    "a {} block has {lo} to {hi} positions, not {outputs}",
                    shape.key()
                )
            }
            BlockError::Label(l) => write!(
                f,
                "level label '{l}' must be at most {MAX_LABEL} letters, digits, + - or _"
            ),
            BlockError::DuplicateLabel(l) => write!(f, "level label '{l}' is used twice"),
        }
    }
}

impl std::error::Error for BlockError {}

fn output_range(shape: BlockShape) -> (u8, u8) {
    match shape {
        BlockShape::Bar => (2, MAX_OUTPUTS),
        BlockShape::Chain => (2, MAX_CHAIN),
        BlockShape::Comb => (1, MAX_OUTPUTS),
        BlockShape::Stack => (1, MAX_OUTPUTS),
    }
}

impl BlockSpec {
    /// Shape A: one terminal with `positions` pins on a bar.
    pub fn bar(positions: u8) -> BlockSpec {
        BlockSpec {
            shape: BlockShape::Bar,
            levels: vec![LevelSpec::plain(positions)],
        }
    }

    /// Shape B: a chain of `positions` clamps.
    pub fn chain(positions: u8) -> BlockSpec {
        BlockSpec {
            shape: BlockShape::Chain,
            levels: vec![LevelSpec::plain(positions)],
        }
    }

    /// Shape C: a comb with `outputs` pins, a to p.
    pub fn comb(outputs: u8) -> BlockSpec {
        BlockSpec {
            shape: BlockShape::Comb,
            levels: vec![LevelSpec::plain(outputs)],
        }
    }

    /// Shape D with the levels given.
    pub fn stack(levels: Vec<LevelSpec>) -> BlockSpec {
        BlockSpec {
            shape: BlockShape::Stack,
            levels,
        }
    }

    /// Shape D as L1, L2, L3, N, PE with `outputs` pins on each level.
    pub fn stack_5(outputs: u8) -> BlockSpec {
        BlockSpec::stack(
            ["L1", "L2", "L3", "N", "PE"]
                .iter()
                .map(|l| LevelSpec::labelled(l, outputs))
                .collect(),
        )
    }

    /// Checks the spec against the limits of its shape.
    pub fn check(&self) -> Result<(), BlockError> {
        let n = self.levels.len();
        match self.shape {
            BlockShape::Stack => {
                if n == 0 || n > MAX_LEVELS {
                    return Err(BlockError::StackLevels(n));
                }
            }
            s => {
                if n != 1 {
                    return Err(BlockError::LevelCount(s, n));
                }
            }
        }
        for (i, level) in self.levels.iter().enumerate() {
            let (lo, hi) = output_range(self.shape);
            if level.outputs < lo || level.outputs > hi {
                return Err(BlockError::Outputs {
                    shape: self.shape,
                    outputs: level.outputs,
                });
            }
            let ok = level.label.chars().count() <= MAX_LABEL
                && level
                    .label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '_'));
            if !ok {
                return Err(BlockError::Label(level.label.clone()));
            }
            if !level.label.is_empty()
                && self.levels[..i]
                    .iter()
                    .any(|l| l.label.eq_ignore_ascii_case(&level.label))
            {
                return Err(BlockError::DuplicateLabel(level.label.clone()));
            }
        }
        Ok(())
    }

    /// The library id of the symbol this spec draws, for example
    /// `iec/terminals/block_bar_3` or `iec/terminals/block_stack_l1x3_pex3`.
    /// Colours are not part of the id: they do not change the geometry.
    pub fn symbol_id(&self) -> String {
        let tail = match self.shape {
            BlockShape::Stack => self
                .levels
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let label: String = l
                        .label
                        .to_ascii_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect();
                    let label = if label.is_empty() {
                        format!("{}", i + 1)
                    } else {
                        label
                    };
                    format!("{label}x{}", l.outputs)
                })
                .collect::<Vec<_>>()
                .join("_"),
            _ => self.levels[0].outputs.to_string(),
        };
        format!("iec/terminals/block_{}_{tail}", self.shape.key())
    }
}

/// The pin names of one level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelPins {
    /// The feed pin; empty for a chain, which has none.
    pub feed: String,
    /// The output pins in drawing order, left to right.
    pub outputs: Vec<String>,
}

impl LevelPins {
    /// Every pin of the level, feed first.
    pub fn all(&self) -> Vec<&str> {
        self.feed_opt()
            .into_iter()
            .chain(self.outputs.iter().map(String::as_str))
            .collect()
    }

    fn feed_opt(&self) -> Option<&str> {
        (!self.feed.is_empty()).then_some(self.feed.as_str())
    }
}

/// Pin names of level `index` (0-based) of a spec.
pub fn level_pins(shape: BlockShape, level: &LevelSpec, index: usize) -> LevelPins {
    let letters = "abcdefghijklmnop";
    if shape == BlockShape::Chain {
        return LevelPins {
            feed: String::new(),
            outputs: (1..=level.outputs).map(|i| i.to_string()).collect(),
        };
    }
    let (prefix, sep) = if level.label.is_empty() {
        ((index + 1).to_string(), "")
    } else {
        (level.label.clone(), ".")
    };
    LevelPins {
        feed: prefix.clone(),
        outputs: letters
            .chars()
            .take(level.outputs as usize)
            .map(|c| format!("{prefix}{sep}{c}"))
            .collect(),
    }
}

/// One drawn level: its pins, colour and the graphics that belong to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelArt {
    pub label: String,
    pub pins: LevelPins,
    pub colour: Option<[u8; 3]>,
    /// Indices into [`Symbol::graphics`] a renderer tints with `colour`.
    pub graphics: Range<usize>,
}

/// A drawn block: the symbol and the per-level colour map. Graphics carry no
/// colour in the symbol format; a renderer reads it from `levels`.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub spec: BlockSpec,
    pub symbol: Symbol,
    pub levels: Vec<LevelArt>,
}

impl Block {
    /// The colour ranges for [`crate::to_svg_tinted`].
    pub fn tints(&self) -> Vec<(Range<usize>, [u8; 3])> {
        self.levels
            .iter()
            .filter_map(|l| l.colour.map(|c| (l.graphics.clone(), c)))
            .filter(|(r, _)| !r.is_empty())
            .collect()
    }

    /// The level a pin belongs to, by designation.
    pub fn level_of(&self, pin: &str) -> Option<usize> {
        self.levels.iter().position(|l| l.pins.all().contains(&pin))
    }
}

struct Pen {
    g: Vec<Graphic>,
    c: Vec<Connection>,
}

impl Pen {
    fn line(&mut self, a: Point, b: Point) {
        self.g.push(Graphic::Line {
            from: a,
            to: b,
            stroke: Stroke::Solid,
        });
    }
    fn open_circle(&mut self, at: Point) {
        self.g.push(Graphic::Circle {
            center: at,
            r: CLAMP_R,
            fill: false,
            stroke: Stroke::Solid,
        });
    }
    fn dot(&mut self, at: Point) {
        self.g.push(Graphic::Circle {
            center: at,
            r: DOT_R,
            fill: true,
            stroke: Stroke::Solid,
        });
    }
    fn heavy_bar(&mut self, x0: f64, x1: f64, y: f64) {
        self.g.push(Graphic::Rect {
            at: [x0, y - BAR / 2.0],
            size: [x1 - x0, BAR],
            fill: true,
            stroke: Stroke::Solid,
        });
    }
    fn pin(&mut self, id: &str, at: Point, dir: Direction) {
        self.c.push(Connection {
            id: id.to_string(),
            at,
            dir,
            role: None,
            optional: false,
        });
    }
    /// A vertical lead between a pin (`pin_y`) and the bar (`bar_y`) with an
    /// open circle two millimetres from the pin, as the feed-through terminal.
    fn lead(&mut self, x: f64, pin_y: f64, bar_y: f64) {
        let s = if bar_y > pin_y { 1.0 } else { -1.0 };
        let c = pin_y + 2.0 * s;
        self.line([x, pin_y], [x, c - CLAMP_R * s]);
        self.open_circle([x, c]);
        self.line([x, c + CLAMP_R * s], [x, bar_y]);
    }
    /// The same lead along x, for the feed of a stacked level.
    fn lead_h(&mut self, pin_x: f64, y: f64, bar_x: f64) {
        let c = pin_x + 2.0;
        self.line([pin_x, y], [c - CLAMP_R, y]);
        self.open_circle([c, y]);
        self.line([c + CLAMP_R, y], [bar_x, y]);
    }
}

fn text(at: Point, t: &str, align: Align) -> Graphic {
    Graphic::Text {
        at,
        text: t.to_string(),
        size: 2.2,
        align,
    }
}

/// Draws a block.
pub fn draw(spec: &BlockSpec) -> Result<Block, BlockError> {
    spec.check()?;
    let mut pen = Pen {
        g: Vec::new(),
        c: Vec::new(),
    };
    let mut art = Vec::new();
    let mut poles: Vec<Vec<String>> = Vec::new();
    let tag: Point;
    let tag_align: Align;

    match spec.shape {
        BlockShape::Bar | BlockShape::Comb => {
            let level = &spec.levels[0];
            let pins = level_pins(spec.shape, level, 0);
            let n = level.outputs as usize;
            let (bar_y, out_y, pin_end) = (8.0, 16.0, 0.0);
            let (feed_x, first_out, last_out) = if spec.shape == BlockShape::Bar {
                let last = PITCH * (n as f64 - 1.0);
                (last / 2.0, 0.0, last)
            } else {
                (0.0, PITCH, PITCH * n as f64)
            };
            let start = pen.g.len();
            pen.heavy_bar(feed_x.min(first_out), feed_x.max(last_out), bar_y);
            pen.lead(feed_x, pin_end, bar_y);
            pen.pin(&pins.feed, [feed_x, pin_end], Direction::Up);
            for (i, id) in pins.outputs.iter().enumerate() {
                let x = first_out + PITCH * i as f64;
                // The output lead mirrors the feed: circle two mm from its pin.
                pen.lead(x, out_y, bar_y);
                pen.pin(id, [x, out_y], Direction::Down);
            }
            art.push(LevelArt {
                label: level.label.clone(),
                pins: pins.clone(),
                colour: level.colour,
                graphics: start..pen.g.len(),
            });
            poles.push(pins.all().iter().map(|s| s.to_string()).collect());
            tag = [feed_x.min(first_out) - 4.0, bar_y];
            tag_align = Align::Right;
        }
        BlockShape::Chain => {
            let level = &spec.levels[0];
            let pins = level_pins(BlockShape::Chain, level, 0);
            let n = level.outputs as usize;
            let last = PITCH * (n as f64 - 1.0);
            let start = pen.g.len();
            let mut points = vec![[-4.0, 0.0]];
            points.extend((0..n).map(|i| [PITCH * i as f64, 0.0]));
            points.push([last + 4.0, 0.0]);
            pen.g.push(Graphic::Polyline {
                points,
                closed: false,
                fill: false,
                stroke: Stroke::Solid,
            });
            for (i, id) in pins.outputs.iter().enumerate() {
                let x = PITCH * i as f64;
                pen.open_circle([x, 0.0]);
                pen.pin(id, [x, 0.0], Direction::Down);
            }
            // One pair of bridge dots, in the middle gap (left of centre when odd).
            let gap = (n - 2) / 2;
            let mid = PITCH * gap as f64 + PITCH / 2.0;
            pen.dot([mid - 1.0, 0.0]);
            pen.dot([mid + 1.0, 0.0]);
            art.push(LevelArt {
                label: level.label.clone(),
                pins: pins.clone(),
                colour: level.colour,
                graphics: start..pen.g.len(),
            });
            poles.push(pins.outputs.clone());
            tag = [last / 2.0, -4.0];
            tag_align = Align::Center;
        }
        BlockShape::Stack => {
            let rows = spec.levels.len();
            for (r, level) in spec.levels.iter().enumerate() {
                let pins = level_pins(BlockShape::Stack, level, r);
                let y = PITCH * r as f64;
                let n = level.outputs as usize;
                let end = PITCH * n as f64 + 4.0;
                let start = pen.g.len();
                pen.heavy_bar(4.0, end, y);
                pen.lead_h(0.0, y, 4.0);
                pen.pin(&pins.feed, [0.0, y], Direction::Left);
                // A thin line through the circle centres carries the pins.
                let mut points = vec![[4.0, y]];
                points.extend((0..n).map(|i| [PITCH * (i as f64 + 1.0), y]));
                points.push([end, y]);
                pen.g.push(Graphic::Polyline {
                    points,
                    closed: false,
                    fill: false,
                    stroke: Stroke::Solid,
                });
                let dir = if r == 0 {
                    Direction::Up
                } else {
                    Direction::Down
                };
                for (i, id) in pins.outputs.iter().enumerate() {
                    let x = PITCH * (i as f64 + 1.0);
                    pen.open_circle([x, y]);
                    pen.pin(id, [x, y], dir);
                }
                if !level.label.is_empty() {
                    pen.g.push(text([end + 2.0, y], &level.label, Align::Left));
                }
                art.push(LevelArt {
                    label: level.label.clone(),
                    pins: pins.clone(),
                    colour: level.colour,
                    graphics: start..pen.g.len(),
                });
                poles.push(pins.all().iter().map(|s| s.to_string()).collect());
            }
            tag = [-8.0, PITCH * (rows as f64 - 1.0) / 2.0];
            tag_align = Align::Right;
        }
    }

    let (name, description, function) = describe(spec);
    let behavior_poles = toml::Value::Array(
        poles
            .iter()
            .map(|g| toml::Value::Array(g.iter().cloned().map(toml::Value::String).collect()))
            .collect(),
    );
    let mut params = toml::Table::new();
    params.insert("poles".into(), behavior_poles);
    let symbol = Symbol {
        format: FORMAT_VERSION,
        id: spec.symbol_id(),
        name,
        description,
        standard: "IEC 60617".into(),
        category: "terminals".into(),
        function,
        keywords: vec![
            "terminal".into(),
            "block".into(),
            "clamp".into(),
            spec.shape.key().into(),
        ],
        aliases: Vec::new(),
        favorite: false,
        connections: pen.c,
        anchors: vec![Anchor {
            role: "tag".into(),
            at: tag,
            align: tag_align,
        }],
        bridges: Vec::new(),
        graphics: pen.g,
        tints: art
            .iter()
            .filter_map(|l| {
                let c = l.colour?;
                (!l.graphics.is_empty()).then_some(Tint {
                    from: l.graphics.start,
                    to: l.graphics.end,
                    color: c,
                })
            })
            .collect(),
        behavior: Behavior {
            kind: "conductor".into(),
            params,
        },
    };
    Ok(Block {
        spec: spec.clone(),
        symbol,
        levels: art,
    })
}

fn describe(spec: &BlockSpec) -> (String, String, String) {
    let n = spec.levels[0].outputs;
    match spec.shape {
        BlockShape::Bar => (
            format!("Terminal block, {n} pins on a bar"),
            format!(
                "One terminal with {n} pins on a bar; every pin is the same conductor as the feed."
            ),
            "terminal.block.bar".into(),
        ),
        BlockShape::Chain => (
            format!("Terminal block, chain of {n}"),
            format!(
                "{n} clamps joined by a bridge, drawn as one line; the bridge dots mark the jumper."
            ),
            "terminal.block.chain".into(),
        ),
        BlockShape::Comb => (
            format!("Distribution comb, {n} outputs"),
            format!("One feed and {n} outputs on a comb; every pin is the same conductor."),
            "terminal.block.comb".into(),
        ),
        BlockShape::Stack => {
            let labels: Vec<String> = spec
                .levels
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    if l.label.is_empty() {
                        (i + 1).to_string()
                    } else {
                        l.label.clone()
                    }
                })
                .collect();
            (
                format!("Potential stack, {}", labels.join(" ")),
                format!(
                    "{} levels in one block ({}), each its own conductor with its own feed and outputs.",
                    spec.levels.len(),
                    labels.join(", ")
                ),
                "terminal.block.stack".into(),
            )
        }
    }
}

/// The blocks that ship as library files: bars of 2 to 4 pins, chains of 2
/// to 4 clamps, the 7-output comb and the five-level stack with 3 outputs.
pub fn presets() -> Vec<BlockSpec> {
    let mut v = Vec::new();
    for n in 2..=4 {
        v.push(BlockSpec::bar(n));
    }
    for n in 2..=4 {
        v.push(BlockSpec::chain(n));
    }
    v.push(BlockSpec::comb(7));
    v.push(BlockSpec::stack_5(3));
    v
}

/// The preset blocks drawn, with the short names the palette matches
/// (`tbar3`, `tchain2`, `tcomb7`, `tstack5`). These are the library files.
pub fn preset_blocks() -> Vec<Block> {
    presets()
        .iter()
        .map(|spec| {
            let mut b = draw(spec).expect("presets are valid");
            let n = spec.levels[0].outputs;
            let alias = match spec.shape {
                BlockShape::Stack => "tstack5".to_string(),
                s => format!("t{}{n}", s.key()),
            };
            b.symbol.aliases = vec![alias];
            b
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate;
    use std::collections::HashSet;

    fn drawn(spec: BlockSpec) -> Block {
        draw(&spec).unwrap_or_else(|e| panic!("{spec:?}: {e}"))
    }

    #[test]
    fn every_shape_and_count_validates() {
        let mut specs = Vec::new();
        for n in 2..=MAX_OUTPUTS {
            specs.push(BlockSpec::bar(n));
        }
        for n in 2..=MAX_CHAIN {
            specs.push(BlockSpec::chain(n));
        }
        for n in 1..=MAX_OUTPUTS {
            specs.push(BlockSpec::comb(n));
            specs.push(BlockSpec::stack_5(n));
        }
        for levels in 1..=MAX_LEVELS {
            specs.push(BlockSpec::stack(
                (0..levels)
                    .map(|i| LevelSpec::plain(1 + (i % 16) as u8))
                    .collect(),
            ));
        }
        for spec in specs {
            let b = drawn(spec.clone());
            assert_eq!(validate(&b.symbol), vec![], "{spec:?}");
        }
    }

    #[test]
    fn pins_are_unique_on_grid_and_counted() {
        for spec in presets() {
            let b = drawn(spec.clone());
            let ids: HashSet<_> = b.symbol.connections.iter().map(|c| &c.id).collect();
            assert_eq!(ids.len(), b.symbol.connections.len());
            let expect: usize = spec
                .levels
                .iter()
                .map(|l| l.outputs as usize + usize::from(spec.shape != BlockShape::Chain))
                .sum();
            assert_eq!(b.symbol.connections.len(), expect, "{spec:?}");
            for c in &b.symbol.connections {
                assert_eq!(c.at[0] % 4.0, 0.0);
                assert_eq!(c.at[1] % 4.0, 0.0);
            }
        }
    }

    #[test]
    fn a_bar_is_one_node_with_the_feed_centred() {
        let b = drawn(BlockSpec::bar(3));
        assert_eq!(b.symbol.behavior.poles(), vec![vec!["1", "1a", "1b", "1c"]]);
        let x = |id: &str| b.symbol.connection(id).unwrap().at;
        assert_eq!(x("1"), [8.0, 0.0]);
        assert_eq!(x("1a"), [0.0, 16.0]);
        assert_eq!(x("1c"), [16.0, 16.0]);
        // Shape A has a heavy bar and no dots.
        assert!(
            b.symbol
                .graphics
                .iter()
                .any(|g| matches!(g, Graphic::Rect { fill: true, .. }))
        );
    }

    #[test]
    fn a_comb_has_its_feed_on_the_left_and_outputs_a_to_g() {
        let b = drawn(BlockSpec::comb(7));
        let ids: Vec<_> = b.symbol.connections.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["1", "1a", "1b", "1c", "1d", "1e", "1f", "1g"]);
        assert_eq!(b.symbol.connection("1").unwrap().at, [0.0, 0.0]);
        assert_eq!(b.symbol.connection("1a").unwrap().at, [8.0, 16.0]);
        assert_eq!(b.symbol.connection("1g").unwrap().at, [56.0, 16.0]);
        assert_eq!(b.symbol.behavior.poles().len(), 1);
        assert_eq!(b.symbol.behavior.poles()[0].len(), 8);
    }

    #[test]
    fn a_chain_is_one_line_with_one_pair_of_dots() {
        for (n, gap_x) in [(2u8, 4.0), (3, 4.0), (4, 12.0)] {
            let b = drawn(BlockSpec::chain(n));
            let polylines = b
                .symbol
                .graphics
                .iter()
                .filter(|g| matches!(g, Graphic::Polyline { .. }))
                .count();
            let lines = b
                .symbol
                .graphics
                .iter()
                .filter(|g| matches!(g, Graphic::Line { .. }))
                .count();
            assert_eq!((polylines, lines), (1, 0), "one continuous line");
            let circles: Vec<_> = b
                .symbol
                .graphics
                .iter()
                .filter_map(|g| match g {
                    Graphic::Circle { center, fill, .. } => Some((center[0], *fill)),
                    _ => None,
                })
                .collect();
            assert_eq!(circles.iter().filter(|(_, f)| !f).count(), n as usize);
            let dots: Vec<f64> = circles
                .iter()
                .filter(|(_, f)| *f)
                .map(|(x, _)| *x)
                .collect();
            assert_eq!(dots, vec![gap_x - 1.0, gap_x + 1.0], "chain of {n}");
            let poles = b.symbol.behavior.poles();
            assert_eq!(poles.len(), 1);
            assert_eq!(poles[0].len(), n as usize);
            assert_eq!(b.symbol.connection("1").unwrap().at, [0.0, 0.0]);
        }
    }

    #[test]
    fn a_stack_keeps_its_levels_apart_and_coloured() {
        let b = drawn(BlockSpec::stack_5(3));
        let poles = b.symbol.behavior.poles();
        assert_eq!(poles.len(), 5);
        assert_eq!(poles[0], vec!["L1", "L1.a", "L1.b", "L1.c"]);
        assert_eq!(poles[4], vec!["PE", "PE.a", "PE.b", "PE.c"]);
        // No pin is in two levels.
        let mut seen = HashSet::new();
        for p in poles.iter().flatten() {
            assert!(seen.insert(*p), "{p} twice");
        }
        assert_eq!(b.symbol.bridges().len(), 5);
        // One colour per level, every colour different, ranges do not overlap.
        let colours: HashSet<_> = b.levels.iter().map(|l| l.colour).collect();
        assert_eq!(colours.len(), 5);
        for w in b.levels.windows(2) {
            assert_eq!(w[0].graphics.end, w[1].graphics.start);
        }
        assert_eq!(b.levels[4].graphics.end, b.symbol.graphics.len());
        assert_eq!(b.level_of("N.b"), Some(3));
        assert_eq!(b.level_of("nope"), None);
        // Rows are 8 mm apart, feeds on the left.
        assert_eq!(b.symbol.connection("L3").unwrap().at, [0.0, 16.0]);
        assert_eq!(b.symbol.connection("PE.c").unwrap().at, [24.0, 32.0]);
    }

    #[test]
    fn unlabelled_levels_are_named_by_number() {
        let b = drawn(BlockSpec::stack(vec![
            LevelSpec::plain(2),
            LevelSpec::plain(2),
        ]));
        let ids: Vec<_> = b.symbol.connections.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["1", "1a", "1b", "2", "2a", "2b"]);
    }

    #[test]
    fn limits_are_refused_with_a_reason() {
        assert_eq!(
            BlockSpec::bar(1).check(),
            Err(BlockError::Outputs {
                shape: BlockShape::Bar,
                outputs: 1
            })
        );
        assert!(BlockSpec::bar(17).check().is_err());
        assert!(BlockSpec::chain(17).check().is_err());
        assert!(BlockSpec::comb(16).check().is_ok());
        assert!(BlockSpec::comb(0).check().is_err());
        assert_eq!(
            BlockSpec::stack(vec![]).check(),
            Err(BlockError::StackLevels(0))
        );
        let mut two = BlockSpec::bar(2);
        two.levels.push(LevelSpec::plain(2));
        assert_eq!(two.check(), Err(BlockError::LevelCount(BlockShape::Bar, 2)));
        let dup = BlockSpec::stack(vec![
            LevelSpec::labelled("L1", 2),
            LevelSpec::labelled("l1", 2),
        ]);
        assert_eq!(dup.check(), Err(BlockError::DuplicateLabel("l1".into())));
        let bad = BlockSpec::stack(vec![LevelSpec::labelled("L 1", 2)]);
        assert!(matches!(bad.check(), Err(BlockError::Label(_))));
        assert!(draw(&BlockSpec::bar(18)).is_err());
        assert!(!BlockError::StackLevels(0).to_string().is_empty());
    }

    #[test]
    fn ids_are_unique_and_valid_for_all_presets() {
        let ids: HashSet<_> = presets().iter().map(BlockSpec::symbol_id).collect();
        assert_eq!(ids.len(), presets().len());
        assert_eq!(BlockSpec::bar(3).symbol_id(), "iec/terminals/block_bar_3");
        assert_eq!(
            BlockSpec::stack_5(3).symbol_id(),
            "iec/terminals/block_stack_l1x3_l2x3_l3x3_nx3_pex3"
        );
        // A custom label with odd characters still gives a valid id.
        let b = drawn(BlockSpec::stack(vec![
            LevelSpec::labelled("+24V", 2),
            LevelSpec::labelled("0V", 2),
        ]));
        assert_eq!(validate(&b.symbol), vec![]);
        assert_eq!(b.symbol.id, "iec/terminals/block_stack__24vx2_0vx2");
    }

    #[test]
    fn drawing_is_deterministic() {
        for spec in presets() {
            assert_eq!(draw(&spec).unwrap(), draw(&spec).unwrap());
        }
    }

    #[test]
    fn shape_keys_round_trip() {
        for s in [
            BlockShape::Bar,
            BlockShape::Chain,
            BlockShape::Comb,
            BlockShape::Stack,
        ] {
            assert_eq!(BlockShape::from_key(s.key()), Some(s));
            assert!(!s.title().is_empty());
        }
        assert_eq!(BlockShape::from_key("x"), None);
    }

    #[test]
    fn tints_cover_only_coloured_levels() {
        let b = drawn(BlockSpec::stack(vec![
            LevelSpec::labelled("L1", 2),
            LevelSpec::plain(2),
            LevelSpec::labelled("PE", 2),
        ]));
        let t = b.tints();
        assert_eq!(t.len(), 2);
        let svg = crate::to_svg(&b.symbol, &crate::SvgOptions::default());
        assert_eq!(b.symbol.tints.len(), 2);
        assert!(svg.contains("color=\"#d4b800\""));
        assert_eq!(svg.matches("<g color=").count(), 2);
    }
}
