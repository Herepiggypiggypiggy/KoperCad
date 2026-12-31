//! Sequential Function Chart (GRAFCET, IEC 60848 / IEC 61131-3 SFC) as text, lowered to ST.
//!
//! ```text
//! SFC "Mixing sequence"
//!     INITIAL STEP idle;
//!     STEP fill;
//!     STEP mix;
//!     ACTION fill: valve := TRUE; END_ACTION             (* runs every scan while the step is active *)
//!     ACTION mix ON ENTRY: batches := batches + 1; END_ACTION
//!     ACTION mix ON EXIT: stirrer := FALSE; END_ACTION
//!     ACTION mix: stirrer := TRUE; END_ACTION
//!     TRANSITION idle -> fill WHEN start;
//!     TRANSITION fill -> mix WHEN level_hi;
//!     TRANSITION mix -> idle WHEN mix_T.ET >= T#5s;
//!     TRANSITION idle -> left, right WHEN go;            (* parallel split: both start *)
//!     TRANSITION left, right -> idle WHEN both_done;     (* parallel join: waits for both *)
//! END_SFC;
//! ```
//!
//! Each step `name` gets a BOOL `name_X` (true while the step is active; watch it, read it in
//! ST) and a timer `name_T` whose `.ET` is the time since the step was entered (it stops counting at 24 h). The initial step
//! starts active. One scan: every transition is evaluated against the state at the start of the
//! scan (so a chain advances one step per scan), then the fired transitions leave their source
//! steps and enter their targets, entry and exit actions run, and the actions of every active
//! step run. A transition fires when all its source steps are active and its condition is true.
//! A step that two fired transitions both leave is left once; a step that is left and entered in
//! the same scan stays active.

use super::{Parser, Res};
use crate::program::ast::*;
use crate::program::blocks::{FbKind, Field};
use crate::program::lexer::Tok;
use crate::program::model::{SfcChart, SfcStep, SfcTransition};
use crate::program::value::{DataType, Value};

struct Action {
    step: usize,
    when: When,
    body: Vec<Stmt>,
}

#[derive(PartialEq)]
enum When {
    Active,
    Entry,
    Exit,
}

struct Trans {
    line: u32,
    from: Vec<usize>,
    to: Vec<usize>,
    cond: Expr,
    text: String,
}

