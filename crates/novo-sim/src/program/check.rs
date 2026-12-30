//! A program check: what a reader of the code would flag, found from the compiled program without
//! running it. Unused variables, values written and never read, values read and never written,
//! an output driven from two places, two variables on one address, an input that nothing reads,
//! a block that is declared and never called, and a loop that can only end by the watchdog.
//!
//! It works on the statements the compiler made, ladder included, and on the bodies of user
//! function blocks. It never says a program is correct: a clean check means these particular
//! mistakes are not there.

use std::collections::{BTreeMap, BTreeSet};

use super::address::{Address, Space};
use super::ast::{Expr, Stmt, StmtKind, Target, VarClass, VarType};
use super::model::Program;
use super::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Info => "note",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Unused,
    WrittenNeverRead,
    ReadNeverWritten,
    DoublyWritten,
    SharedAddress,
    InputNeverRead,
    OutputNeverWritten,
    BlockNeverCalled,
    EndlessLoop,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub level: Level,
    pub kind: Kind,
    /// The line to look at (0 when the finding is about the program as a whole).
    pub line: u32,
    pub message: String,
}

/// A statement that writes, with the branches it sits in: two writes are exclusive when some
/// branching statement sent them down different arms.
#[derive(Clone)]
struct Site {
    line: u32,
    path: Vec<(usize, usize)>,
    /// `Some(true)` / `Some(false)` when the value written is a literal bool: the set and reset
    /// of a latch.
    literal: Option<bool>,
}

#[derive(Default)]
struct Usage {
    reads: BTreeMap<usize, Vec<u32>>,
    writes: BTreeMap<usize, Vec<Site>>,
    direct_reads: BTreeSet<Address>,
    direct_writes: BTreeMap<Address, Vec<Site>>,
    called: BTreeSet<usize>,
    /// Bodies of user block instances that some statement runs.
    bodies_run: BTreeSet<usize>,
    endless: Vec<u32>,
    nodes: usize,
}

impl Usage {
    fn expr(&mut self, e: &Expr, line: u32) {
        match e {
            Expr::Lit(_) => {}
            Expr::Var(s) => self.reads.entry(*s).or_default().push(line),
            Expr::Direct(a) => {
                self.direct_reads.insert(*a);
            }
            Expr::Member(s, _) => self.reads.entry(*s).or_default().push(line),
            Expr::Unary(_, a) => self.expr(a, line),
            Expr::Binary(_, a, b) => {
                self.expr(a, line);
                self.expr(b, line);
            }
            Expr::Call(_, args) => args.iter().for_each(|a| self.expr(a, line)),
            Expr::Index {
                base, len, index, ..
            } => {
                for s in *base..*base + *len {
                    self.reads.entry(s).or_default().push(line);
                }
                self.expr(index, line);
            }
            Expr::UserCall { args, result, .. } => {
                for (slot, a) in args {
                    self.writes.entry(*slot).or_default().push(Site {
                        line,
                        path: Vec::new(),
                        literal: None,
                    });
                    self.expr(a, line);
                }
                self.reads.entry(*result).or_default().push(line);
            }
        }
    }

    fn write(&mut self, t: &Target, site: Site, value: Option<&Expr>) {
        let line = site.line;
        match t {
            Target::Var(s) => self.writes.entry(*s).or_default().push(site),
            Target::Direct(a) => self.direct_writes.entry(*a).or_default().push(site),
            Target::Member(s, _) => self.writes.entry(*s).or_default().push(site),
            Target::Index {
                base,
                lo,
                len,
                index,
            } => {
                // A constant index writes that one element; any other index may write any.
                match &**index {
                    Expr::Lit(Value::Int(i)) if *i >= *lo && ((*i - *lo) as usize) < *len => {
                        self.writes
                            .entry(*base + (*i - *lo) as usize)
                            .or_default()
                            .push(site);
                    }
                    _ => {
                        for s in *base..*base + *len {
                            self.writes.entry(s).or_default().push(site.clone());
                        }
                    }
                }
                self.expr(index, line);
            }
        }
        let _ = value;
    }

    fn block(&mut self, body: &[Stmt], path: &mut Vec<(usize, usize)>) {
        for s in body {
            self.stmt(s, path);
        }
    }

