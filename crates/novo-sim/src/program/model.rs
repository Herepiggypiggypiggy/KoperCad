//! A compiled program, and the ladder rungs kept for display.

use super::ast::{Expr, Stmt, StmtKind, VarDecl};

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
    /// The outputs that the actions of the chart write: when an online change restarts the chart
    /// they go off, as nothing is left to write them.
    pub driven: Vec<super::address::Address>,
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
    /// What the compiler-made block in `slot` reads, as text with variable names instead of slot
    /// numbers: the contact it belongs to. Empty for a slot that no call uses. An online change
    /// carries an edge contact's memory only to the contact that reads the same thing.
    pub fn edge_input(&self, slot: usize) -> String {
        fn find(body: &[Stmt], slot: usize) -> Option<&[(usize, Expr)]> {
            for st in body {
                match &st.kind {
                    StmtKind::CallFb { slot: s, args, .. } if *s == slot => return Some(args),
                    StmtKind::If(arms, other) => {
                        for (_, b) in arms {
                            if let Some(a) = find(b, slot) {
                                return Some(a);
                            }
                        }
                        if let Some(a) = find(other, slot) {
                            return Some(a);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        let Some(args) = find(&self.body, slot) else {
            return String::new();
        };
        let mut text = format!("{args:?}");
        // `Var(3)` becomes the name of variable 3.
        let mut out = String::new();
        while let Some(at) = text.find("Var(") {
            out.push_str(&text[..at]);
            let rest = &text[at + 4..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let after = &rest[digits.len()..];
            match (digits.parse::<usize>(), after.strip_prefix(')')) {
                (Ok(n), Some(tail)) => {
                    out.push_str(self.vars.get(n).map_or("?", |d| d.name.as_str()));
                    text = tail.to_owned();
                }
                _ => {
                    out.push_str("Var(");
                    text = rest.to_owned();
                }
            }
        }
        out.push_str(&text);
        out
    }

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
