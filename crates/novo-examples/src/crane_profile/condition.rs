//! Condition language of the module-set (`addons/crane-kit/docs/FORMAT.md`). A `when` is a list and
//! every entry must hold. Entry forms: `name`, `!name`, `name == 'text'`, `name != 'text'`,
//! `name >= 2` (also `<=`, `>`, `<`), `name in ['a','b']`. Text may use single or double quotes.
//! A missing name is false for a bare name and unequal to every literal.

use std::collections::BTreeMap;

/// A value in the generation context.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Bool(bool),
    Int(i64),
    Text(String),
}

impl From<bool> for Val {
    fn from(b: bool) -> Self {
        Val::Bool(b)
    }
}
impl From<i64> for Val {
    fn from(i: i64) -> Self {
        Val::Int(i)
    }
}
impl From<&str> for Val {
    fn from(s: &str) -> Self {
        Val::Text(s.to_owned())
    }
}

pub type Context = BTreeMap<String, Val>;

#[derive(Debug, Clone, PartialEq)]
pub enum CondError {
    Empty,
    Bad(String),
}

impl std::fmt::Display for CondError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "empty condition"),
            Self::Bad(t) => write!(f, "cannot read condition `{t}`"),
        }
    }
}

impl std::error::Error for CondError {}

fn literal(t: &str) -> Option<Val> {
    let t = t.trim();
    for q in ['\'', '"'] {
        if let Some(s) = t.strip_prefix(q).and_then(|s| s.strip_suffix(q)) {
            return Some(Val::Text(s.to_owned()));
        }
    }
    match t {
        "true" => Some(Val::Bool(true)),
        "false" => Some(Val::Bool(false)),
        _ => t.parse::<i64>().ok().map(Val::Int),
    }
}

fn truthy(v: Option<&Val>) -> bool {
    match v {
        Some(Val::Bool(b)) => *b,
        Some(Val::Int(i)) => *i != 0,
        Some(Val::Text(s)) => !s.is_empty(),
        None => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Ge,
    Le,
    Gt,
    Lt,
}

enum Term<'a> {
    Truthy(&'a str),
    Not(&'a str),
    Cmp(&'a str, Op, Val),
    In(&'a str, Vec<Val>),
}

fn key_ok(k: &str, whole: &str) -> Result<(), CondError> {
    if !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '{' | '}'))
    {
        Ok(())
    } else {
        Err(CondError::Bad(whole.to_owned()))
    }
}

fn parse_entry(t: &str) -> Result<Term<'_>, CondError> {
    let t = t.trim();
    let bad = || CondError::Bad(t.to_owned());
    if t.is_empty() {
        return Err(CondError::Empty);
    }
    if let Some((k, rest)) = t.split_once(" in ") {
        key_ok(k.trim(), t)?;
        let list = rest
            .trim()
            .strip_prefix('[')
            .and_then(|r| r.strip_suffix(']'))
            .ok_or_else(bad)?;
        let vals: Option<Vec<Val>> = list.split(',').map(literal).collect();
        return Ok(Term::In(k.trim(), vals.ok_or_else(bad)?));
    }
    for (sym, op) in [
        ("==", Op::Eq),
        ("!=", Op::Ne),
        (">=", Op::Ge),
        ("<=", Op::Le),
        (">", Op::Gt),
        ("<", Op::Lt),
    ] {
        if let Some((k, v)) = t.split_once(sym) {
            key_ok(k.trim(), t)?;
            let lit = literal(v).ok_or_else(bad)?;
            if !matches!(op, Op::Eq | Op::Ne) && !matches!(lit, Val::Int(_)) {
                return Err(bad());
            }
            return Ok(Term::Cmp(k.trim(), op, lit));
        }
    }
    if let Some(k) = t.strip_prefix('!') {
        key_ok(k.trim(), t)?;
        return Ok(Term::Not(k.trim()));
    }
    key_ok(t, t)?;
    Ok(Term::Truthy(t))
}

/// Checks that every entry can be read (without a context).
pub fn validate(entries: &[String]) -> Result<(), CondError> {
    entries.iter().try_for_each(|e| parse_entry(e).map(|_| ()))
}

/// True when every entry holds (an empty list holds). Every entry is read first, so a bad entry is
/// reported even when an earlier one is false.
pub fn eval_all(entries: &[String], ctx: &Context) -> Result<bool, CondError> {
    let terms: Vec<Term> = entries
        .iter()
        .map(|e| parse_entry(e))
        .collect::<Result<_, _>>()?;
    Ok(terms.iter().all(|t| match t {
        Term::Truthy(k) => truthy(ctx.get(*k)),
        Term::Not(k) => !truthy(ctx.get(*k)),
        Term::In(k, vals) => ctx.get(*k).is_some_and(|v| vals.contains(v)),
        Term::Cmp(k, Op::Eq, v) => ctx.get(*k) == Some(v),
        Term::Cmp(k, Op::Ne, v) => ctx.get(*k) != Some(v),
        Term::Cmp(k, op, Val::Int(n)) => match ctx.get(*k) {
            Some(Val::Int(i)) => match op {
                Op::Ge => i >= n,
                Op::Le => i <= n,
                Op::Gt => i > n,
                _ => i < n,
            },
            _ => false,
        },
        Term::Cmp(..) => false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        let mut c = Context::new();
        c.insert("drive".into(), "two_speed".into());
        c.insert("motors".into(), 2i64.into());
        c.insert("ptc".into(), true.into());
        c
    }

    fn e(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn entries() {
        let c = ctx();
        let ok = |l: &[&str]| eval_all(&e(l), &c).unwrap();
        assert!(ok(&["drive == 'two_speed'"]));
        assert!(ok(&["drive == \"two_speed\""]));
        assert!(!ok(&["drive == 'vfd'"]));
        assert!(ok(&["drive != 'vfd'"]));
        assert!(ok(&["motors >= 2", "motors < 3", "ptc"]));
        assert!(!ok(&["motors > 2"]));
        assert!(ok(&["!lamp"]));
        assert!(!ok(&["!ptc"]));
        assert!(!ok(&["missing"]));
        assert!(ok(&["missing != 'x'"]));
        assert!(ok(&["drive in ['one_speed','two_speed']"]));
        assert!(!ok(&["drive in ['vfd']"]));
        assert!(ok(&["motors in [1, 2]"]));
        assert!(ok(&[]));
        assert!(!ok(&["motors >= 3"]));
    }

    #[test]
    fn bad_entries_are_reported_even_after_a_false_one() {
        let c = ctx();
        assert_eq!(eval_all(&e(&[""]), &c), Err(CondError::Empty));
        assert!(eval_all(&e(&["drive == two"]), &c).is_err());
        assert!(validate(&e(&["a b"])).is_err());
        assert!(eval_all(&e(&["motors == 9", "a b"]), &c).is_err());
        assert!(validate(&e(&["a >= 'x'"])).is_err());
        assert!(validate(&e(&["a in 'x'"])).is_err());
    }
}
