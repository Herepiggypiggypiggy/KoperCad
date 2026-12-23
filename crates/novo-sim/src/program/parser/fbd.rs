//! Function Block Diagram as text: a netlist of wires and blocks, evaluated by data flow.
//!
//! ```text
//! FBD "Start with seal-in"
//!     held := OR(start, run);          (* any line may come first: the order is the wiring *)
//!     run  := AND(held, stop_ok);
//! END_FBD;
//! ```
//!
//! Each line drives one wire (a variable, or a new name which becomes a variable of the type of
//! its expression), or calls a block (`t1(IN := run, PT := T#3s);`). Lines run in the order their
//! inputs allow, not in the order they are written. A wire driven twice, or wires that feed each
//! other in a loop, are refused; close a loop through a variable written in ST outside the block.
//! This is the text form of the diagram: a drawn FBD editor would produce the same netlist.

use std::collections::BTreeSet;

use super::{Parser, Res};
use crate::program::ast::*;
use crate::program::lexer::Tok;
use crate::program::value::{DataType, Value};

fn reads_of(e: &Expr, out: &mut BTreeSet<usize>) {
    match e {
        Expr::Lit(_) | Expr::Direct(_) => {}
        Expr::Var(i) | Expr::Member(i, _) => {
            out.insert(*i);
        }
        Expr::Unary(_, a) => reads_of(a, out),
        Expr::Binary(_, a, b) => {
            reads_of(a, out);
            reads_of(b, out);
        }
        Expr::Call(_, args) => args.iter().for_each(|a| reads_of(a, out)),
        Expr::Index {
            base, len, index, ..
        } => {
            out.extend(*base..*base + *len);
            reads_of(index, out);
        }
        Expr::UserCall { args, result, .. } => {
            args.iter().for_each(|(_, a)| reads_of(a, out));
            out.insert(*result);
        }
    }
}

