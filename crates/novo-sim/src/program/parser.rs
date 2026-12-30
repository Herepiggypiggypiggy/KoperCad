//! Structured Text and ladder notation to a [`Program`].
//!
//! Ladder is written as text, one rung per `RUNG`:
//!
//! ```text
//! RUNG "Seal-in"
//!   { [start] | [run] } -- [/stop] -- [/overload] -- (run);
//! ```
//!
//! `[x]` is a normally open contact, `[/x]` a normally closed one, `[P x]`
//! and `[N x]` rising and falling edge contacts, and `[count >= 5]` any
//! BOOL expression. `(x)` is an output coil, `(/x)` a negated one, `(S x)`
//! sets, `(R x)` resets, `(P x)` pulses for one scan, and `(x := expr)`
//! computes while power flows. `<t1: TON, PT := T#5s>` is a function block
//! box; power flow enters its first input and leaves by its first output.
//! `{ a | b }` is a parallel branch. Rungs compile to the same statements
//! Structured Text does, and can sit between ST statements.

use std::collections::{BTreeSet, HashMap};

/// A user program organisation unit found before the program is read.
#[derive(Clone)]
struct Pou {
    is_function: bool,
    name: String,
    ret: Option<String>,
    /// The first token after the header.
    start: usize,
}

/// A compiled function: body, input slots by lower-case name in order, result slot.
type Compiled = (usize, Vec<(String, usize)>, usize);

#[derive(Clone, Copy)]
struct ArrayInfo {
    base: usize,
    lo: i64,
    len: usize,
}

/// Most user function blocks nested in one another, and most elements of one array.
const MAX_POU_DEPTH: usize = 8;
const MAX_ARRAY: usize = 4096;

use super::address::{Address, Size, Space};
use super::ast::*;
use super::blocks::{FbKind, Field};
use super::lexer::{ParseError, Tok, Token, lex};
use super::model::{Element, ElementKind, Program, Rung};
use super::ops;
use super::value::{DataType, Value};

mod fbd;
mod il;
mod sfc;

type Res<T> = Result<T, ParseError>;

pub fn parse(source: &str) -> Res<Program> {
    let toks = lex(source)?;
    let mut p = Parser {
        src: source,
        toks,
        pos: 0,
        vars: Vec::new(),
        names: HashMap::new(),
        probes: 0,
        rungs: Vec::new(),
        no_gt: false,
        flow: None,
        scratch: Vec::new(),
        hidden_count: 0,
        addresses: BTreeSet::new(),
        nest: 0,
        expr_depth: 0,
        expr_nodes: 0,
        pous: HashMap::new(),
        prefix: String::new(),
        members: HashMap::new(),
        insts: HashMap::new(),
        instance_list: Vec::new(),
        arrays: HashMap::new(),
        structs: HashMap::new(),
        enums: HashMap::new(),
        enum_types: BTreeSet::new(),
        in_out: false,
        in_outs: BTreeSet::new(),
        struct_vars: BTreeSet::new(),
        struct_arrays: BTreeSet::new(),
        bodies: Vec::new(),
        funcs: HashMap::new(),
        compiling: Vec::new(),
        pou_depth: 0,
        il: false,
        il_labels: HashMap::new(),
        charts: Vec::new(),
    };
    p.program()
}

struct Parser<'a> {
    src: &'a str,
    toks: Vec<Token>,
    pos: usize,
    vars: Vec<VarDecl>,
    names: HashMap<String, usize>,
    probes: usize,
    rungs: Vec<Rung>,
    /// Inside a ladder box `<...>` a bare `>` closes it.
    no_gt: bool,
    flow: Option<usize>,
    scratch: Vec<(usize, usize)>,
    hidden_count: usize,
    addresses: BTreeSet<Address>,
    /// Current nesting of parentheses, NOT chains, statements and branches.
    nest: usize,
    expr_depth: usize,
    /// Operators and calls built in the expression being read.
    expr_nodes: usize,
    /// FUNCTION_BLOCK and FUNCTION definitions by lower-case name.
    pous: HashMap<String, Pou>,
    /// While a user block is compiled for an instance: `inst.` (with the instance's path).
    prefix: String,
    /// Variables of user block instances by lower-case path (`inst.out`): slot and class.
    members: HashMap<String, (usize, VarClass)>,
    /// User block instances by lower-case path: the index of their body.
    insts: HashMap<String, usize>,
    /// Every user block instance as declared, for the program check.
    instance_list: Vec<super::model::Instance>,
    arrays: HashMap<String, ArrayInfo>,
    /// `TYPE name : STRUCT ... END_STRUCT` definitions by lower-case name.
    structs: HashMap<String, Vec<StructField>>,
    /// Reading a `VAR_IN_OUT` block; and the keys of the in-out parameters read so far.
    /// Enumerators by lower-case name, and the enumeration type names.
    enums: HashMap<String, i64>,
    enum_types: BTreeSet<String>,
    in_out: bool,
    in_outs: BTreeSet<String>,
    /// Variables of a structure type, by key; their fields are in `members`.
    struct_vars: BTreeSet<String>,
    /// Arrays of structures, by key; each field is an array of its own under `key.field`.
    struct_arrays: BTreeSet<String>,
    bodies: Vec<Vec<Stmt>>,
    /// Compiled functions by lower-case name: body, input slots by lower-case name, result slot.
    funcs: HashMap<String, Compiled>,
    compiling: Vec<String>,
    pou_depth: usize,
    /// Inside `IL ... END_IL`: a call needs no `;`.
    il: bool,
    il_labels: HashMap<String, i64>,
    charts: Vec<crate::program::model::SfcChart>,
}

/// The value a variable target holds, for a variable that is passed both ways.
fn target_as_expr(t: &Target) -> Option<Expr> {
    Some(match t {
        Target::Var(s) => Expr::Var(*s),
        Target::Direct(a) => Expr::Direct(*a),
        Target::Index {
            base,
            lo,
            len,
            index,
        } => Expr::Index {
            base: *base,
            lo: *lo,
            len: *len,
            index: index.clone(),
        },
        _ => return None,
    })
}

/// One field of a `STRUCT`: an elementary type with its initial value.
#[derive(Clone)]
struct StructField {
    name: String,
    kind: FieldKind,
}

/// What a field holds: an elementary value, a structure defined earlier (nested), or an array of
/// an elementary type.
#[derive(Clone)]
enum FieldKind {
    Elem(DataType, Value),
    Struct(String),
    Array { lo: i64, len: usize, ty: DataType },
}

/// One elementary variable (or a row of them) a structure flattens to: the dotted path inside the
/// structure, its type, initial value and, for an array field, its bounds.
struct Leaf {
    path: String,
    ty: DataType,
    init: Value,
    array: Option<(i64, usize)>,
}

/// Deepest nesting the parser accepts, and most operators in one
/// expression: both keep the recursion of the parser and of the scan
/// shallow whatever text is pasted in.
const MAX_NEST: usize = 100;
const MAX_EXPR_NODES: usize = 500;

const BLOCK_END: &[&str] = &[
    "END_PROGRAM",
    "END_IL",
    "END_FBD",
    "END_SFC",
    "END_ACTION",
    "END_FUNCTION_BLOCK",
    "END_FUNCTION",
    "END_IF",
    "ELSIF",
    "ELSE",
    "END_CASE",
    "END_FOR",
    "END_WHILE",
    "END_REPEAT",
    "UNTIL",
];