    fn stmt(&mut self, s: &Stmt, path: &mut Vec<(usize, usize)>) {
        let line = s.line;
        match &s.kind {
            StmtKind::Assign(t, e) => {
                self.expr(e, line);
                let literal = match e {
                    Expr::Lit(Value::Bool(b)) => Some(*b),
                    _ => None,
                };
                let site = Site {
                    line,
                    path: path.clone(),
                    literal,
                };
                self.write(t, site, Some(e));
            }
            StmtKind::If(arms, other) => {
                self.nodes += 1;
                let node = self.nodes;
                for (i, (c, body)) in arms.iter().enumerate() {
                    self.expr(c, line);
                    path.push((node, i));
                    self.block(body, path);
                    path.pop();
                }
                path.push((node, arms.len()));
                self.block(other, path);
                path.pop();
            }
            StmtKind::Case(sel, arms, other) => {
                self.expr(sel, line);
                self.nodes += 1;
                let node = self.nodes;
                for (i, (_, body)) in arms.iter().enumerate() {
                    path.push((node, i));
                    self.block(body, path);
                    path.pop();
                }
                path.push((node, arms.len()));
                self.block(other, path);
                path.pop();
            }
            StmtKind::For {
                var,
                from,
                to,
                by,
                body,
            } => {
                self.expr(from, line);
                self.expr(to, line);
                if let Some(b) = by {
                    self.expr(b, line);
                }
                self.writes.entry(*var).or_default().push(Site {
                    line,
                    path: Vec::new(),
                    literal: None,
                });
                self.reads.entry(*var).or_default().push(line);
                self.block(body, path);
            }
            StmtKind::While(c, body) => {
                self.expr(c, line);
                if matches!(c, Expr::Lit(Value::Bool(true))) && !has_exit(body) {
                    self.endless.push(line);
                }
                self.block(body, path);
            }
            StmtKind::Repeat(body, c) => {
                self.block(body, path);
                self.expr(c, line);
                if matches!(c, Expr::Lit(Value::Bool(false))) && !has_exit(body) {
                    self.endless.push(line);
                }
            }
            StmtKind::Exit | StmtKind::Continue | StmtKind::Return => {}
            StmtKind::CallBody(b) => {
                self.bodies_run.insert(*b);
            }
            StmtKind::CallFb { slot, args, outs } => {
                self.called.insert(*slot);
                for (_, a) in args {
                    self.expr(a, line);
                }
                for (_, t) in outs {
                    let site = Site {
                        line,
                        path: path.clone(),
                        literal: None,
                    };
                    self.write(t, site, None);
                }
            }
            StmtKind::Probe(_, e) => self.expr(e, line),
        }
    }
}

/// Whether the body of a loop can leave it: an EXIT of this loop, or a RETURN at any depth (a
/// RETURN inside an inner loop still leaves the outer one; an inner EXIT does not).
fn has_exit(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Exit | StmtKind::Return => true,
        StmtKind::If(arms, other) => arms.iter().any(|(_, b)| has_exit(b)) || has_exit(other),
        StmtKind::Case(_, arms, other) => arms.iter().any(|(_, b)| has_exit(b)) || has_exit(other),
        StmtKind::For { body, .. } | StmtKind::While(_, body) | StmtKind::Repeat(body, _) => {
            has_return(body)
        }
        _ => false,
    })
}

fn has_return(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return => true,
        StmtKind::If(arms, other) => arms.iter().any(|(_, b)| has_return(b)) || has_return(other),
        StmtKind::Case(_, arms, other) => {
            arms.iter().any(|(_, b)| has_return(b)) || has_return(other)
        }
        StmtKind::For { body, .. } | StmtKind::While(_, body) | StmtKind::Repeat(body, _) => {
            has_return(body)
        }
        _ => false,
    })
}

fn exclusive(a: &Site, b: &Site) -> bool {
    a.path
        .iter()
        .any(|(n, arm)| b.path.iter().any(|(m, other)| n == m && arm != other))
}

/// Writes that really overlap: not in different arms of one branch, and not just the set and the
/// reset of a latch.
fn overlapping(sites: &[Site]) -> Vec<&Site> {
    let mut clash: Vec<&Site> = Vec::new();
    for (i, a) in sites.iter().enumerate() {
        for b in &sites[i + 1..] {
            if exclusive(a, b) {
                continue;
            }
            if matches!((a.literal, b.literal), (Some(x), Some(y)) if x != y) {
                continue;
            }
            for s in [a, b] {
                if !clash.iter().any(|c| std::ptr::eq(*c, s)) {
                    clash.push(s);
                }
            }
        }
    }
    clash
}