impl Parser<'_> {
    pub(super) fn fbd_block(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance(); // FBD
        if let Tok::Text(_) = self.tok() {
            self.advance();
        }
        let wires = self.fbd_declare_wires();
        // One group of statements per source line.
        let mut groups: Vec<(u32, Vec<Stmt>)> = Vec::new();
        while !self.is_kw("END_FBD") {
            if *self.tok() == Tok::Eof {
                return self.err("FBD is never closed with END_FBD");
            }
            if self.accept(&Tok::Semi) {
                continue;
            }
            let line = self.line();
            let mut stmts = Vec::new();
            self.statement(&mut stmts)?;
            for s in &stmts {
                if !matches!(
                    s.kind,
                    StmtKind::Assign(..) | StmtKind::CallFb { .. } | StmtKind::CallBody(_)
                ) {
                    return self.err(format!(
                        "line {}: an FBD block holds wires and block calls only; put control flow in ST",
                        s.line
                    ));
                }
            }
            groups.push((line, stmts));
        }
        self.advance();
        self.accept(&Tok::Semi);
        self.fbd_settle_types(&wires, &groups);
        let ordered = self.fbd_order(groups)?;
        out.extend(ordered);
        Ok(())
    }

    /// Declares every new name that a line of the block drives (`name := ...;`) before the lines
    /// are read, so a line may use a wire that a later line drives. The type is settled once the
    /// expressions are read.
    fn fbd_declare_wires(&mut self) -> Vec<usize> {
        let mut wires = Vec::new();
        let mut at_start = true;
        let mut i = self.pos;
        while i < self.toks.len() {
            let t = &self.toks[i].tok;
            if matches!(t, Tok::Ident(w) if w.eq_ignore_ascii_case("END_FBD")) || *t == Tok::Eof {
                break;
            }
            if at_start
                && let Tok::Ident(name) = t
                && self.toks.get(i + 1).map(|n| &n.tok) == Some(&Tok::Assign)
                && !self.names.contains_key(&name.to_ascii_lowercase())
                && !self.insts.contains_key(&self.key(name))
            {
                let slot = self.vars.len();
                self.names.insert(name.to_ascii_lowercase(), slot);
                self.vars.push(VarDecl {
                    name: format!("{}{name}", self.prefix),
                    ty: VarType::Elem(DataType::Bool),
                    class: VarClass::Local,
                    address: None,
                    init: Value::Bool(false),
                    block_init: Vec::new(),
                    constant: false,
                    retain: false,
                    hidden: false,
                    line: self.toks[i].line,
                });
                wires.push(slot);
            }
            at_start = *t == Tok::Semi;
            i += 1;
        }
        wires
    }

    /// Gives each new wire the type of the expression that drives it. A wire that reads another
    /// new wire needs that one's type first, so this runs until nothing changes.
    fn fbd_settle_types(&mut self, wires: &[usize], groups: &[(u32, Vec<Stmt>)]) {
        for _ in 0..=wires.len() {
            let mut changed = false;
            for (_, stmts) in groups {
                for s in stmts {
                    if let StmtKind::Assign(Target::Var(slot), e) = &s.kind
                        && wires.contains(slot)
                    {
                        let t = self.il_type(e);
                        if self.vars[*slot].ty != VarType::Elem(t) {
                            self.vars[*slot].ty = VarType::Elem(t);
                            self.vars[*slot].init = t.zero();
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// What a group of statements drives and what it reads from outside itself.
    fn fbd_io(&self, stmts: &[Stmt]) -> (BTreeSet<usize>, BTreeSet<usize>) {
        let mut writes = BTreeSet::new();
        let mut reads = BTreeSet::new();
        for s in stmts {
            match &s.kind {
                StmtKind::Assign(target, e) => {
                    reads_of(e, &mut reads);
                    match target {
                        Target::Var(i) | Target::Member(i, _) => {
                            writes.insert(*i);
                        }
                        Target::Index {
                            base, len, index, ..
                        } => {
                            writes.extend(*base..*base + *len);
                            reads_of(index, &mut reads);
                        }
                        Target::Direct(_) => {}
                    }
                }
                StmtKind::CallFb { slot, args, outs } => {
                    args.iter().for_each(|(_, e)| reads_of(e, &mut reads));
                    writes.insert(*slot);
                    for (_, t) in outs {
                        if let Target::Var(i) = t {
                            writes.insert(*i);
                        }
                    }
                }
                StmtKind::CallBody(b) => {
                    if let Some(key) = self.insts.iter().find(|(_, v)| **v == *b).map(|(k, _)| k) {
                        let prefix = format!("{key}.");
                        writes.extend(
                            self.members
                                .iter()
                                .filter(|(k, _)| k.starts_with(&prefix))
                                .map(|(_, (slot, _))| *slot),
                        );
                    }
                }
                _ => {}
            }
        }
        // Reads of what the group itself drives are internal (a block's inputs, then its call).
        let reads = reads.difference(&writes).copied().collect();
        (writes, reads)
    }

    fn fbd_order(&self, groups: Vec<(u32, Vec<Stmt>)>) -> Res<Vec<Stmt>> {
        let io: Vec<_> = groups.iter().map(|(_, s)| self.fbd_io(s)).collect();
        for i in 0..groups.len() {
            for j in i + 1..groups.len() {
                if let Some(slot) = io[i].0.intersection(&io[j].0).next() {
                    return self.err(format!(
                        "line {}: `{}` is driven twice in this FBD block (also line {})",
                        groups[j].0, self.vars[*slot].name, groups[i].0
                    ));
                }
            }
        }
        let mut remaining: Vec<usize> = (0..groups.len()).collect();
        let mut order = Vec::new();
        while !remaining.is_empty() {
            let pick = remaining.iter().position(|&g| {
                remaining
                    .iter()
                    .all(|&other| other == g || io[g].1.is_disjoint(&io[other].0))
            });
            let Some(p) = pick else {
                let names: Vec<_> = remaining
                    .iter()
                    .flat_map(|&g| io[g].0.iter().map(|s| self.vars[*s].name.clone()))
                    .collect();
                return self.err(format!(
                    "the wires {} feed each other in a loop; close the loop through a variable",
                    names.join(", ")
                ));
            };
            order.push(remaining.remove(p));
        }
        let mut groups: Vec<Option<(u32, Vec<Stmt>)>> = groups.into_iter().map(Some).collect();
        Ok(order
            .into_iter()
            .flat_map(|g| groups[g].take().expect("each group once").1)
            .collect())
    }
}