impl Parser<'_> {
    // ---- token helpers ----------------------------------------------

    fn tok(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn tok_at(&self, n: usize) -> &Tok {
        let i = (self.pos + n).min(self.toks.len() - 1);
        &self.toks[i].tok
    }

    fn line(&self) -> u32 {
        self.toks[self.pos].line
    }

    fn err<T>(&self, message: impl Into<String>) -> Res<T> {
        let t = &self.toks[self.pos];
        Err(ParseError::new(t.line, t.col, message))
    }

    fn advance(&mut self) {
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
    }

    fn accept(&mut self, tok: &Tok) -> bool {
        if self.tok() == tok {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: &Tok) -> Res<()> {
        if self.accept(tok) {
            Ok(())
        } else {
            self.err(format!("expected {tok}, found {}", self.tok()))
        }
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.tok(), Tok::Ident(s) if s.eq_ignore_ascii_case(kw))
    }

    fn accept_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_kw(&mut self, kw: &str) -> Res<()> {
        if self.accept_kw(kw) {
            Ok(())
        } else {
            self.err(format!("expected {kw}, found {}", self.tok()))
        }
    }

    fn ident(&mut self, what: &str) -> Res<String> {
        if let Tok::Ident(s) = self.tok() {
            let s = s.clone();
            self.advance();
            Ok(s)
        } else {
            self.err(format!("expected {what}, found {}", self.tok()))
        }
    }

    fn enter(&mut self) -> Res<()> {
        self.nest += 1;
        if self.nest > MAX_NEST {
            return self.err(format!("nested more than {MAX_NEST} levels deep"));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.nest -= 1;
    }

    fn node(&mut self) -> Res<()> {
        self.expr_nodes += 1;
        if self.expr_nodes > MAX_EXPR_NODES {
            return self.err(format!(
                "expression has more than {MAX_EXPR_NODES} operators; split it"
            ));
        }
        Ok(())
    }

    /// `name:` where `name` is an enumerator: the next label of a CASE.
    fn at_enum_label(&self) -> bool {
        matches!(self.tok(), Tok::Ident(n) if self.enums.contains_key(&n.to_ascii_lowercase()))
            && matches!(self.tok_at(1), Tok::Colon | Tok::Comma | Tok::DotDot)
    }

    fn at_block_end(&self) -> bool {
        matches!(self.tok(), Tok::Eof) || BLOCK_END.iter().any(|kw| self.is_kw(kw))
    }

    /// The source text of tokens `from..to` (exclusive of `to`).
    fn text(&self, from: usize, to: usize) -> String {
        if to <= from {
            return String::new();
        }
        self.src[self.toks[from].start..self.toks[to - 1].end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    // ---- program and declarations -----------------------------------

    fn program(&mut self) -> Res<Program> {
        self.collect_pous()?;
        let mut name = String::from("Program");
        if self.accept_kw("PROGRAM") {
            name = self.ident("a program name")?;
        }
        while self.is_var_block() {
            self.var_block()?;
        }
        let body = self.statements()?;
        if self.is_kw("END_PROGRAM") {
            self.advance();
            self.accept(&Tok::Semi);
        }
        if *self.tok() != Tok::Eof {
            return self.err(format!("unexpected {}", self.tok()));
        }
        Ok(Program {
            name,
            vars: std::mem::take(&mut self.vars),
            body,
            bodies: std::mem::take(&mut self.bodies),
            rungs: std::mem::take(&mut self.rungs),
            charts: std::mem::take(&mut self.charts),
            probes: self.probes,
            addresses: std::mem::take(&mut self.addresses),
            instances: std::mem::take(&mut self.instance_list),
        })
    }

    fn is_var_block(&self) -> bool {
        [
            "VAR",
            "VAR_INPUT",
            "VAR_OUTPUT",
            "VAR_IN_OUT",
            "VAR_GLOBAL",
            "VAR_TEMP",
        ]
        .iter()
        .any(|kw| self.is_kw(kw))
    }

    fn var_block(&mut self) -> Res<()> {
        let Tok::Ident(kw) = self.tok().clone() else {
            unreachable!()
        };
        self.advance();
        let in_out = kw.eq_ignore_ascii_case("VAR_IN_OUT");
        if in_out && self.prefix.is_empty() {
            return self.err("VAR_IN_OUT belongs in a FUNCTION_BLOCK; a program has its variables");
        }
        if in_out && self.prefix.ends_with("().") {
            return self.err(
                "a FUNCTION has no VAR_IN_OUT; use a FUNCTION_BLOCK to change a caller's variable",
            );
        }
        self.in_out = in_out;
        let class = match kw.to_ascii_uppercase().as_str() {
            "VAR_INPUT" => VarClass::Input,
            "VAR_OUTPUT" => VarClass::Output,
            "VAR_GLOBAL" => VarClass::Global,
            _ => VarClass::Local,
        };
        let mut constant = false;
        let mut retain = false;
        while self.is_kw("CONSTANT") || self.is_kw("RETAIN") || self.is_kw("PERSISTENT") {
            constant |= self.is_kw("CONSTANT");
            retain |= self.is_kw("RETAIN") || self.is_kw("PERSISTENT");
            self.advance();
        }
        while !self.is_kw("END_VAR") {
            if *self.tok() == Tok::Eof {
                return self.err("VAR block is never closed with END_VAR");
            }
            self.declaration(class, constant, retain)?;
        }
        self.in_out = false;
        self.advance();
        self.accept(&Tok::Semi);
        Ok(())
    }

    fn declaration(&mut self, class: VarClass, constant: bool, retain: bool) -> Res<()> {
        let line = self.line();
        let mut names = vec![(
            self.line(),
            self.toks[self.pos].col,
            self.ident("a variable name")?,
        )];
        while self.accept(&Tok::Comma) {
            names.push((
                self.line(),
                self.toks[self.pos].col,
                self.ident("a variable name")?,
            ));
        }
        let mut address = None;
        if self.accept_kw("AT") {
            if names.len() > 1 {
                return self.err("AT can only follow a single variable name");
            }
            let Tok::Addr(a) = self.tok().clone() else {
                return self.err(format!(
                    "expected an address after AT, found {}",
                    self.tok()
                ));
            };
            self.advance();
            self.addresses.insert(a);
            address = Some(a);
        }
        self.expect(&Tok::Colon)?;
        let mut type_name = self.ident("a type")?;
        if self.enum_types.contains(&type_name.to_ascii_lowercase()) {
            type_name = "DINT".to_owned();
        }
        if type_name.eq_ignore_ascii_case("ARRAY") {
            return self.array_declaration(class, names, constant, retain, line);
        }
        if let Some(fields) = self.structs.get(&type_name.to_ascii_lowercase()).cloned() {
            return self.struct_declaration(class, names, &fields, address, constant, retain, line);
        }
        if self
            .pous
            .get(&type_name.to_ascii_lowercase())
            .is_some_and(|p| !p.is_function)
        {
            if address.is_some() {
                return self.err("a function block cannot sit at an address");
            }
            self.expect(&Tok::Semi)?;
            for (l, c, name) in names {
                self.check_new_name(&name, l, c)?;
                self.instantiate(&name, &type_name, line)?;
            }
            return Ok(());
        }
        if type_name.eq_ignore_ascii_case("STRING") && self.accept(&Tok::LBracket) {
            // STRING[n]: every STRING here holds up to 80 bytes whatever n says.
            self.case_int()?;
            self.expect(&Tok::RBracket)?;
        }
        let ty = if let Some(t) = DataType::parse(&type_name) {
            VarType::Elem(t)
        } else if let Some(k) = FbKind::parse(&type_name) {
            VarType::Block(k)
        } else {
            return self.err(format!(
                "unknown type `{type_name}` (supported: BOOL, SINT..LINT, USINT..ULINT, BYTE, WORD, DWORD, REAL, LREAL, TIME, TON, TOF, TP, CTU, CTD, CTUD, R_TRIG, F_TRIG, RS, SR)"
            ));
        };
        if let (Some(a), VarType::Elem(t)) = (address, &ty) {
            let bit_ok = a.is_bit() == (*t == DataType::Bool);
            if !bit_ok {
                return self.err(format!(
                    "{a} is a {} address, so the variable cannot be {t}",
                    if a.is_bit() { "bit" } else { "word" }
                ));
            }
            if a.size != Size::Bit && !t.is_integer() {
                return self.err(format!("{a} holds an integer, not {t}"));
            }
        } else if address.is_some() {
            return self.err("a function block cannot sit at an address");
        }
        let mut init = match &ty {
            VarType::Elem(t) => t.zero(),
            VarType::Block(_) => Value::Bool(false),
        };
        let mut block_init = Vec::new();
        if self.accept(&Tok::Assign) {
            match &ty {
                VarType::Elem(t) => {
                    let e = self.expr()?;
                    let v = self.fold(&e)?;
                    init = ops::store(*t, v).or_else(|m| self.err(m))?;
                }
                VarType::Block(kind) => {
                    self.expect(&Tok::LParen)?;
                    while *self.tok() != Tok::RParen {
                        let pname = self.ident("a parameter name")?;
                        let Some(Field::In(i)) = kind.field(&pname) else {
                            return self.err(format!(
                                "{kind:?} has no input `{pname}`",
                                kind = kind.name()
                            ));
                        };
                        self.expect(&Tok::Assign)?;
                        let e = self.expr()?;
                        let v = self.fold(&e)?;
                        let t = kind.inputs()[i].1;
                        block_init.push((i, ops::store(t, v).or_else(|m| self.err(m))?));
                        if !self.accept(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(&Tok::RParen)?;
                }
            }
        }
        self.expect(&Tok::Semi)?;
        for (l, c, name) in names {
            self.check_new_name(&name, l, c)?;
            self.names
                .insert(name.to_ascii_lowercase(), self.vars.len());
            if !self.prefix.is_empty() {
                self.members
                    .insert(self.key(&name), (self.vars.len(), class));
                if self.in_out {
                    self.in_outs.insert(self.key(&name));
                }
            }
            self.vars.push(VarDecl {
                name: format!("{}{name}", self.prefix),
                ty: ty.clone(),
                class,
                address,
                init,
                block_init: block_init.clone(),
                constant,
                retain,
                hidden: false,
                line,
            });
        }
        Ok(())
    }

    // ---- user function blocks, functions and arrays ---------------------

    /// `prefix + path`, lower case: how instances, members and arrays are found.
    fn key(&self, path: &str) -> String {
        format!("{}{path}", self.prefix).to_ascii_lowercase()
    }

    fn check_new_name(&self, name: &str, line: u32, col: u32) -> Res<()> {
        let lower = name.to_ascii_lowercase();
        if self.names.contains_key(&lower)
            || self.insts.contains_key(&self.key(name))
            || self.arrays.contains_key(&self.key(name))
            || self.struct_vars.contains(&self.key(name))
            || self.struct_arrays.contains(&self.key(name))
        {
            return Err(ParseError::new(
                line,
                col,
                format!("`{name}` is declared twice"),
            ));
        }
        Ok(())
    }

    /// Reads `FUNCTION_BLOCK`, `FUNCTION` and (refused) `TYPE` definitions in front of the program,
    /// remembering where each body starts. They are compiled when used.
    fn collect_pous(&mut self) -> Res<()> {
        loop {
            let is_function = if self.is_kw("FUNCTION_BLOCK") {
                false
            } else if self.is_kw("FUNCTION") {
                true
            } else if self.is_kw("TYPE") {
                self.type_definition()?;
                continue;
            } else {
                return Ok(());
            };
            self.advance();
            let name = self.ident("a name")?;
            let ret = if is_function {
                self.expect(&Tok::Colon)?;
                let t = self.ident("a return type")?;
                if DataType::parse(&t).is_none() {
                    return self.err(format!("a function returns an elementary type, not `{t}`"));
                }
                Some(t)
            } else {
                None
            };
            let end = if is_function {
                "END_FUNCTION"
            } else {
                "END_FUNCTION_BLOCK"
            };
            let start = self.pos;
            while !self.is_kw(end) {
                if *self.tok() == Tok::Eof {
                    return self.err(format!("`{name}` is never closed with {end}"));
                }
                self.advance();
            }
            self.advance();
            self.accept(&Tok::Semi);
            if FbKind::parse(&name).is_some() || Func::parse(&name).is_some() {
                return self.err(format!("`{name}` is a standard name; choose another"));
            }
            let lower = name.to_ascii_lowercase();
            if self.pous.contains_key(&lower) {
                return self.err(format!("`{name}` is defined twice"));
            }
            self.pous.insert(
                lower,
                Pou {
                    is_function,
                    name,
                    ret,
                    start,
                },
            );
        }
    }

    /// `TYPE name : STRUCT a, b : INT := 1; END_STRUCT END_TYPE`: elementary fields only.
    fn type_definition(&mut self) -> Res<()> {
        self.advance();
        let name = self.ident("a type name")?;
        self.expect(&Tok::Colon)?;
        if *self.tok() == Tok::LParen {
            return self.enumeration(&name);
        }
        if !self.is_kw("STRUCT") {
            return self.err(format!(
                "`{name}`: only STRUCT and enumeration types are supported, not aliases"
            ));
        }
        self.advance();
        let mut fields: Vec<StructField> = Vec::new();
        while !self.is_kw("END_STRUCT") {
            if *self.tok() == Tok::Eof {
                return self.err(format!("`{name}` is never closed with END_STRUCT"));
            }
            let mut names = vec![self.ident("a field name")?];
            while self.accept(&Tok::Comma) {
                names.push(self.ident("a field name")?);
            }
            self.expect(&Tok::Colon)?;
            let t = self.ident("a field type")?;
            let kind = if t.eq_ignore_ascii_case("ARRAY") {
                self.expect(&Tok::LBracket)?;
                let lo = self.case_int()?;
                self.expect(&Tok::DotDot)?;
                let hi = self.case_int()?;
                self.expect(&Tok::RBracket)?;
                self.expect_kw("OF")?;
                let et = self.ident("an element type")?;
                let Some(ty) = DataType::parse(&et) else {
                    return self.err(format!(
                        "an array field holds an elementary type (BOOL, INT, REAL, ...), not `{et}`"
                    ));
                };
                let count = i128::from(hi) - i128::from(lo) + 1;
                if count < 1 || count > MAX_ARRAY as i128 {
                    return self.err(format!(
                        "an array has 1 to {MAX_ARRAY} elements, [{lo}..{hi}] has {count}"
                    ));
                }
                FieldKind::Array {
                    lo,
                    len: count as usize,
                    ty,
                }
            } else if self.structs.contains_key(&t.to_ascii_lowercase()) {
                FieldKind::Struct(t.to_ascii_lowercase())
            } else {
                let Some(ty) = DataType::parse(&t) else {
                    return self.err(format!(
                        "a field holds an elementary type (BOOL, INT, REAL, ...), an array of one or a structure defined above, not `{t}`"
                    ));
                };
                let mut init = ty.zero();
                if self.accept(&Tok::Assign) {
                    let e = self.expr()?;
                    let v = self.fold(&e)?;
                    init = ops::store(ty, v).or_else(|m| self.err(m))?;
                }
                FieldKind::Elem(ty, init)
            };
            self.expect(&Tok::Semi)?;
            for n in names {
                if fields.iter().any(|f| f.name.eq_ignore_ascii_case(&n)) {
                    return self.err(format!("field `{n}` is declared twice in `{name}`"));
                }
                fields.push(StructField {
                    name: n,
                    kind: kind.clone(),
                });
            }
        }
        self.advance();
        self.accept(&Tok::Semi);
        self.expect_kw("END_TYPE")?;
        self.accept(&Tok::Semi);
        if fields.is_empty() {
            return self.err(format!("`{name}` has no fields"));
        }
        if fields.len() > MAX_ARRAY {
            return self.err(format!("`{name}` has more than {MAX_ARRAY} fields"));
        }
        let mut leaves = Vec::new();
        self.flatten(&fields, "", &mut leaves);
        let total: usize = leaves.iter().map(|l| l.array.map_or(1, |a| a.1)).sum();
        if total > MAX_ARRAY {
            return self.err(format!("`{name}` holds more than {MAX_ARRAY} values"));
        }
        let lower = name.to_ascii_lowercase();
        if DataType::parse(&name).is_some()
            || FbKind::parse(&name).is_some()
            || self.pous.contains_key(&lower)
            || self.structs.contains_key(&lower)
        {
            return self.err(format!("`{name}` is a standard name or defined twice"));
        }
        self.structs.insert(lower, fields);
        Ok(())
    }

    /// `TYPE Color : (red, green := 5, blue); END_TYPE`: the enumerators are whole-number
    /// constants (0, 1, ... unless set), and a variable of the type is a DINT.
    fn enumeration(&mut self, name: &str) -> Res<()> {
        self.advance();
        let mut next = 0i64;
        let mut count = 0;
        while *self.tok() != Tok::RParen {
            let e = self.ident("an enumerator name")?;
            if self.accept(&Tok::Assign) {
                next = self.case_int()?;
            }
            let lower = e.to_ascii_lowercase();
            if matches!(lower.as_str(), "true" | "false") || self.enums.contains_key(&lower) {
                return self.err(format!(
                    "enumerator `{e}` is a reserved word or defined twice"
                ));
            }
            self.enums.insert(lower, next);
            next += 1;
            count += 1;
            if count > MAX_ARRAY {
                return self.err(format!("`{name}` has more than {MAX_ARRAY} enumerators"));
            }
            if !self.accept(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RParen)?;
        self.accept(&Tok::Semi);
        self.expect_kw("END_TYPE")?;
        self.accept(&Tok::Semi);
        if count == 0 {
            return self.err(format!("`{name}` has no enumerators"));
        }
        let lower = name.to_ascii_lowercase();
        if DataType::parse(name).is_some()
            || FbKind::parse(name).is_some()
            || self.pous.contains_key(&lower)
            || self.structs.contains_key(&lower)
            || !self.enum_types.insert(lower)
        {
            return self.err(format!("`{name}` is a standard name or defined twice"));
        }
        Ok(())
    }

    /// `p : Point;` Each field becomes a variable `p.x`, found through the member table.
    #[allow(clippy::too_many_arguments)]
    fn struct_declaration(
        &mut self,
        class: VarClass,
        names: Vec<(u32, u32, String)>,
        fields: &[StructField],
        address: Option<Address>,
        constant: bool,
        retain: bool,
        line: u32,
    ) -> Res<()> {
        if address.is_some() {
            return self
                .err("a structure cannot sit at an address; place its fields in the program");
        }
        self.expect(&Tok::Semi)?;
        let mut leaves = Vec::new();
        self.flatten(fields, "", &mut leaves);
        for (l, c, name) in names {
            self.check_new_name(&name, l, c)?;
            self.struct_vars.insert(self.key(&name));
            for f in &leaves {
                match f.array {
                    None => {
                        let slot = self.vars.len();
                        self.members
                            .insert(self.key(&format!("{name}.{}", f.path)), (slot, class));
                        self.vars.push(VarDecl {
                            name: format!("{}{name}.{}", self.prefix, f.path),
                            ty: VarType::Elem(f.ty),
                            class,
                            address: None,
                            init: f.init,
                            block_init: Vec::new(),
                            constant,
                            retain,
                            hidden: false,
                            line,
                        });
                    }
                    Some((lo, len)) => {
                        let base = self.vars.len();
                        for i in 0..len {
                            self.vars.push(VarDecl {
                                name: format!(
                                    "{}{name}.{}[{}]",
                                    self.prefix,
                                    f.path,
                                    lo + i as i64
                                ),
                                ty: VarType::Elem(f.ty),
                                class,
                                address: None,
                                init: f.ty.zero(),
                                block_init: Vec::new(),
                                constant,
                                retain,
                                hidden: false,
                                line,
                            });
                        }
                        self.arrays.insert(
                            self.key(&format!("{name}.{}", f.path)),
                            ArrayInfo { base, lo, len },
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// The elementary variables a list of fields comes to, nested structures included.
    fn flatten(&self, fields: &[StructField], prefix: &str, out: &mut Vec<Leaf>) {
        for f in fields {
            let path = if prefix.is_empty() {
                f.name.clone()
            } else {
                format!("{prefix}.{}", f.name)
            };
            match &f.kind {
                FieldKind::Elem(ty, init) => out.push(Leaf {
                    path,
                    ty: *ty,
                    init: *init,
                    array: None,
                }),
                FieldKind::Array { lo, len, ty } => out.push(Leaf {
                    path,
                    ty: *ty,
                    init: ty.zero(),
                    array: Some((*lo, *len)),
                }),
                FieldKind::Struct(t) => {
                    if let Some(inner) = self.structs.get(t) {
                        self.flatten(inner, &path, out);
                    }
                }
            }
        }
    }

    /// Reads a user block's declarations and body with `prefix` in front of its variable names.
    /// Returns the body and, for a function, the slot of its result.
    fn compile_pou(&mut self, pou: &Pou, prefix: String) -> Res<(Vec<Stmt>, Option<usize>)> {
        if self.pou_depth >= MAX_POU_DEPTH {
            return self.err(format!(
                "function blocks nested more than {MAX_POU_DEPTH} levels deep (a block that contains itself?)"
            ));
        }
        let saved_pos = self.pos;
        let saved_names = std::mem::take(&mut self.names);
        let saved_prefix = std::mem::replace(&mut self.prefix, prefix);
        let saved_gt = std::mem::replace(&mut self.no_gt, false);
        self.pos = pou.start;
        self.pou_depth += 1;
        let result = self.compile_pou_inner(pou);
        self.pou_depth -= 1;
        self.pos = saved_pos;
        self.names = saved_names;
        self.prefix = saved_prefix;
        self.no_gt = saved_gt;
        result
    }

    fn compile_pou_inner(&mut self, pou: &Pou) -> Res<(Vec<Stmt>, Option<usize>)> {
        let mut result = None;
        if let Some(t) = &pou.ret {
            let ty = DataType::parse(t).expect("checked when collected");
            let slot = self.vars.len();
            self.names.insert(pou.name.to_ascii_lowercase(), slot);
            self.vars.push(VarDecl {
                name: format!("{}{}", self.prefix, pou.name),
                ty: VarType::Elem(ty),
                class: VarClass::Local,
                address: None,
                init: ty.zero(),
                block_init: Vec::new(),
                constant: false,
                retain: false,
                hidden: false,
                line: self.line(),
            });
            result = Some(slot);
        }
        while self.is_var_block() {
            self.var_block()?;
        }
        let body = self.statements()?;
        self.expect_kw(if pou.is_function {
            "END_FUNCTION"
        } else {
            "END_FUNCTION_BLOCK"
        })?;
        Ok((body, result))
    }

    /// A user function block instance: its variables join the program as `inst.x`, its body is
    /// compiled once for this instance and run by `inst(...)`.
    fn instantiate(&mut self, name: &str, type_name: &str, line: u32) -> Res<()> {
        let pou = self.pous[&type_name.to_ascii_lowercase()].clone();
        let path = format!("{}{name}", self.prefix);
        let prefix = format!("{path}.");
        let (body, _) = self.compile_pou(&pou, prefix)?;
        self.bodies.push(body);
        self.insts
            .insert(path.to_ascii_lowercase(), self.bodies.len() - 1);
        self.instance_list.push(super::model::Instance {
            name: path,
            body: self.bodies.len() - 1,
            line,
        });
        Ok(())
    }

    /// The compiled function `name`: body, inputs in declaration order, result slot.
    fn function(&mut self, name: &str) -> Res<Compiled> {
        let lower = name.to_ascii_lowercase();
        if let Some(f) = self.funcs.get(&lower) {
            return Ok(f.clone());
        }
        if self.compiling.contains(&lower) {
            return self.err(format!("`{name}` calls itself; recursion is not allowed"));
        }
        let pou = self.pous[&lower].clone();
        let prefix = format!("{}().", pou.name);
        let first = self.vars.len();
        self.compiling.push(lower.clone());
        let compiled = self.compile_pou(&pou, prefix.clone());
        self.compiling.pop();
        let (body, result) = compiled?;
        self.bodies.push(body);
        let inputs = self.vars[first..]
            .iter()
            .enumerate()
            .filter(|(_, v)| v.class == VarClass::Input)
            .map(|(i, v)| (v.name[prefix.len()..].to_ascii_lowercase(), first + i))
            .collect();
        let f = (
            self.bodies.len() - 1,
            inputs,
            result.expect("a function has a result"),
        );
        self.funcs.insert(lower, f.clone());
        Ok(f)
    }

    /// `ARRAY [lo..hi] OF type`: `hi - lo + 1` variables in a row, found through [`Expr::Index`].
    fn array_declaration(
        &mut self,
        class: VarClass,
        names: Vec<(u32, u32, String)>,
        constant: bool,
        retain: bool,
        line: u32,
    ) -> Res<()> {
        self.expect(&Tok::LBracket)?;
        let lo = self.case_int()?;
        self.expect(&Tok::DotDot)?;
        let hi = self.case_int()?;
        self.expect(&Tok::RBracket)?;
        self.expect_kw("OF")?;
        let type_name = self.ident("an element type")?;
        let struct_fields = self.structs.get(&type_name.to_ascii_lowercase()).cloned();
        let t = match DataType::parse(&type_name) {
            Some(t) => t,
            None if struct_fields.is_some() => DataType::Int,
            None => {
                return self.err(format!(
                    "an array holds an elementary type (BOOL, INT, REAL, ...) or a structure, not `{type_name}`"
                ));
            }
        };
        // i128 so that bounds at the ends of the i64 range cannot overflow.
        let count = i128::from(hi) - i128::from(lo) + 1;
        if count < 1 || count > MAX_ARRAY as i128 {
            return self.err(format!(
                "an array has 1 to {MAX_ARRAY} elements, [{lo}..{hi}] has {count}"
            ));
        }
        self.expect(&Tok::Semi)?;
        let len = count as usize;
        if let Some(fields) = struct_fields {
            let mut leaves = Vec::new();
            self.flatten(&fields, "", &mut leaves);
            if leaves.iter().any(|l| l.array.is_some()) {
                return self.err("an array of structures cannot hold an array field");
            }
            if leaves.len() * len > MAX_ARRAY {
                return self.err(format!(
                    "an array of structures holds at most {MAX_ARRAY} values in all"
                ));
            }
            for (l, c, name) in names {
                self.check_new_name(&name, l, c)?;
                self.struct_arrays.insert(self.key(&name));
                for f in &leaves {
                    let base = self.vars.len();
                    for i in 0..len {
                        self.vars.push(VarDecl {
                            name: format!("{}{name}[{}].{}", self.prefix, lo + i as i64, f.path),
                            ty: VarType::Elem(f.ty),
                            class,
                            address: None,
                            init: f.init,
                            block_init: Vec::new(),
                            constant,
                            retain,
                            hidden: false,
                            line,
                        });
                    }
                    self.arrays.insert(
                        self.key(&format!("{name}.{}", f.path)),
                        ArrayInfo { base, lo, len },
                    );
                }
            }
            return Ok(());
        }
        for (l, c, name) in names {
            self.check_new_name(&name, l, c)?;
            let base = self.vars.len();
            for i in 0..len {
                self.vars.push(VarDecl {
                    name: format!("{}{name}[{}]", self.prefix, lo + i as i64),
                    ty: VarType::Elem(t),
                    class,
                    address: None,
                    init: t.zero(),
                    block_init: Vec::new(),
                    constant,
                    retain,
                    hidden: false,
                    line,
                });
            }
            self.arrays
                .insert(self.key(&name), ArrayInfo { base, lo, len });
        }
        Ok(())
    }

    /// `.a.b` after a name that is not a plain variable: the dotted path.
    fn dotted(&mut self, first: &str) -> String {
        let mut path = first.to_owned();
        while *self.tok() == Tok::Dot
            && let Tok::Ident(next) = self.tok_at(1).clone()
        {
            self.advance();
            self.advance();
            path.push('.');
            path.push_str(&next);
        }
        path
    }

    /// `[i].field.path` after the name of an array of structures: the array of that field and the
    /// index expression.
    fn struct_array_field(&mut self, name: &str) -> Res<(ArrayInfo, Box<Expr>)> {
        self.expect(&Tok::LBracket)?;
        let saved = std::mem::replace(&mut self.no_gt, false);
        let e = self.expr()?;
        self.no_gt = saved;
        self.expect(&Tok::RBracket)?;
        self.expect(&Tok::Dot)?;
        let mut path = format!("{name}.{}", self.ident("a field name")?);
        while self.accept(&Tok::Dot) {
            path.push('.');
            path.push_str(&self.ident("a field name")?);
        }
        match self.arrays.get(&self.key(&path)).copied() {
            Some(a) => Ok((a, Box::new(e))),
            None => self.err(format!("`{path}` is not a field of the structure array")),
        }
    }

    /// `[index]` after an array name.
    fn index_of(&mut self, a: ArrayInfo) -> Res<(usize, i64, usize, Box<Expr>)> {
        self.expect(&Tok::LBracket)?;
        let saved = std::mem::replace(&mut self.no_gt, false);
        let e = self.expr()?;
        self.no_gt = saved;
        self.expect(&Tok::RBracket)?;
        Ok((a.base, a.lo, a.len, Box::new(e)))
    }

    /// The end of a call statement: `;`, optional in an instruction list.
    fn end_call(&mut self) -> Res<()> {
        if self.il {
            self.accept(&Tok::Semi);
            Ok(())
        } else {
            self.expect(&Tok::Semi)
        }
    }

    /// A user variable that `names` does not hold: a member of a block instance, or an array.
    /// `None` (with the position unchanged) when `name` is neither.
    fn user_value(&mut self, name: &str) -> Res<Option<Expr>> {
        let start = self.pos;
        let path = self.dotted(name);
        let key = self.key(&path);
        if self.struct_arrays.contains(&key) && *self.tok() == Tok::LBracket {
            let (a, index) = self.struct_array_field(&path)?;
            return Ok(Some(Expr::Index {
                base: a.base,
                lo: a.lo,
                len: a.len,
                index,
            }));
        }
        if let Some(&a) = self.arrays.get(&key)
            && *self.tok() == Tok::LBracket
        {
            let (base, lo, len, index) = self.index_of(a)?;
            return Ok(Some(Expr::Index {
                base,
                lo,
                len,
                index,
            }));
        }
        if let Some(&(slot, _)) = self.members.get(&key) {
            return Ok(Some(Expr::Var(slot)));
        }
        self.pos = start;
        Ok(None)
    }

    /// The user-block counterpart of [`Parser::user_value`] for a write.
    fn user_target(&mut self, name: &str) -> Res<Option<Target>> {
        let start = self.pos;
        let path = self.dotted(name);
        let key = self.key(&path);
        if self.struct_arrays.contains(&key) && *self.tok() == Tok::LBracket {
            let (a, index) = self.struct_array_field(&path)?;
            if self.vars[a.base].constant {
                return self.err(format!("`{name}` is a constant"));
            }
            return Ok(Some(Target::Index {
                base: a.base,
                lo: a.lo,
                len: a.len,
                index,
            }));
        }
        if let Some(&a) = self.arrays.get(&key)
            && *self.tok() == Tok::LBracket
        {
            let (base, lo, len, index) = self.index_of(a)?;
            if self.vars[base].constant {
                return self.err(format!("`{name}` is a constant"));
            }
            return Ok(Some(Target::Index {
                base,
                lo,
                len,
                index,
            }));
        }
        if let Some(&(slot, class)) = self.members.get(&key) {
            if self.vars[slot].constant {
                return self.err(format!("`{path}` is a constant"));
            }
            let _ = class;
            return Ok(Some(Target::Var(slot)));
        }
        self.pos = start;
        Ok(None)
    }

    /// `inst(` or `outer.inner(` where the path names a user block instance: its key and the
    /// number of tokens before the `(`.
    fn user_call_at(&self) -> Option<(String, usize)> {
        let Tok::Ident(first) = self.tok() else {
            return None;
        };
        let mut path = first.clone();
        let mut n = 1;
        while *self.tok_at(n) == Tok::Dot {
            let Tok::Ident(next) = self.tok_at(n + 1) else {
                return None;
            };
            path.push('.');
            path.push_str(next);
            n += 2;
        }
        (*self.tok_at(n) == Tok::LParen && self.insts.contains_key(&self.key(&path)))
            .then(|| (self.key(&path), n))
    }

    fn user_call(&mut self, key: String, tokens: usize, out: &mut Vec<Stmt>) -> Res<()> {
        let line = self.line();
        for _ in 0..=tokens {
            self.advance();
        }
        let mut outs = Vec::new();
        let mut given: Vec<String> = Vec::new();
        while *self.tok() != Tok::RParen {
            let pname = self.ident("a parameter name")?;
            let member = format!("{key}.{}", pname.to_ascii_lowercase());
            let Some(&(slot, class)) = self.members.get(&member) else {
                return self.err(format!("`{pname}` is not a parameter of this block"));
            };
            if self.in_outs.contains(&member) {
                self.expect(&Tok::Assign)?;
                // The caller's variable goes in before the body runs and comes back out after.
                let target = self.target()?;
                let Some(value) = target_as_expr(&target) else {
                    return self.err(format!("`{pname}` needs a variable of the caller"));
                };
                out.push(self.stmt(line, StmtKind::Assign(Target::Var(slot), value)));
                outs.push((slot, target));
                given.push(member);
            } else if self.accept(&Tok::Assign) {
                if class != VarClass::Input {
                    return self.err(format!("`{pname}` is not an input"));
                }
                let e = self.expr()?;
                out.push(self.stmt(line, StmtKind::Assign(Target::Var(slot), e)));
            } else if self.accept(&Tok::Arrow) {
                if class != VarClass::Output {
                    return self.err(format!("`{pname}` is not an output"));
                }
                outs.push((slot, self.target()?));
            } else {
                return self.err(format!("expected `:=` or `=>` after `{pname}`"));
            }
            if !self.accept(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RParen)?;
        self.end_call()?;
        let wanted = format!("{key}.");
        if let Some(missing) = self.in_outs.iter().find(|m| {
            m.starts_with(&wanted) && !m[wanted.len()..].contains('.') && !given.contains(m)
        }) {
            return self.err(format!(
                "`{}` is a VAR_IN_OUT and must be given a variable in the call",
                &missing[wanted.len()..]
            ));
        }
        let body = self.insts[&key];
        out.push(self.stmt(line, StmtKind::CallBody(body)));
        for (slot, target) in outs {
            out.push(self.stmt(line, StmtKind::Assign(target, Expr::Var(slot))));
        }
        Ok(())
    }

    /// `f(a, b)` or `f(x := a)` of a user function, in an expression.
    fn user_function_call(&mut self, name: &str) -> Res<Expr> {
        let (body, inputs, result) = self.function(name)?;
        self.expect(&Tok::LParen)?;
        self.node()?;
        let saved = std::mem::replace(&mut self.no_gt, false);
        let mut args: Vec<(usize, Expr)> = Vec::new();
        let mut position = 0;
        while *self.tok() != Tok::RParen {
            let slot = if let Tok::Ident(pname) = self.tok().clone()
                && *self.tok_at(1) == Tok::Assign
            {
                self.advance();
                self.advance();
                match inputs
                    .iter()
                    .find(|(n, _)| *n == pname.to_ascii_lowercase())
                {
                    Some((_, s)) => *s,
                    None => return self.err(format!("`{pname}` is not an input of {name}")),
                }
            } else {
                let Some((_, s)) = inputs.get(position) else {
                    return self.err(format!("{name} takes {} argument(s)", inputs.len()));
                };
                position += 1;
                *s
            };
            args.push((slot, self.expr()?));
            if !self.accept(&Tok::Comma) {
                break;
            }
        }
        self.no_gt = saved;
        self.expect(&Tok::RParen)?;
        if args.len() != inputs.len() {
            return self.err(format!(
                "{name} takes {} argument(s), found {}",
                inputs.len(),
                args.len()
            ));
        }
        Ok(Expr::UserCall { body, args, result })
    }

    /// Declares a compiler-made variable.
    fn hidden(&mut self, ty: VarType) -> usize {
        self.hidden_count += 1;
        let init = match &ty {
            VarType::Elem(t) => t.zero(),
            VarType::Block(_) => Value::Bool(false),
        };
        self.vars.push(VarDecl {
            name: format!("__{}", self.hidden_count),
            ty,
            class: VarClass::Local,
            address: None,
            init,
            block_init: Vec::new(),
            constant: false,
            retain: false,
            hidden: true,
            line: 0,
        });
        self.vars.len() - 1
    }

    /// Evaluates a constant expression (initial values).
    fn fold(&self, e: &Expr) -> Res<Value> {
        fn go(vars: &[VarDecl], e: &Expr) -> Result<Value, String> {
            match e {
                Expr::Lit(v) => Ok(*v),
                Expr::Var(i) if vars[*i].constant => Ok(vars[*i].init),
                Expr::Unary(op, a) => ops::unary(*op, go(vars, a)?),
                Expr::Binary(op, a, b) => ops::binary(*op, go(vars, a)?, go(vars, b)?),
                Expr::Call(f, args) => {
                    let vals = args
                        .iter()
                        .map(|a| go(vars, a))
                        .collect::<Result<Vec<_>, _>>()?;
                    ops::call(f, &vals)
                }
                _ => Err("an initial value must be a constant".into()),
            }
        }
        go(&self.vars, e).or_else(|m| self.err(m))
    }

    // ---- statements ---------------------------------------------------

    fn statements(&mut self) -> Res<Vec<Stmt>> {
        let mut out = Vec::new();
        while !self.at_block_end() {
            self.statement(&mut out)?;
        }
        Ok(out)
    }

    fn stmt(&self, line: u32, kind: StmtKind) -> Stmt {
        Stmt {
            line,
            kind,
            synthetic: false,
        }
    }

    /// A statement the compiler adds: it runs, but the profile and the coverage skip it.
    fn synth(&self, line: u32, kind: StmtKind) -> Stmt {
        Stmt {
            synthetic: true,
            ..self.stmt(line, kind)
        }
    }

    fn statement(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        self.enter()?;
        let r = self.statement_inner(out);
        self.leave();
        r
    }

    fn statement_inner(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let line = self.line();
        if self.accept(&Tok::Semi) {
            return Ok(());
        }
        let Tok::Ident(word) = self.tok().clone() else {
            if let Tok::Addr(_) = self.tok() {
                return self.assignment(out);
            }
            return self.err(format!("expected a statement, found {}", self.tok()));
        };
        match word.to_ascii_uppercase().as_str() {
            "IF" => return self.st_if(line, out),
            "CASE" => return self.st_case(line, out),
            "FOR" => return self.st_for(line, out),
            "WHILE" => return self.st_while(line, out),
            "REPEAT" => return self.st_repeat(line, out),
            "EXIT" | "CONTINUE" | "RETURN" => {
                self.advance();
                self.expect(&Tok::Semi)?;
                let kind = match word.to_ascii_uppercase().as_str() {
                    "EXIT" => StmtKind::Exit,
                    "CONTINUE" => StmtKind::Continue,
                    _ => StmtKind::Return,
                };
                out.push(self.stmt(line, kind));
            }
            "RUNG" => return self.rung(out),
            "FBD"
                if !matches!(
                    self.tok_at(1),
                    Tok::Assign | Tok::Dot | Tok::LBracket | Tok::LParen
                ) =>
            {
                return self.fbd_block(out);
            }
            "SFC"
                if !matches!(
                    self.tok_at(1),
                    Tok::Assign | Tok::Dot | Tok::LBracket | Tok::LParen
                ) =>
            {
                return self.sfc_block(out);
            }
            "IL" if !matches!(
                self.tok_at(1),
                Tok::Assign | Tok::Dot | Tok::LBracket | Tok::LParen
            ) =>
            {
                return self.il_block(out);
            }
            _ => return self.assignment_or_call(out),
        }
        Ok(())
    }

    /// One statement kind per function: the debug frame of the recursion stays small.
    #[inline(never)]
    fn st_if(&mut self, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance();
        let mut arms = Vec::new();
        let cond = self.expr()?;
        self.expect_kw("THEN")?;
        arms.push((cond, self.statements()?));
        let mut other = Vec::new();
        loop {
            if self.accept_kw("ELSIF") {
                let c = self.expr()?;
                self.expect_kw("THEN")?;
                arms.push((c, self.statements()?));
            } else if self.accept_kw("ELSE") {
                other = self.statements()?;
            } else {
                break;
            }
        }
        self.expect_kw("END_IF")?;
        self.accept(&Tok::Semi);
        out.push(self.stmt(line, StmtKind::If(arms, other)));
        Ok(())
    }

    /// One statement kind per function: the debug frame of the recursion stays small.
    #[inline(never)]
    fn st_case(&mut self, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance();
        let sel = self.expr()?;
        self.expect_kw("OF")?;
        let mut arms = Vec::new();
        let mut other = Vec::new();
        loop {
            if self.accept_kw("ELSE") {
                other = self.statements()?;
                break;
            }
            if self.is_kw("END_CASE") {
                break;
            }
            let mut labels = Vec::new();
            loop {
                let lo = self.case_int()?;
                if self.accept(&Tok::DotDot) {
                    let hi = self.case_int()?;
                    labels.push(CaseLabel::Range(lo, hi));
                } else {
                    labels.push(CaseLabel::Value(lo));
                }
                if !self.accept(&Tok::Comma) {
                    break;
                }
            }
            self.expect(&Tok::Colon)?;
            let mut body = Vec::new();
            while !matches!(self.tok(), Tok::Int(_) | Tok::Minus)
                && !self.at_enum_label()
                && !self.at_block_end()
            {
                self.statement(&mut body)?;
            }
            arms.push((labels, body));
        }
        self.expect_kw("END_CASE")?;
        self.accept(&Tok::Semi);
        out.push(self.stmt(line, StmtKind::Case(sel, arms, other)));
        Ok(())
    }

    /// One statement kind per function: the debug frame of the recursion stays small.
    #[inline(never)]
    fn st_for(&mut self, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance();
        let name = self.ident("a loop variable")?;
        let var = self.lookup(&name)?;
        if !matches!(&self.vars[var].ty, VarType::Elem(t) if t.is_integer()) {
            return self.err(format!("loop variable `{name}` must be an integer"));
        }
        self.expect(&Tok::Assign)?;
        let from = self.expr()?;
        self.expect_kw("TO")?;
        let to = self.expr()?;
        let by = if self.accept_kw("BY") {
            Some(self.expr()?)
        } else {
            None
        };
        self.expect_kw("DO")?;
        let body = self.statements()?;
        self.expect_kw("END_FOR")?;
        self.accept(&Tok::Semi);
        out.push(self.stmt(
            line,
            StmtKind::For {
                var,
                from,
                to,
                by,
                body,
            },
        ));
        Ok(())
    }

    /// One statement kind per function: the debug frame of the recursion stays small.
    #[inline(never)]
    fn st_while(&mut self, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance();
        let cond = self.expr()?;
        self.expect_kw("DO")?;
        let body = self.statements()?;
        self.expect_kw("END_WHILE")?;
        self.accept(&Tok::Semi);
        out.push(self.stmt(line, StmtKind::While(cond, body)));
        Ok(())
    }

    /// One statement kind per function: the debug frame of the recursion stays small.
    #[inline(never)]
    fn st_repeat(&mut self, line: u32, out: &mut Vec<Stmt>) -> Res<()> {
        self.advance();
        let body = self.statements()?;
        self.expect_kw("UNTIL")?;
        let cond = self.expr()?;
        self.expect_kw("END_REPEAT")?;
        self.accept(&Tok::Semi);
        out.push(self.stmt(line, StmtKind::Repeat(body, cond)));
        Ok(())
    }

    fn case_int(&mut self) -> Res<i64> {
        let neg = self.accept(&Tok::Minus);
        if let Tok::Ident(n) = self.tok().clone()
            && let Some(&v) = self.enums.get(&n.to_ascii_lowercase())
        {
            self.advance();
            return Ok(if neg { -v } else { v });
        }
        let Tok::Int(i) = self.tok().clone() else {
            return self.err(format!("expected a whole number, found {}", self.tok()));
        };
        self.advance();
        Ok(if neg { -i } else { i })
    }

    fn lookup(&self, name: &str) -> Res<usize> {
        match self.names.get(&name.to_ascii_lowercase()) {
            Some(&i) => Ok(i),
            None => self.err(format!("`{name}` is not declared")),
        }
    }

    /// `x`, `t1.IN` or `%QX0.0` as something to write to.
    fn target(&mut self) -> Res<Target> {
        match self.tok().clone() {
            Tok::Addr(a) => {
                if a.space == Space::Input {
                    return self.err(format!("{a} is an input and cannot be written"));
                }
                self.advance();
                self.addresses.insert(a);
                Ok(Target::Direct(a))
            }
            Tok::Ident(name) => {
                self.advance();
                if !self.names.contains_key(&name.to_ascii_lowercase())
                    && let Some(t) = self.user_target(&name)?
                {
                    return Ok(t);
                }
                let slot = self.lookup(&name)?;
                if self.accept(&Tok::Dot) {
                    let VarType::Block(kind) = self.vars[slot].ty else {
                        return self.err(format!("`{name}` is not a function block"));
                    };
                    let field = self.ident("a parameter name")?;
                    match kind.field(&field) {
                        Some(Field::In(i)) => Ok(Target::Member(slot, i)),
                        _ => self.err(format!(
                            "`{field}` is not an input of {}; only inputs can be written",
                            kind.name()
                        )),
                    }
                } else {
                    if self.vars[slot].constant {
                        return self.err(format!("`{name}` is a constant"));
                    }
                    if matches!(self.vars[slot].ty, VarType::Block(_)) {
                        return self.err(format!(
                            "`{name}` is a function block; call it or write one of its inputs"
                        ));
                    }
                    if matches!(self.vars[slot].address, Some(a) if a.space == Space::Input) {
                        return self.err(format!(
                            "`{name}` is bound to an input and cannot be written"
                        ));
                    }
                    Ok(Target::Var(slot))
                }
            }
            other => self.err(format!("expected a variable, found {other}")),
        }
    }

    fn assignment(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let line = self.line();
        let target = self.target()?;
        self.expect(&Tok::Assign)?;
        let e = self.expr()?;
        self.expect(&Tok::Semi)?;
        out.push(self.stmt(line, StmtKind::Assign(target, e)));
        Ok(())
    }

    fn assignment_or_call(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        if let Some((key, tokens)) = self.user_call_at() {
            return self.user_call(key, tokens, out);
        }
        // `name (` on a block instance is a call.
        if let Tok::Ident(name) = self.tok().clone()
            && *self.tok_at(1) == Tok::LParen
        {
            let line = self.line();
            let slot = self.lookup(&name)?;
            let VarType::Block(kind) = self.vars[slot].ty else {
                return self.err(format!("`{name}` is not a function block"));
            };
            self.advance();
            self.advance();
            let mut args = Vec::new();
            let mut outs = Vec::new();
            while *self.tok() != Tok::RParen {
                let pname = self.ident("a parameter name")?;
                if self.accept(&Tok::Assign) {
                    let Some(Field::In(i)) = kind.field(&pname) else {
                        return self.err(format!("{} has no input `{pname}`", kind.name()));
                    };
                    args.push((i, self.expr()?));
                } else if self.accept(&Tok::Arrow) {
                    let Some(Field::Out(i)) = kind.field(&pname) else {
                        return self.err(format!("{} has no output `{pname}`", kind.name()));
                    };
                    outs.push((i, self.target()?));
                } else {
                    return self.err(format!("expected `:=` or `=>` after `{pname}`"));
                }
                if !self.accept(&Tok::Comma) {
                    break;
                }
            }
            self.expect(&Tok::RParen)?;
            self.end_call()?;
            out.push(self.stmt(line, StmtKind::CallFb { slot, args, outs }));
            return Ok(());
        }
        self.assignment(out)
    }

    // ---- expressions --------------------------------------------------

    fn expr(&mut self) -> Res<Expr> {
        if self.expr_depth == 0 {
            self.expr_nodes = 0;
        }
        self.expr_depth += 1;
        let r = self.binary_level(0);
        self.expr_depth -= 1;
        r
    }

    /// Binary operator levels from loosest to tightest.
    fn op_at(&self, level: usize) -> Option<BinOp> {
        let t = self.tok();
        let kw = |s: &str| matches!(t, Tok::Ident(w) if w.eq_ignore_ascii_case(s));
        match level {
            0 => kw("OR").then_some(BinOp::Or),
            1 => kw("XOR").then_some(BinOp::Xor),
            2 => (kw("AND") || *t == Tok::Amp).then_some(BinOp::And),
            3 => match t {
                Tok::Eq => Some(BinOp::Eq),
                Tok::Ne => Some(BinOp::Ne),
                _ => None,
            },
            4 => match t {
                Tok::Lt => Some(BinOp::Lt),
                Tok::Gt if !self.no_gt => Some(BinOp::Gt),
                Tok::Le => Some(BinOp::Le),
                Tok::Ge => Some(BinOp::Ge),
                _ => None,
            },
            5 => match t {
                Tok::Plus => Some(BinOp::Add),
                Tok::Minus => Some(BinOp::Sub),
                _ => None,
            },
            6 => match t {
                Tok::Star => Some(BinOp::Mul),
                Tok::Slash => Some(BinOp::Div),
                _ if kw("MOD") => Some(BinOp::Mod),
                _ => None,
            },
            _ => None,
        }
    }

    fn binary_level(&mut self, level: usize) -> Res<Expr> {
        if level > 6 {
            return self.unary();
        }
        let mut left = self.binary_level(level + 1)?;
        while let Some(op) = self.op_at(level) {
            self.advance();
            self.node()?;
            let right = self.binary_level(level + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Res<Expr> {
        self.enter()?;
        let r = self.unary_inner();
        self.leave();
        r
    }

    fn unary_inner(&mut self) -> Res<Expr> {
        if self.accept(&Tok::Minus) {
            self.node()?;
            let e = self.unary()?;
            return Ok(match e {
                Expr::Lit(Value::Int(i)) => Expr::Lit(Value::Int(-i)),
                Expr::Lit(Value::Real(r)) => Expr::Lit(Value::Real(-r)),
                Expr::Lit(Value::Time(t)) => Expr::Lit(Value::Time(-t)),
                e => Expr::Unary(UnOp::Neg, Box::new(e)),
            });
        }
        if self.accept(&Tok::Plus) {
            return self.unary();
        }
        if self.accept_kw("NOT") {
            self.node()?;
            return Ok(Expr::Unary(UnOp::Not, Box::new(self.unary()?)));
        }
        self.power()
    }

    fn power(&mut self) -> Res<Expr> {
        let mut left = self.primary()?;
        if self.accept(&Tok::StarStar) {
            self.node()?;
            let right = self.unary()?;
            left = Expr::Binary(BinOp::Pow, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn primary(&mut self) -> Res<Expr> {
        match self.tok().clone() {
            Tok::Int(i) => {
                self.advance();
                Ok(Expr::Lit(Value::Int(i)))
            }
            Tok::Real(r) => {
                self.advance();
                Ok(Expr::Lit(Value::Real(r)))
            }
            Tok::Time(t) => {
                self.advance();
                Ok(Expr::Lit(Value::Time(t)))
            }
            Tok::Addr(a) => {
                self.advance();
                self.addresses.insert(a);
                Ok(Expr::Direct(a))
            }
            Tok::LParen => {
                self.advance();
                let saved = std::mem::replace(&mut self.no_gt, false);
                let e = self.expr()?;
                self.no_gt = saved;
                self.expect(&Tok::RParen)?;
                Ok(e)
            }
            Tok::Str(text) => {
                self.advance();
                Ok(Expr::Lit(Value::Str(crate::program::value::Str::new(
                    &text,
                ))))
            }
            Tok::Ident(name) => {
                let upper = name.to_ascii_uppercase();
                if upper == "TRUE" || upper == "FALSE" {
                    self.advance();
                    return Ok(Expr::Lit(Value::Bool(upper == "TRUE")));
                }
                self.advance();
                if !self.names.contains_key(&name.to_ascii_lowercase())
                    && let Some(&v) = self.enums.get(&name.to_ascii_lowercase())
                {
                    return Ok(Expr::Lit(Value::Int(v)));
                }
                if !self.names.contains_key(&name.to_ascii_lowercase())
                    && let Some(e) = self.user_value(&name)?
                {
                    return Ok(e);
                }
                if let Some(&slot) = self.names.get(&name.to_ascii_lowercase()) {
                    if self.accept(&Tok::Dot) {
                        let VarType::Block(kind) = self.vars[slot].ty else {
                            return self.err(format!("`{name}` is not a function block"));
                        };
                        let field = self.ident("a parameter name")?;
                        return match kind.field(&field) {
                            Some(f) => Ok(Expr::Member(slot, f)),
                            None => self.err(format!("{} has no parameter `{field}`", kind.name())),
                        };
                    }
                    if matches!(self.vars[slot].ty, VarType::Block(_)) {
                        return self.err(format!(
                            "`{name}` is a function block; read one of its outputs (`{name}.Q`)"
                        ));
                    }
                    return Ok(Expr::Var(slot));
                }
                if *self.tok() == Tok::LParen
                    && let Some((func, min, max)) = Func::parse(&name)
                {
                    self.advance();
                    self.node()?;
                    let saved = std::mem::replace(&mut self.no_gt, false);
                    let mut args = Vec::new();
                    while *self.tok() != Tok::RParen {
                        args.push(self.expr()?);
                        if !self.accept(&Tok::Comma) {
                            break;
                        }
                    }
                    self.no_gt = saved;
                    self.expect(&Tok::RParen)?;
                    if args.len() < min || args.len() > max {
                        return self.err(format!(
                            "{upper} takes {} argument(s), found {}",
                            if min == max {
                                min.to_string()
                            } else {
                                format!("{min} to {max}")
                            },
                            args.len()
                        ));
                    }
                    return Ok(Expr::Call(func, args));
                }
                if *self.tok() == Tok::LParen
                    && self
                        .pous
                        .get(&name.to_ascii_lowercase())
                        .is_some_and(|p| p.is_function)
                {
                    return self.user_function_call(&name);
                }
                self.pos -= 1;
                self.err(format!("`{name}` is not declared"))
            }
            other => self.err(format!("expected a value, found {other}")),
        }
    }

    // ---- ladder -------------------------------------------------------

    fn flow_var(&mut self) -> usize {
        if let Some(f) = self.flow {
            return f;
        }
        let f = self.hidden(VarType::Elem(DataType::Bool));
        self.flow = Some(f);
        f
    }

    fn scratch(&mut self, depth: usize) -> (usize, usize) {
        while self.scratch.len() <= depth {
            let save = self.hidden(VarType::Elem(DataType::Bool));
            let acc = self.hidden(VarType::Elem(DataType::Bool));
            self.scratch.push((save, acc));
        }
        self.scratch[depth]
    }

    fn probe(&mut self) -> usize {
        self.probes += 1;
        self.probes - 1
    }

    fn rung(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let line = self.line();
        self.advance(); // RUNG
        let title = if let Tok::Text(t) = self.tok().clone() {
            self.advance();
            t
        } else {
            format!("Rung {}", self.rungs.len() + 1)
        };
        let flow = self.flow_var();
        out.push(self.stmt(
            line,
            StmtKind::Assign(Target::Var(flow), Expr::Lit(Value::Bool(true))),
        ));
        let elements = self.series(flow, 0, out)?;
        self.expect(&Tok::Semi)?;
        self.rungs.push(Rung {
            title,
            line,
            elements,
        });
        Ok(())
    }

    fn series(&mut self, flow: usize, depth: usize, out: &mut Vec<Stmt>) -> Res<Vec<Element>> {
        let mut elements = Vec::new();
        loop {
            while self.accept(&Tok::Minus) {}
            let line = self.line();
            let start = self.pos;
            let kind = match self.tok() {
                Tok::LBracket => self.contact(flow, out)?,
                Tok::LParen => self.coil(flow, out)?,
                Tok::Lt => self.fb_box(flow, out)?,
                Tok::LBrace => self.branch(flow, depth, out)?,
                _ => break,
            };
            let kind = match kind {
                ElementKind::Contact { .. } => ElementKind::Contact {
                    text: self.text(start + 1, self.pos - 1),
                },
                ElementKind::Coil { .. } => ElementKind::Coil {
                    text: self.text(start + 1, self.pos - 1),
                },
                ElementKind::Box { .. } => ElementKind::Box {
                    text: self.text(start + 1, self.pos - 1),
                },
                other => other,
            };
            let probe = self.probe();
            out.push(self.stmt(line, StmtKind::Probe(probe, Expr::Var(flow))));
            elements.push(Element { probe, kind });
        }
        Ok(elements)
    }

    fn and_flow(&self, flow: usize, e: Expr) -> StmtKind {
        StmtKind::Assign(
            Target::Var(flow),
            Expr::Binary(BinOp::And, Box::new(Expr::Var(flow)), Box::new(e)),
        )
    }

    fn contact(&mut self, flow: usize, out: &mut Vec<Stmt>) -> Res<ElementKind> {
        let line = self.line();
        self.advance(); // [
        let negated = self.accept(&Tok::Slash);
        let edge = match (self.tok(), self.tok_at(1)) {
            (Tok::Ident(w), Tok::Ident(next))
                if !negated
                    && (w.eq_ignore_ascii_case("P") || w.eq_ignore_ascii_case("N"))
                    && !["AND", "OR", "XOR", "MOD"]
                        .iter()
                        .any(|k| next.eq_ignore_ascii_case(k)) =>
            {
                Some(w.eq_ignore_ascii_case("P"))
            }
            (Tok::Ident(w), Tok::Addr(_))
                if !negated && (w.eq_ignore_ascii_case("P") || w.eq_ignore_ascii_case("N")) =>
            {
                Some(w.eq_ignore_ascii_case("P"))
            }
            _ => None,
        };
        if edge.is_some() {
            self.advance();
        }
        let saved = std::mem::replace(&mut self.no_gt, false);
        let e = self.expr()?;
        self.no_gt = saved;
        self.expect(&Tok::RBracket)?;
        if let Some(rising) = edge {
            let kind = if rising { FbKind::RTrig } else { FbKind::FTrig };
            let slot = self.hidden(VarType::Block(kind));
            out.push(self.stmt(
                line,
                StmtKind::CallFb {
                    slot,
                    args: vec![(0, e)],
                    outs: Vec::new(),
                },
            ));
            let k = self.and_flow(flow, Expr::Member(slot, Field::Out(0)));
            out.push(self.stmt(line, k));
        } else {
            let e = if negated {
                Expr::Unary(UnOp::Not, Box::new(e))
            } else {
                e
            };
            let k = self.and_flow(flow, e);
            out.push(self.stmt(line, k));
        }
        Ok(ElementKind::Contact {
            text: String::new(),
        })
    }

    fn coil(&mut self, flow: usize, out: &mut Vec<Stmt>) -> Res<ElementKind> {
        let line = self.line();
        self.advance(); // (
        let negated = self.accept(&Tok::Slash);
        let modifier = match (self.tok(), self.tok_at(1)) {
            (Tok::Ident(w), Tok::Ident(_) | Tok::Addr(_)) if !negated => {
                match w.to_ascii_uppercase().as_str() {
                    m @ ("S" | "R" | "P" | "N") => Some(m.chars().next().unwrap_or('S')),
                    _ => None,
                }
            }
            _ => None,
        };
        if modifier.is_some() {
            self.advance();
        }
        let target = self.target()?;
        if self.accept(&Tok::Assign) {
            if negated || modifier.is_some() {
                return self.err("an assignment coil `(x := expr)` takes no modifier");
            }
            let e = self.expr()?;
            self.expect(&Tok::RParen)?;
            out.push(self.stmt(
                line,
                StmtKind::If(
                    vec![(
                        Expr::Var(flow),
                        vec![self.stmt(line, StmtKind::Assign(target, e))],
                    )],
                    Vec::new(),
                ),
            ));
            return Ok(ElementKind::Coil {
                text: String::new(),
            });
        }
        self.expect(&Tok::RParen)?;
        // A coil drives a BOOL.
        let is_bool = match &target {
            Target::Var(i) => matches!(self.vars[*i].ty, VarType::Elem(DataType::Bool)),
            Target::Direct(a) => a.is_bit(),
            Target::Index { base, .. } => {
                matches!(self.vars[*base].ty, VarType::Elem(DataType::Bool))
            }
            Target::Member(slot, i) => {
                let VarType::Block(k) = self.vars[*slot].ty else {
                    return self.err("not a function block");
                };
                k.inputs()[*i].1 == DataType::Bool
            }
        };
        if !is_bool {
            return self.err("a coil needs a BOOL; use `(x := expr)` to compute a number");
        }
        let truth = |b| Expr::Lit(Value::Bool(b));
        let assign = |p: &Self, t: Target, e: Expr| p.stmt(line, StmtKind::Assign(t, e));
        match modifier {
            None => {
                let e = if negated {
                    Expr::Unary(UnOp::Not, Box::new(Expr::Var(flow)))
                } else {
                    Expr::Var(flow)
                };
                out.push(assign(self, target, e));
            }
            Some(m @ ('S' | 'R')) => {
                let value = m == 'S';
                out.push(self.stmt(
                    line,
                    StmtKind::If(
                        vec![(Expr::Var(flow), vec![assign(self, target, truth(value))])],
                        Vec::new(),
                    ),
                ));
            }
            Some(m) => {
                let kind = if m == 'P' {
                    FbKind::RTrig
                } else {
                    FbKind::FTrig
                };
                let slot = self.hidden(VarType::Block(kind));
                out.push(self.stmt(
                    line,
                    StmtKind::CallFb {
                        slot,
                        args: vec![(0, Expr::Var(flow))],
                        outs: Vec::new(),
                    },
                ));
                out.push(assign(self, target, Expr::Member(slot, Field::Out(0))));
            }
        }
        Ok(ElementKind::Coil {
            text: String::new(),
        })
    }

    fn fb_box(&mut self, flow: usize, out: &mut Vec<Stmt>) -> Res<ElementKind> {
        let line = self.line();
        self.advance(); // <
        let name = self.ident("an instance name")?;
        self.expect(&Tok::Colon)?;
        let type_name = self.ident("a function block type")?;
        let Some(kind) = FbKind::parse(&type_name) else {
            return self.err(format!("`{type_name}` is not a function block"));
        };
        let slot = match self.names.get(&name.to_ascii_lowercase()) {
            Some(&s) => {
                if self.vars[s].ty != VarType::Block(kind) {
                    return self.err(format!("`{name}` is declared as another type"));
                }
                s
            }
            None => {
                let s = self.vars.len();
                self.names.insert(name.to_ascii_lowercase(), s);
                self.vars.push(VarDecl {
                    name,
                    ty: VarType::Block(kind),
                    class: VarClass::Local,
                    address: None,
                    init: Value::Bool(false),
                    block_init: Vec::new(),
                    constant: false,
                    retain: false,
                    hidden: false,
                    line,
                });
                s
            }
        };
        let mut args = vec![(kind.power_input(), Expr::Var(flow))];
        let saved = std::mem::replace(&mut self.no_gt, true);
        while self.accept(&Tok::Comma) {
            let pname = self.ident("a parameter name")?;
            let Some(Field::In(i)) = kind.field(&pname) else {
                return self.err(format!("{} has no input `{pname}`", kind.name()));
            };
            self.expect(&Tok::Assign)?;
            args.push((i, self.expr()?));
        }
        self.no_gt = saved;
        self.expect(&Tok::Gt)?;
        out.push(self.stmt(
            line,
            StmtKind::CallFb {
                slot,
                args,
                outs: Vec::new(),
            },
        ));
        out.push(self.stmt(
            line,
            StmtKind::Assign(
                Target::Var(flow),
                Expr::Member(slot, Field::Out(kind.power_output())),
            ),
        ));
        Ok(ElementKind::Box {
            text: String::new(),
        })
    }

    fn branch(&mut self, flow: usize, depth: usize, out: &mut Vec<Stmt>) -> Res<ElementKind> {
        let line = self.line();
        self.advance(); // {
        self.enter()?;
        let (save, acc) = self.scratch(depth);
        let var = |v| Expr::Var(v);
        out.push(self.stmt(line, StmtKind::Assign(Target::Var(save), var(flow))));
        out.push(self.stmt(
            line,
            StmtKind::Assign(Target::Var(acc), Expr::Lit(Value::Bool(false))),
        ));
        let mut branches = Vec::new();
        loop {
            out.push(self.stmt(line, StmtKind::Assign(Target::Var(flow), var(save))));
            branches.push(self.series(flow, depth + 1, out)?);
            out.push(self.stmt(
                line,
                StmtKind::Assign(
                    Target::Var(acc),
                    Expr::Binary(BinOp::Or, Box::new(var(acc)), Box::new(var(flow))),
                ),
            ));
            if !self.accept(&Tok::Bar) {
                break;
            }
        }
        self.expect(&Tok::RBrace)?;
        self.leave();
        out.push(self.stmt(line, StmtKind::Assign(Target::Var(flow), var(acc))));
        Ok(ElementKind::Branch(branches))
    }
}