impl Parser<'_> {
    fn sfc_var(&mut self, name: String, ty: VarType, init: Value, line: u32) -> Res<usize> {
        let (l, c) = (self.toks[self.pos].line, self.toks[self.pos].col);
        self.check_new_name(&name, l, c)?;
        let slot = self.vars.len();
        self.names.insert(name.to_ascii_lowercase(), slot);
        self.vars.push(VarDecl {
            name: format!("{}{name}", self.prefix),
            ty,
            class: VarClass::Local,
            address: None,
            init,
            block_init: Vec::new(),
            constant: false,
            retain: false,
            hidden: false,
            line,
        });
        Ok(slot)
    }

    fn sfc_step_ref(&self, name: &str, steps: &[(String, usize, usize)]) -> Res<usize> {
        steps
            .iter()
            .position(|(n, _, _)| n.eq_ignore_ascii_case(name))
            .map_or_else(
                || {
                    self.err(format!(
                        "`{name}` is not a step of this chart (declare it with STEP {name};)"
                    ))
                },
                Ok,
            )
    }

    fn sfc_names(&mut self, steps: &[(String, usize, usize)]) -> Res<Vec<usize>> {
        let mut out = vec![self.sfc_ref_one(steps)?];
        while self.accept(&Tok::Comma) {
            out.push(self.sfc_ref_one(steps)?);
        }
        Ok(out)
    }

    fn sfc_ref_one(&mut self, steps: &[(String, usize, usize)]) -> Res<usize> {
        let name = self.ident("a step name")?;
        let r = self.sfc_step_ref(&name, steps);
        // The error should point at the name, not at what follows it.
        if r.is_err() && self.pos > 0 {
            self.pos -= 1;
            let e = self.sfc_step_ref(&name, steps);
            self.pos += 1;
            return e;
        }
        r
    }

    pub(super) fn sfc_block(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let start_line = self.line();
        self.advance(); // SFC
        let title = if let Tok::Text(t) = self.tok().clone() {
            self.advance();
            t
        } else {
            format!("Chart {}", self.charts.len() + 1)
        };
        // (name, flag slot, timer slot)
        let mut steps: Vec<(String, usize, usize)> = Vec::new();
        let mut initial: Option<usize> = None;
        let mut actions: Vec<Action> = Vec::new();
        let mut trans: Vec<Trans> = Vec::new();
        while !self.is_kw("END_SFC") {
            if *self.tok() == Tok::Eof || self.is_kw("END_PROGRAM") {
                return self.err("SFC is never closed with END_SFC");
            }
            if self.accept(&Tok::Semi) {
                continue;
            }
            let line = self.line();
            let is_initial = self.accept_kw("INITIAL");
            if self.accept_kw("STEP") {
                let name = self.ident("a step name")?;
                self.expect(&Tok::Semi)?;
                let flag = self.sfc_var(
                    format!("{name}_X"),
                    VarType::Elem(DataType::Bool),
                    Value::Bool(is_initial),
                    line,
                )?;
                let timer = self.sfc_var(
                    format!("{name}_T"),
                    VarType::Block(FbKind::Ton),
                    Value::Bool(false),
                    line,
                )?;
                if is_initial {
                    if initial.is_some() {
                        return self.err("a chart has one INITIAL STEP");
                    }
                    initial = Some(steps.len());
                }
                steps.push((name, flag, timer));
            } else if is_initial {
                return self.err("INITIAL must be followed by STEP");
            } else if self.accept_kw("ACTION") {
                let name = self.ident("a step name")?;
                let step = self.sfc_step_ref(&name, &steps)?;
                let mut when = When::Active;
                if self.accept_kw("ON") {
                    when = if self.accept_kw("ENTRY") {
                        When::Entry
                    } else if self.accept_kw("EXIT") {
                        When::Exit
                    } else {
                        return self.err("after ON comes ENTRY or EXIT");
                    };
                }
                self.expect(&Tok::Colon)?;
                let body = self.statements()?;
                self.expect_kw("END_ACTION")?;
                self.accept(&Tok::Semi);
                actions.push(Action { step, when, body });
            } else if self.accept_kw("TRANSITION") {
                let from = self.sfc_names(&steps)?;
                self.expect(&Tok::Minus)?;
                self.expect(&Tok::Gt)?;
                let to = self.sfc_names(&steps)?;
                self.expect_kw("WHEN")?;
                let from_tok = self.pos;
                let cond = self.expr()?;
                let text = self.text(from_tok, self.pos);
                self.expect(&Tok::Semi)?;
                trans.push(Trans {
                    line,
                    from,
                    to,
                    cond,
                    text,
                });
            } else {
                return self.err(format!(
                    "in a chart: STEP, INITIAL STEP, ACTION or TRANSITION, found {}",
                    self.tok()
                ));
            }
        }
        self.advance(); // END_SFC
        self.accept(&Tok::Semi);
        let Some(_) = initial else {
            return self.err("a chart needs one INITIAL STEP");
        };
        if steps.is_empty() {
            return self.err("a chart needs steps");
        }
        let lit = |b: bool| Expr::Lit(Value::Bool(b));
        let var = |slot: usize| Expr::Var(slot);
        let mut fire: Vec<usize> = Vec::new();
        // 1. Which transitions fire, from the state at the start of the scan.
        for t in &trans {
            let f = self.hidden(VarType::Elem(DataType::Bool));
            let mut e = t.cond.clone();
            for &s in &t.from {
                e = Expr::Binary(BinOp::And, Box::new(var(steps[s].1)), Box::new(e));
            }
            out.push(self.stmt(t.line, StmtKind::Assign(Target::Var(f), e)));
            fire.push(f);
        }
        let when = |fire: usize, line: u32, body: Vec<Stmt>, p: &Self| {
            p.stmt(line, StmtKind::If(vec![(var(fire), body)], Vec::new()))
        };
        let set = |slot: usize, v: bool, line: u32, p: &Self| {
            p.stmt(line, StmtKind::Assign(Target::Var(slot), lit(v)))
        };
        // 2. Exit actions of the steps being left.
        for (k, t) in trans.iter().enumerate() {
            for &s in &t.from {
                for a in actions
                    .iter()
                    .filter(|a| a.step == s && a.when == When::Exit)
                {
                    out.push(when(fire[k], t.line, a.body.clone(), self));
                }
            }
        }
        // 3. Leave every source, then enter every target (a step left and entered stays active).
        for (k, t) in trans.iter().enumerate() {
            let body = t
                .from
                .iter()
                .map(|&s| set(steps[s].1, false, t.line, self))
                .collect();
            out.push(when(fire[k], t.line, body, self));
        }
        for (k, t) in trans.iter().enumerate() {
            let body =
                t.to.iter()
                    .map(|&s| set(steps[s].1, true, t.line, self))
                    .collect();
            out.push(when(fire[k], t.line, body, self));
        }
        // 4. Entry actions of the steps entered.
        for (k, t) in trans.iter().enumerate() {
            for &s in &t.to {
                for a in actions
                    .iter()
                    .filter(|a| a.step == s && a.when == When::Entry)
                {
                    out.push(when(fire[k], t.line, a.body.clone(), self));
                }
            }
        }
        // 5. The actions of every active step.
        for a in actions.iter().filter(|a| a.when == When::Active) {
            let line = a.body.first().map_or(start_line, |s| s.line);
            out.push(self.stmt(
                line,
                StmtKind::If(vec![(var(steps[a.step].1), a.body.clone())], Vec::new()),
            ));
        }
        // 6. The step timers run on the new state.
        for (_, flag, timer) in &steps {
            out.push(self.stmt(
                start_line,
                StmtKind::CallFb {
                    slot: *timer,
                    args: vec![(0, var(*flag)), (1, Expr::Lit(Value::Time(86_400_000_000)))],
                    outs: Vec::new(),
                },
            ));
        }
        let _ = Field::Out(0);
        let mut driven = Vec::new();
        for a in &actions {
            collect_outputs(&a.body, &self.vars, &mut driven);
        }
        driven.sort();
        driven.dedup();
        self.charts.push(SfcChart {
            driven,
            title,
            line: start_line,
            steps: steps
                .iter()
                .enumerate()
                .map(|(i, (name, flag, timer))| SfcStep {
                    name: name.clone(),
                    initial: initial == Some(i),
                    flag: *flag,
                    timer: *timer,
                })
                .collect(),
            transitions: trans
                .iter()
                .map(|t| SfcTransition {
                    from: t.from.clone(),
                    to: t.to.clone(),
                    condition: t.text.clone(),
                })
                .collect(),
        });
        Ok(())
    }
}

/// The direct addresses that `body` assigns, by name or by address.
fn collect_outputs(body: &[Stmt], vars: &[VarDecl], out: &mut Vec<crate::program::Address>) {
    for st in body {
        match &st.kind {
            StmtKind::Assign(Target::Var(slot), _) => {
                if let Some(a) = vars.get(*slot).and_then(|d| d.address) {
                    out.push(a);
                }
            }
            StmtKind::Assign(Target::Direct(a), _) => out.push(*a),
            StmtKind::If(arms, other) => {
                for (_, b) in arms {
                    collect_outputs(b, vars, out);
                }
                collect_outputs(other, vars, out);
            }
            StmtKind::Case(_, arms, other) => {
                for (_, b) in arms {
                    collect_outputs(b, vars, out);
                }
                collect_outputs(other, vars, out);
            }
            StmtKind::For { body, .. } | StmtKind::While(_, body) | StmtKind::Repeat(body, _) => {
                collect_outputs(body, vars, out);
            }
            _ => {}
        }
    }
}
