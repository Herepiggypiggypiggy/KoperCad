//! A compiled program, and the ladder rungs kept for display.

use super::ast::{Stmt, VarDecl};

/// One piece of a rung, as the ladder monitor draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    /// Index into the probe list: [`Runtime::power`](super::Runtime::power)
    /// tells whether power flows out of this element.
    pub probe: usize,
    pub kind: ElementKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElementKind {
    /// `[x]`, `[/x]`, `[P x]`, `[N x]`, `[count >= 5]`.
    Contact { text: String },
    /// `(x)`, `(/x)`, `(S x)`, `(R x)`, `(x := expr)`.
    Coil { text: String },
    /// `<t1: TON, PT := T#5s>`.
    Box { text: String },
    /// `{ a | b }`: each branch is a series of elements.
    Branch(Vec<Vec<Element>>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rung {
    pub title: String,
    pub line: u32,
    pub elements: Vec<Element>,
}

/// One step of a sequential function chart, for the chart view.
#[derive(Debug, Clone, PartialEq)]
pub struct SfcStep {
    pub name: String,
    pub initial: bool,
    /// The slot of the BOOL `name_X`: true while the step is active.
    pub flag: usize,
    /// The slot of the step timer `name_T`.
    pub timer: usize,
}

/// A transition: all `from` steps active and the condition true moves the chart to the `to` steps.
#[derive(Debug, Clone, PartialEq)]
pub struct SfcTransition {
    pub from: Vec<usize>,
    pub to: Vec<usize>,
    pub condition: String,
}

/// A chart written as `SFC ... END_SFC`, kept for display next to the statements it compiled to.
#[derive(Debug, Clone, PartialEq)]
pub struct SfcChart {
    pub title: String,
    pub line: u32,
    pub steps: Vec<SfcStep>,
    pub transitions: Vec<SfcTransition>,
}

/// A parsed program: declarations, statements in source order (ladder rungs
/// compiled into statements among them), and the rungs for display.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub name: String,
    pub vars: Vec<VarDecl>,
    pub body: Vec<Stmt>,
    /// Bodies of user function blocks (one per instance) and functions, run by `CallBody` and
    /// `UserCall`.
    pub bodies: Vec<Vec<Stmt>>,
    pub rungs: Vec<Rung>,
    pub charts: Vec<SfcChart>,
    pub probes: usize,
    /// Every direct address the program names, declared or used inline.
    pub addresses: std::collections::BTreeSet<super::address::Address>,
    /// The user function block instances, each with the body it runs.
    pub instances: Vec<Instance>,
}

/// A declared instance of a user function block.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    /// Its name, with the outer instance's path in front when it sits inside another block.
    pub name: String,
    /// The index into [`Program::bodies`] that `inst(...)` runs.
    pub body: usize,
    pub line: u32,
}

impl Program {
    /// Reads a program written in Structured Text and/or the ladder notation.
    pub fn parse(source: &str) -> Result<Program, super::ParseError> {
        super::parser::parse(source)
    }

    /// The slot of a variable by name (case-insensitive).
    pub fn slot(&self, name: &str) -> Option<usize> {
        self.vars
            .iter()
            .position(|v| v.name.eq_ignore_ascii_case(name))
    }
}
