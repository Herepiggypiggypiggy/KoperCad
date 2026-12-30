//! Instruction List (IEC 61131-3), compiled to the statements Structured Text compiles to.
//!
//! ```text
//! IL
//!     LD   start
//!     OR   run
//!     ANDN stop
//!     ST   run
//! END_IL;
//! ```
//!
//! The accumulator is tracked while compiling: `LD x` makes it the expression `x`, `AND y` extends
//! it, and it is written to a hidden variable before anything that has an effect (a store, a call,
//! a jump), so later instructions read the value the accumulator had, not the variable as it is
//! by then. Supported: LD LDN ST STN S R AND OR XOR (and the N forms), NOT, ADD SUB MUL DIV MOD,
//! GT GE EQ NE LE LT, JMP JMPC JMPCN (to a label in the same group; a jump back makes a loop that the scan watchdog ends), CAL CALC CALCN with
//! `name(args)`, RET RETC RETCN, and parenthesised operators `AND( ... )`. A jump back to a label makes a loop;
//! one jump back per label, and the scan watchdog stops a loop that never ends.

use std::collections::HashMap;

use super::{Parser, Res};
use crate::program::ast::*;
use crate::program::blocks::Field;
use crate::program::lexer::Tok;
use crate::program::value::{DataType, Value};

struct Instr {
    line: u32,
    label: Option<String>,
    op: String,
    operand: Option<Expr>,
}

const NO_OPERAND: &[&str] = &["NOT", "RET", "RETC", "RETCN", ")"];

fn is_op(word: &str) -> bool {
    matches!(
        word,
        "LD" | "LDN"
            | "ST"
            | "STN"
            | "S"
            | "R"
            | "AND"
            | "ANDN"
            | "OR"
            | "ORN"
            | "XOR"
            | "XORN"
            | "NOT"
            | "ADD"
            | "SUB"
            | "MUL"
            | "DIV"
            | "MOD"
            | "GT"
            | "GE"
            | "EQ"
            | "NE"
            | "LE"
            | "LT"
            | "JMP"
            | "JMPC"
            | "JMPCN"
            | "CAL"
            | "CALC"
            | "CALCN"
            | "RET"
            | "RETC"
            | "RETCN"
    )
}

fn binary(op: &str) -> Option<(BinOp, bool)> {
    Some(match op {
        "AND" => (BinOp::And, false),
        "ANDN" => (BinOp::And, true),
        "OR" => (BinOp::Or, false),
        "ORN" => (BinOp::Or, true),
        "XOR" => (BinOp::Xor, false),
        "XORN" => (BinOp::Xor, true),
        "ADD" => (BinOp::Add, false),
        "SUB" => (BinOp::Sub, false),
        "MUL" => (BinOp::Mul, false),
        "DIV" => (BinOp::Div, false),
        "MOD" => (BinOp::Mod, false),
        "GT" => (BinOp::Gt, false),
        "GE" => (BinOp::Ge, false),
        "EQ" => (BinOp::Eq, false),
        "NE" => (BinOp::Ne, false),
        "LE" => (BinOp::Le, false),
        "LT" => (BinOp::Lt, false),
        _ => return None,
    })
}

/// The compile-time state of one IL group.
struct Acc {
    cur: Option<Expr>,
    /// Hidden accumulator variables by type name.
    slots: HashMap<&'static str, usize>,
    /// Pending `AND(` style groups: operator, negated, accumulator before the group.
    stack: Vec<(BinOp, bool, Option<Expr>)>,
}