/// Checks a program.
pub fn check(program: &Program) -> Vec<Finding> {
    check_with(program, &[])
}

/// Checks a program that something outside its text also writes: `outside_writes` names the
/// variables an operator panel (or a watch table) sets, which are then not "read but never
/// written".
pub fn check_with(program: &Program, outside_writes: &[String]) -> Vec<Finding> {
    let mut u = Usage::default();
    let mut path = Vec::new();
    u.block(&program.body, &mut path);
    for b in &program.bodies {
        u.block(b, &mut path);
    }
    // Chart steps and timers are used by the chart itself.
    let mut chart_slots: BTreeSet<usize> = BTreeSet::new();
    for c in &program.charts {
        for s in &c.steps {
            chart_slots.insert(s.flag);
            chart_slots.insert(s.timer);
        }
    }
    // A variable declared at an address writes and reads that address, so the program that also
    // names the address inline is one writer set: `q AT %QX0.0` and `%QX0.0 := ...`.
    let mut addr_writes: BTreeMap<Address, Vec<Site>> = u.direct_writes.clone();
    let mut addr_reads: BTreeSet<Address> = u.direct_reads.clone();
    for (slot, v) in program.vars.iter().enumerate() {
        if v.hidden {
            continue;
        }
        let Some(a) = v.address else { continue };
        if let Some(sites) = u.writes.get(&slot) {
            addr_writes
                .entry(a)
                .or_default()
                .extend(sites.iter().cloned());
        }
        if u.reads.contains_key(&slot) {
            addr_reads.insert(a);
        }
    }
    let mut out = Vec::new();
    let mut add = |level, kind, line, message: String| {
        out.push(Finding {
            level,
            kind,
            line,
            message,
        });
    };

    for (slot, v) in program.vars.iter().enumerate() {
        // Variables inside user block instances (`inst.x`) belong to the block, not to this
        // program's reader; hidden ones are the compiler's.
        if v.hidden || v.name.contains('.') || v.name.contains('(') || chart_slots.contains(&slot) {
            continue;
        }
        // An address named inline counts as a use of the variable declared there.
        let read =
            u.reads.contains_key(&slot) || v.address.is_some_and(|a| u.direct_reads.contains(&a));
        let written = u.writes.contains_key(&slot)
            || v.address.is_some_and(|a| u.direct_writes.contains_key(&a))
            || outside_writes
                .iter()
                .any(|n| n.eq_ignore_ascii_case(&v.name));
        let at_input = matches!(v.address, Some(a) if a.space == Space::Input);
        let at_output = matches!(v.address, Some(a) if a.space == Space::Output);
        if let VarType::Block(_) = v.ty {
            if !u.called.contains(&slot) {
                add(
                    Level::Warning,
                    Kind::BlockNeverCalled,
                    v.line,
                    format!(
                        "`{}` is declared but never called, so it never runs",
                        v.name
                    ),
                );
            }
            continue;
        }
        if !read && !written && v.address.is_none() && v.class != VarClass::Global {
            add(
                Level::Info,
                Kind::Unused,
                v.line,
                format!("`{}` is declared and never used", v.name),
            );
            continue;
        }
        if at_input && !read {
            add(
                Level::Info,
                Kind::InputNeverRead,
                v.line,
                format!(
                    "input `{}` ({}) is never read by the program",
                    v.name,
                    v.address.unwrap()
                ),
            );
        }
        if (at_output || v.class == VarClass::Output) && !written {
            add(
                Level::Warning,
                Kind::OutputNeverWritten,
                v.line,
                format!("output `{}` is never driven by the program", v.name),
            );
        }
        let output_like = at_output || v.class == VarClass::Output;
        if written && !read && !output_like && v.address.is_none() && v.class == VarClass::Local {
            add(
                Level::Info,
                Kind::WrittenNeverRead,
                v.line,
                format!("`{}` is written but its value is never used", v.name),
            );
        }
        if read
            && !written
            && !at_input
            && v.address.is_none()
            && !v.constant
            && v.class != VarClass::Input
            && v.class != VarClass::Global
        {
            add(
                Level::Warning,
                Kind::ReadNeverWritten,
                v.line,
                format!(
                    "`{}` is read but never written, so it always holds its start value",
                    v.name
                ),
            );
        }
        if let Some(sites) = u.writes.get(&slot) {
            let clash = overlapping(sites);
            if !clash.is_empty() && (output_like || v.class == VarClass::Local) {
                let lines: Vec<String> = {
                    let mut l: Vec<u32> = clash.iter().map(|s| s.line).collect();
                    l.sort_unstable();
                    l.dedup();
                    l.iter().map(u32::to_string).collect()
                };
                // A plain local written twice is common and fine; an output driven twice is
                // the classic mistake, the later one winning silently.
                let (level, what) = if output_like {
                    (Level::Warning, "output")
                } else {
                    (Level::Info, "variable")
                };
                if output_like || lines.len() > 2 {
                    add(
                        level,
                        Kind::DoublyWritten,
                        clash[0].line,
                        format!(
                            "{what} `{}` is written at lines {}; the last one in the scan wins",
                            v.name,
                            lines.join(", ")
                        ),
                    );
                }
            }
        }
    }

    for inst in &program.instances {
        if !u.bodies_run.contains(&inst.body) {
            add(
                Level::Warning,
                Kind::BlockNeverCalled,
                inst.line,
                format!(
                    "`{}` is declared but never called, so it never runs",
                    inst.name
                ),
            );
        }
    }

    // Direct addresses written inline, and addresses shared by two declarations.
    for a in u.direct_writes.keys() {
        let sites = &addr_writes[a];
        if !overlapping(sites).is_empty() {
            let what = if a.space == Space::Output {
                "output"
            } else {
                "memory address"
            };
            add(
                Level::Warning,
                Kind::DoublyWritten,
                sites[0].line,
                format!(
                    "{what} {a} is written in more than one place; the last one in the scan wins"
                ),
            );
        }
    }
    let _ = addr_reads;
    let declared: Vec<(Address, &str)> = program
        .vars
        .iter()
        .filter(|v| !v.hidden)
        .filter_map(|v| v.address.map(|a| (a, v.name.as_str())))
        .collect();
    let mut reported: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (i, (a, n)) in declared.iter().enumerate() {
        for (j, (b, m)) in declared.iter().enumerate().skip(i + 1) {
            if !a.overlaps(b) || !reported.insert((i, j)) {
                continue;
            }
            let text = if a == b {
                format!("{a} is used by {n} and {m}: two variables on one address")
            } else {
                format!(
                    "{a} ({n}) and {b} ({m}) cover the same storage: two variables on one address"
                )
            };
            add(Level::Error, Kind::SharedAddress, 0, text);
        }
    }
    for line in &u.endless {
        add(
            Level::Warning,
            Kind::EndlessLoop,
            *line,
            "this loop has no way out; the scan watchdog will stop it".into(),
        );
    }
    out.sort_by(|a, b| b.level.cmp(&a.level).then(a.line.cmp(&b.line)));
    out
}

/// The findings as plain text, one per line, for a report.
pub fn to_text(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return "No findings.".into();
    }
    findings
        .iter()
        .map(|f| {
            if f.line > 0 {
                format!("{} (line {}): {}", f.level.label(), f.line, f.message)
            } else {
                format!("{}: {}", f.level.label(), f.message)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where one variable of the program is read and written: for a cross-reference.
#[derive(Debug, Clone, PartialEq)]
pub struct VarRef {
    pub name: String,
    pub address: Option<Address>,
    pub class: VarClass,
    /// Lines that read it, once each, in order.
    pub reads: Vec<u32>,
    /// Lines that write it (or call a block that writes it), once each, in order.
    pub writes: Vec<u32>,
}

fn lines(v: Option<&Vec<u32>>) -> Vec<u32> {
    let mut l: Vec<u32> = v.cloned().unwrap_or_default();
    l.sort_unstable();
    l.dedup();
    l
}

/// Every named variable of the program with the lines that read and write it, and the lines that
/// name a direct address inline. Instance variables of user blocks (`inst.x`) and the compiler's
/// hidden ones are left out.
pub fn references(program: &Program) -> Vec<VarRef> {
    let mut u = Usage::default();
    let mut path = Vec::new();
    u.block(&program.body, &mut path);
    for b in &program.bodies {
        u.block(b, &mut path);
    }
    let mut out = Vec::new();
    for (slot, v) in program.vars.iter().enumerate() {
        if v.hidden || v.name.contains('.') || v.name.contains('(') {
            continue;
        }
        let writes = lines(
            u.writes
                .get(&slot)
                .map(|s| s.iter().map(|x| x.line).collect())
                .as_ref(),
        );
        out.push(VarRef {
            name: v.name.clone(),
            address: v.address,
            class: v.class,
            reads: lines(u.reads.get(&slot)),
            writes,
        });
    }
    out
}