impl Parser<'_> {
    /// `IL ... END_IL;` as a statement.
    pub(super) fn il_block(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance(); // IL
        let mut instrs = Vec::new();
        self.il = true;
        let read = self.il_instructions(&mut instrs);
        self.il = false;
        read?;
        self.expect_kw("END_IL")?;
        self.accept(&Tok::Semi);
        let mut acc = Acc {
            cur: None,
            slots: HashMap::new(),
            stack: Vec::new(),
        };
        let len = instrs.len();
        let stmts = self.il_range(&instrs, 0, len, &mut acc, None)?;
        out.extend(stmts);
        if !acc.stack.is_empty() {
            return self.err("an `(` of the instruction list is never closed with `)`");
        }
        Ok(())
    }

    fn il_instructions(&mut self, instrs: &mut Vec<Instr>) -> Res<()> {
        let mut label = None;
        loop {
            if self.is_kw("END_IL") {
                return Ok(());
            }
            if *self.tok() == Tok::Eof {
                return self.err("IL is never closed with END_IL");
            }
            if self.accept(&Tok::Semi) {
                continue;
            }
            let line = self.line();
            if *self.tok() == Tok::RParen {
                self.advance();
                instrs.push(Instr {
                    line,
                    label: label.take(),
                    op: ")".into(),
                    operand: None,
                });
                continue;
            }
            let Tok::Ident(word) = self.tok().clone() else {
                return self.err(format!("expected an instruction, found {}", self.tok()));
            };
            if *self.tok_at(1) == Tok::Colon && !is_op(&word.to_ascii_uppercase()) {
                self.advance();
                self.advance();
                label = Some(word.to_ascii_lowercase());
                continue;
            }
            let mut op = word.to_ascii_uppercase();
            if !is_op(&op) {
                return self.err(format!("`{word}` is not an instruction"));
            }
            self.advance();
            let modifier = *self.tok() == Tok::LParen && binary(&op).is_some();
            if modifier {
                self.advance();
                op.push('(');
            }
            let on_line = self.toks[self.pos].line == line;
            let takes = !NO_OPERAND.contains(&op.as_str());
            let operand = if op.starts_with("CAL") {
                // `CAL name(args)` is read and compiled as a call later; keep only its position.
                Some(Expr::Lit(Value::Int(self.pos as i64)))
            } else if takes && on_line && !matches!(self.tok(), Tok::Semi | Tok::RParen) {
                if op.starts_with("JMP") {
                    let name = self.ident("a label")?;
                    instrs.push(Instr {
                        line,
                        label: label.take(),
                        op,
                        operand: Some(Expr::Lit(Value::Int(self.labels_index(&name)))),
                    });
                    continue;
                }
                Some(self.unary()?)
            } else if modifier {
                None
            } else if takes {
                return self.err(format!("`{op}` needs an operand on the same line"));
            } else {
                None
            };
            let call = op.starts_with("CAL");
            instrs.push(Instr {
                line,
                label: label.take(),
                op,
                operand,
            });
            if call {
                // Skip the call text here; il_call reads it again at its place in the order.
                self.skip_call()?;
            }
        }
    }

    /// Labels get a number the first time they are named, so a jump can carry it as a literal.
    fn labels_index(&mut self, name: &str) -> i64 {
        let key = name.to_ascii_lowercase();
        let next = self.il_labels.len() as i64;
        *self.il_labels.entry(key).or_insert(next)
    }

    fn skip_call(&mut self) -> Res<()> {
        self.ident("an instance name")?;
        while self.accept(&Tok::Dot) {
            self.ident("a name")?;
        }
        if self.accept(&Tok::LParen) {
            let mut depth = 1;
            while depth > 0 {
                match self.tok() {
                    Tok::LParen => depth += 1,
                    Tok::RParen => depth -= 1,
                    Tok::Eof => return self.err("a call is never closed with `)`"),
                    _ => {}
                }
                self.advance();
            }
        }
        Ok(())
    }

    pub(super) fn il_type(&self, e: &Expr) -> DataType {
        match e {
            Expr::Lit(Value::Bool(_)) => DataType::Bool,
            Expr::Lit(Value::Int(_)) => DataType::Dint,
            Expr::Lit(Value::Real(_)) => DataType::Lreal,
            Expr::Lit(Value::Time(_)) => DataType::Time,
            Expr::Lit(Value::Str(_)) => DataType::Str,
            Expr::Var(i) | Expr::Index { base: i, .. } => match &self.vars[*i].ty {
                VarType::Elem(t) => *t,
                VarType::Block(_) => DataType::Bool,
            },
            Expr::Direct(a) => {
                if a.is_bit() {
                    DataType::Bool
                } else {
                    DataType::Int
                }
            }
            Expr::Member(slot, f) => match (&self.vars[*slot].ty, f) {
                (VarType::Block(k), Field::In(i)) => k.inputs()[*i].1,
                (VarType::Block(k), Field::Out(i)) => k.outputs()[*i].1,
                _ => DataType::Bool,
            },
            Expr::Unary(_, a) => self.il_type(a),
            Expr::Binary(op, a, b) => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                    DataType::Bool
                }
                BinOp::Or | BinOp::Xor | BinOp::And => self.il_type(a),
                _ => {
                    let (x, y) = (self.il_type(a), self.il_type(b));
                    if x == DataType::Lreal || y == DataType::Lreal {
                        DataType::Lreal
                    } else if x.is_real() || y.is_real() {
                        DataType::Real
                    } else {
                        x
                    }
                }
            },
            Expr::Call(..) => DataType::Lreal,
            Expr::UserCall { result, .. } => match &self.vars[*result].ty {
                VarType::Elem(t) => *t,
                VarType::Block(_) => DataType::Bool,
            },
        }
    }

    /// Writes the accumulator to its hidden variable; afterwards it is that variable.
    fn il_commit(&mut self, acc: &mut Acc, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        let Some(cur) = acc.cur.take() else {
            return Ok(());
        };
        let t = self.il_type(&cur);
        let slot = *acc
            .slots
            .entry(t.name())
            .or_insert_with(|| self.hidden(VarType::Elem(t)));
        if cur != Expr::Var(slot) {
            out.push(self.synth(line, StmtKind::Assign(Target::Var(slot), cur)));
        }
        acc.cur = Some(Expr::Var(slot));
        Ok(())
    }

    fn il_cur(&self, acc: &Acc, op: &str) -> Res<Expr> {
        match &acc.cur {
            Some(e) => Ok(e.clone()),
            None => self.err(format!(
                "`{op}` needs a value in the accumulator: start with LD"
            )),
        }
    }

    fn il_target(&self, e: Expr, op: &str) -> Res<Target> {
        match e {
            Expr::Var(i) if !self.vars[i].constant => Ok(Target::Var(i)),
            Expr::Direct(a) if a.space != crate::program::address::Space::Input => {
                Ok(Target::Direct(a))
            }
            Expr::Member(slot, Field::In(i)) => Ok(Target::Member(slot, i)),
            Expr::Index {
                base,
                lo,
                len,
                index,
            } => Ok(Target::Index {
                base,
                lo,
                len,
                index,
            }),
            _ => self.err(format!("`{op}` needs a variable it can write")),
        }
    }

    fn il_range(
        &mut self,
        instrs: &[Instr],
        lo: usize,
        hi: usize,
        acc: &mut Acc,
        // The instruction that starts the loop being compiled: its label is not a loop again.
        no_loop: Option<usize>,
    ) -> Res<Vec<Stmt>> {
        let mut out = Vec::new();
        let mut i = lo;
        while i < hi {
            let ins = &instrs[i];
            if let Some(label) = ins.label.as_deref()
                && no_loop != Some(i)
                && let Some(j) = (i + 1..hi).rev().find(|&j| {
                    instrs[j].op.starts_with("JMP") && self.il_jump_label(&instrs[j]) == label
                })
            {
                // A backward jump: the group from the label to the jump is a loop that goes
                // round again while the jump is taken. The scan watchdog still ends it.
                self.il_commit(acc, ins.line, &mut out)?;
                let again = self.hidden(VarType::Elem(DataType::Bool));
                out.push(self.synth(
                    ins.line,
                    StmtKind::Assign(Target::Var(again), Expr::Lit(Value::Bool(true))),
                ));
                let mut body = self.il_range(instrs, i, j, acc, Some(i))?;
                let jump = &instrs[j];
                self.il_commit(acc, jump.line, &mut body)?;
                let cond = match (jump.op.as_str(), acc.cur.clone()) {
                    ("JMP", _) => Expr::Lit(Value::Bool(true)),
                    ("JMPC", Some(c)) => c,
                    ("JMPCN", Some(c)) => Expr::Unary(UnOp::Not, Box::new(c)),
                    _ => {
                        return self
                            .err(format!("line {}: `{}` needs LD first", jump.line, jump.op));
                    }
                };
                body.insert(
                    0,
                    self.synth(
                        jump.line,
                        StmtKind::Assign(Target::Var(again), Expr::Lit(Value::Bool(false))),
                    ),
                );
                body.push(self.stmt(jump.line, StmtKind::Assign(Target::Var(again), cond)));
                out.push(self.synth(jump.line, StmtKind::While(Expr::Var(again), body)));
                // After the loop the accumulator holds what it held when the jump fell through.
                i = j + 1;
                continue;
            }
            if ins.op.starts_with("JMP") {
                let Some(Expr::Lit(Value::Int(n))) = &ins.operand else {
                    unreachable!("a jump carries its label number");
                };
                let target = self
                    .il_labels
                    .iter()
                    .find(|(_, v)| **v == *n)
                    .map(|(k, _)| k.clone())
                    .unwrap_or_default();
                let Some(k) = instrs
                    .iter()
                    .position(|x| x.label.as_deref() == Some(&target))
                else {
                    return self.err(format!("line {}: no label `{target}`", ins.line));
                };
                if k <= i {
                    return self.err(format!(
                        "line {}: `{}` jumps back to `{target}`, which another jump back to it \
                         or an enclosing jump already uses; a label takes one jump back",
                        ins.line, ins.op
                    ));
                }
                if k >= hi {
                    return self.err(format!(
                        "line {}: the jump to `{target}` crosses another jump; jumps must nest",
                        ins.line
                    ));
                }
                self.il_commit(acc, ins.line, &mut out)?;
                let cond = match (ins.op.as_str(), acc.cur.clone()) {
                    ("JMP", _) => Expr::Lit(Value::Bool(true)),
                    ("JMPC", Some(c)) => c,
                    ("JMPCN", Some(c)) => Expr::Unary(UnOp::Not, Box::new(c)),
                    _ => {
                        return self.err(format!("line {}: `{}` needs LD first", ins.line, ins.op));
                    }
                };
                let skip = self.hidden(VarType::Elem(DataType::Bool));
                out.push(self.synth(ins.line, StmtKind::Assign(Target::Var(skip), cond)));
                let before = acc.cur.clone();
                let mut inner = self.il_range(instrs, i + 1, k, acc, None)?;
                // Whichever way the program went, a later instruction reads the same hidden
                // variable; when the group left something of another type there, the
                // accumulator is undefined after the label and the next LD reloads it.
                let same = match (&before, &acc.cur) {
                    (Some(b), Some(c)) => self.il_type(b) == self.il_type(c),
                    (None, _) => false,
                    _ => false,
                };
                if same {
                    self.il_commit(acc, ins.line, &mut inner)?;
                } else {
                    acc.cur = None;
                }
                out.push(self.synth(
                    ins.line,
                    StmtKind::If(
                        vec![(Expr::Unary(UnOp::Not, Box::new(Expr::Var(skip))), inner)],
                        Vec::new(),
                    ),
                ));
                i = k;
                continue;
            }
            self.il_one(ins, acc, &mut out)?;
            i += 1;
        }
        Ok(out)
    }

    /// The lower-case label a jump names.
    fn il_jump_label(&self, ins: &Instr) -> String {
        let Some(Expr::Lit(Value::Int(n))) = &ins.operand else {
            return String::new();
        };
        self.il_labels
            .iter()
            .find(|(_, v)| **v == *n)
            .map(|(k, _)| k.clone())
            .unwrap_or_default()
    }

    fn il_one(&mut self, ins: &Instr, acc: &mut Acc, out: &mut Vec<Stmt>) -> Res<()> {
        let line = ins.line;
        let op = ins.op.as_str();
        let operand = || ins.operand.clone().expect("checked when read");
        match op {
            "LD" => acc.cur = Some(operand()),
            "LDN" => acc.cur = Some(Expr::Unary(UnOp::Not, Box::new(operand()))),
            "NOT" => {
                let c = self.il_cur(acc, op)?;
                acc.cur = Some(Expr::Unary(UnOp::Not, Box::new(c)));
            }
            "ST" | "STN" => {
                self.il_commit(acc, line, out)?;
                let c = self.il_cur(acc, op)?;
                let value = if op == "STN" {
                    Expr::Unary(UnOp::Not, Box::new(c))
                } else {
                    c
                };
                let target = self.il_target(operand(), op)?;
                out.push(self.stmt(line, StmtKind::Assign(target, value)));
            }
            "S" | "R" => {
                self.il_commit(acc, line, out)?;
                let c = self.il_cur(acc, op)?;
                let target = self.il_target(operand(), op)?;
                let set = self.stmt(
                    line,
                    StmtKind::Assign(target, Expr::Lit(Value::Bool(op == "S"))),
                );
                out.push(self.stmt(line, StmtKind::If(vec![(c, vec![set])], Vec::new())));
            }
            "RET" | "RETC" | "RETCN" => {
                self.il_commit(acc, line, out)?;
                let ret = self.stmt(line, StmtKind::Return);
                match op {
                    "RET" => out.push(ret),
                    "RETC" => {
                        let c = self.il_cur(acc, op)?;
                        out.push(self.stmt(line, StmtKind::If(vec![(c, vec![ret])], Vec::new())));
                    }
                    _ => {
                        let c = Expr::Unary(UnOp::Not, Box::new(self.il_cur(acc, op)?));
                        out.push(self.stmt(line, StmtKind::If(vec![(c, vec![ret])], Vec::new())));
                    }
                }
            }
            ")" => {
                let Some((bin, negated, saved)) = acc.stack.pop() else {
                    return self.err(format!("line {line}: `)` without a matching `(`"));
                };
                let inner = self.il_cur(acc, ")")?;
                let inner = if negated {
                    Expr::Unary(UnOp::Not, Box::new(inner))
                } else {
                    inner
                };
                let Some(left) = saved else {
                    return self.err(format!("line {line}: the group has nothing before it"));
                };
                acc.cur = Some(Expr::Binary(bin, Box::new(left), Box::new(inner)));
            }
            _ if op.ends_with('(') => {
                let (bin, negated) = binary(&op[..op.len() - 1]).expect("checked when read");
                let saved = acc.cur.take();
                acc.stack.push((bin, negated, saved));
                acc.cur = ins.operand.clone();
            }
            _ if op.starts_with("CAL") => {
                self.il_commit(acc, line, out)?;
                let Some(Expr::Lit(Value::Int(pos))) = ins.operand else {
                    unreachable!("a call carries its position");
                };
                let mut call = Vec::new();
                let saved = std::mem::replace(&mut self.pos, pos as usize);
                let r = self.il_call(&mut call);
                self.pos = saved;
                r?;
                match op {
                    "CAL" => out.extend(call),
                    _ => {
                        let c = self.il_cur(acc, op)?;
                        let c = if op == "CALCN" {
                            Expr::Unary(UnOp::Not, Box::new(c))
                        } else {
                            c
                        };
                        out.push(self.stmt(line, StmtKind::If(vec![(c, call)], Vec::new())));
                    }
                }
            }
            _ => {
                let Some((bin, negated)) = binary(op) else {
                    return self.err(format!("line {line}: `{op}` is not supported"));
                };
                let c = self.il_cur(acc, op)?;
                let rhs = operand();
                let rhs = if negated {
                    Expr::Unary(UnOp::Not, Box::new(rhs))
                } else {
                    rhs
                };
                acc.cur = Some(Expr::Binary(bin, Box::new(c), Box::new(rhs)));
            }
        }
        Ok(())
    }

    /// `name(args)` or `name` after CAL, compiled as the call statement of ST.
    fn il_call(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let line = self.line();
        // A call with no parentheses is a call with no arguments.
        let mut n = 1;
        while *self.tok_at(n) == Tok::Dot {
            n += 2;
        }
        if *self.tok_at(n) != Tok::LParen {
            let Tok::Ident(name) = self.tok().clone() else {
                return self.err("expected an instance name after CAL");
            };
            self.advance();
            return self.il_call_bare(&name, line, out);
        }
        self.il = true;
        let r = self.assignment_or_call(out);
        self.il = false;
        r
    }

    fn il_call_bare(&mut self, name: &str, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        if let Some(&slot) = self.names.get(&name.to_ascii_lowercase())
            && matches!(self.vars[slot].ty, VarType::Block(_))
        {
            out.push(self.stmt(
                line,
                StmtKind::CallFb {
                    slot,
                    args: Vec::new(),
                    outs: Vec::new(),
                },
            ));
            return Ok(());
        }
        if let Some(&body) = self.insts.get(&self.key(name)) {
            out.push(self.stmt(line, StmtKind::CallBody(body)));
            return Ok(());
        }
        self.err(format!("`{name}` is not a function block instance"))
    }
}
