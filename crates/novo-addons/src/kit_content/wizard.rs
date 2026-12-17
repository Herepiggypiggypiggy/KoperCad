//! Declarative wizards (`*.wizard.toml`, contribution kind `wizard` of add-on API 3).
//!
//! A wizard is a form the program draws with its own UI kit: numbers with a unit and a range,
//! choices, switches and tables of repeating rows, some shown only when an earlier answer says
//! so. When the person presses the button the answers go to **one generator the program offers**
//! ([`super::generators`]); the wizard has no code and cannot edit a project itself.
//!
//! ```toml
//! format = 1
//!
//! [wizard]
//! id = "configure"
//! title = "New crane project"
//! generator = "generate.crane_project"
//! submit = "Create project"
//!
//! [[field]]
//! id = "units"
//! label = "Hoist units"
//! kind = "number"
//! param = "hoist_units"
//! min = 1
//! max = 4
//! default = 1
//! ```
//!
//! [`Wizard::check`] runs when the add-on is read: every field maps to a parameter of the
//! generator, its range lies inside what the generator accepts, and every choice is one the
//! generator knows. A wizard that fails the check is left out and the reason goes to Details.
//! The optional `engine` field is reserved for a later sandboxed step and makes this program
//! refuse the wizard (a kit written for a newer program is not half-run by an older one).

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};

use super::generators::{ColumnKind, GeneratorSpec, ParamKind};

pub const WIZARD_FORMAT: u32 = 1;
pub const MAX_FILE_BYTES: usize = 128 * 1024;
pub const MAX_FIELDS: usize = 80;
pub const MAX_OPTIONS: usize = 40;
pub const MAX_COLUMNS: usize = 12;
pub const MAX_TEXT: usize = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Number,
    Choice,
    Toggle,
    Table,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionDecl {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnType {
    Number,
    Text,
    /// One of the column's `options` (the generator reads the option value as text).
    Choice,
    /// On or off (the generator reads true or false).
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnDecl {
    pub id: String,
    pub label: String,
    pub kind: ColumnType,
    #[serde(default)]
    pub unit: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// A `number` column that takes whole numbers only (a count): shown without decimals, and a
    /// pasted fraction is refused.
    #[serde(default)]
    pub integer: bool,
    /// The options of a `choice` column; the first is the value of a new row.
    #[serde(default)]
    pub options: Vec<OptionDecl>,
    /// The value of a new row in this column; without it a number starts at its minimum (or 0),
    /// a choice at its first option, a switch off and text empty.
    pub default: Option<Value>,
}

/// Show a field only when an earlier field has this answer. At least one test is required; all
/// that are given must hold.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub field: String,
    pub equals: Option<Value>,
    pub not_equals: Option<Value>,
    pub at_least: Option<f64>,
    pub at_most: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDecl {
    pub id: String,
    pub label: String,
    pub kind: FieldKind,
    /// The generator parameter this answer goes to.
    pub param: String,
    /// A group heading in the form; fields with the same section sit together.
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub unit: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Step of the number control; defaults to 1 for a whole number.
    pub step: Option<f64>,
    pub default: Option<Value>,
    #[serde(default)]
    pub options: Vec<OptionDecl>,
    #[serde(default)]
    pub columns: Vec<ColumnDecl>,
    pub min_rows: Option<usize>,
    pub max_rows: Option<usize>,
    /// The one "?" sentence of the field.
    #[serde(default)]
    pub help: String,
    /// The value is an estimate; the form shows the tag.
    #[serde(default)]
    pub estimate: bool,
    pub visible_if: Option<Condition>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    id: String,
    title: String,
    generator: String,
    #[serde(default)]
    submit: String,
    #[serde(default)]
    help: String,
    /// Parameters the wizard sets without asking.
    #[serde(default)]
    fixed: BTreeMap<String, Value>,
    /// Reserved for a later sandboxed step.
    engine: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    wizard: Head,
    #[serde(default)]
    field: Vec<FieldDecl>,
}

/// A wizard that passed [`Wizard::check`].
#[derive(Debug, Clone, PartialEq)]
pub struct Wizard {
    pub id: String,
    pub title: String,
    pub generator: String,
    pub submit: String,
    pub help: String,
    pub fixed: BTreeMap<String, Value>,
    pub fields: Vec<FieldDecl>,
}

/// One answer that cannot be used, by field id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub field: String,
    pub why: String,
}

pub type Answers = BTreeMap<String, Value>;

fn ident_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn text_ok(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}

fn whole(v: f64) -> bool {
    v.is_finite() && v.fract() == 0.0
}

impl Wizard {
    /// Reads and checks one file against the generators of this program.
    pub fn parse(text: &str, generators: &[GeneratorSpec]) -> Result<Wizard, String> {
        if text.len() > MAX_FILE_BYTES {
            return Err(format!(
                "the wizard file is too large ({} bytes)",
                text.len()
            ));
        }
        let file: File = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        if file.format == 0 || file.format > WIZARD_FORMAT {
            return Err(format!(
                "the wizard is format {}; this program reads format {WIZARD_FORMAT}",
                file.format
            ));
        }
        if file.wizard.engine.is_some() {
            return Err("it asks for an engine step, which this program cannot run yet".into());
        }
        let h = file.wizard;
        let wizard = Wizard {
            id: h.id,
            title: h.title,
            generator: h.generator,
            submit: if h.submit.is_empty() {
                "Create project".into()
            } else {
                h.submit
            },
            help: h.help,
            fixed: h.fixed,
            fields: file.field,
        };
        wizard.check(generators)?;
        Ok(wizard)
    }

    /// The load-time checks. The message names the field.
    pub fn check(&self, generators: &[GeneratorSpec]) -> Result<(), String> {
        if !ident_ok(&self.id) {
            return Err(format!(
                "the wizard id {:?} is not a short lowercase word",
                self.id
            ));
        }
        if !text_ok(&self.title, 60) || self.help.chars().count() > MAX_TEXT * 2 {
            return Err("the title is empty or too long".into());
        }
        let spec = generators
            .iter()
            .find(|g| g.id == self.generator)
            .ok_or_else(|| {
                format!(
                    "{} is not a generator this program offers (wizards may only call generators the program exposes)",
                    self.generator
                )
            })?;
        if self.fields.len() > MAX_FIELDS {
            return Err(format!("more than {MAX_FIELDS} fields"));
        }
        let mut ids: Vec<&str> = Vec::new();
        let mut params: Vec<&str> = Vec::new();
        for f in &self.fields {
            let at = |why: &str| format!("field {}: {why}", f.id);
            if !ident_ok(&f.id) || !text_ok(&f.label, 60) || f.section.chars().count() > 60 {
                return Err(at("the id, label or section is not valid"));
            }
            if f.unit.chars().count() > 8 || f.help.chars().count() > MAX_TEXT * 2 {
                return Err(at(
                    "the unit is longer than 8 characters or the help is too long",
                ));
            }
            if ids.contains(&f.id.as_str()) {
                return Err(at("the id is used twice"));
            }
            if params.contains(&f.param.as_str()) || self.fixed.contains_key(&f.param) {
                return Err(at(
                    "its parameter is already filled by another field or by `fixed`",
                ));
            }
            let p = spec
                .param(&f.param)
                .ok_or_else(|| at(&format!("{} has no parameter {}", spec.id, f.param)))?;
            check_field_against(f, &p.kind).map_err(|why| at(&why))?;
            if let Some(c) = &f.visible_if {
                check_condition(c, &ids).map_err(|why| at(&why))?;
            }
            ids.push(&f.id);
            params.push(&f.param);
        }
        for (name, value) in &self.fixed {
            let p = spec
                .param(name)
                .ok_or_else(|| format!("fixed {name}: {} has no such parameter", spec.id))?;
            param_value(&p.kind, value).map_err(|why| format!("fixed {name}: {why}"))?;
        }
        Ok(())
    }

    /// The answers the form starts with: each field's default, else the generator's.
    pub fn defaults(&self, generators: &[GeneratorSpec]) -> Answers {
        let spec = generators.iter().find(|g| g.id == self.generator);
        self.fields
            .iter()
            .map(|f| {
                let v = f
                    .default
                    .clone()
                    .or_else(|| {
                        spec.and_then(|s| s.param(&f.param))
                            .map(|p| spec_default(&p.kind))
                    })
                    .unwrap_or(Value::Null);
                (f.id.clone(), v)
            })
            .collect()
    }

    /// Whether the field at `index` is shown with these answers.
    pub fn is_visible(&self, index: usize, answers: &Answers) -> bool {
        let Some(f) = self.fields.get(index) else {
            return false;
        };
        let Some(c) = &f.visible_if else {
            return true;
        };
        let Some(at) = self.fields.iter().position(|g| g.id == c.field) else {
            return false;
        };
        if !self.is_visible(at, answers) {
            return false;
        }
        let v = answers.get(&c.field).unwrap_or(&Value::Null);
        c.equals.as_ref().is_none_or(|e| same(v, e))
            && c.not_equals.as_ref().is_none_or(|e| !same(v, e))
            && c.at_least
                .is_none_or(|m| v.as_f64().is_some_and(|x| x >= m))
            && c.at_most.is_none_or(|m| v.as_f64().is_some_and(|x| x <= m))
    }

    /// What is wrong with the shown fields' answers (hidden fields are not looked at).
    pub fn problems(&self, answers: &Answers, generators: &[GeneratorSpec]) -> Vec<Problem> {
        let spec = generators.iter().find(|g| g.id == self.generator);
        let mut out = Vec::new();
        for (i, f) in self.fields.iter().enumerate() {
            if !self.is_visible(i, answers) {
                continue;
            }
            let v = answers.get(&f.id).unwrap_or(&Value::Null);
            let kind = spec.and_then(|s| s.param(&f.param)).map(|p| p.kind);
            let checked =
                answer_ok(f, v).and_then(|()| kind.map_or(Ok(()), |k| param_value(&k, v)));
            if let Err(why) = checked {
                out.push(Problem {
                    field: f.id.clone(),
                    why,
                });
            }
        }
        out
    }

    /// The parameters to hand to the generator: shown answers, the generator's default for a
    /// hidden field, and the fixed ones. `Err` lists the answers that cannot be used.
    pub fn params(
        &self,
        answers: &Answers,
        generators: &[GeneratorSpec],
    ) -> Result<BTreeMap<String, Value>, Vec<Problem>> {
        let problems = self.problems(answers, generators);
        if !problems.is_empty() {
            return Err(problems);
        }
        let spec = generators.iter().find(|g| g.id == self.generator);
        let mut out = self.fixed.clone();
        for (i, f) in self.fields.iter().enumerate() {
            let v = if self.is_visible(i, answers) {
                answers.get(&f.id).cloned().unwrap_or(Value::Null)
            } else {
                spec.and_then(|s| s.param(&f.param))
                    .map(|p| spec_default(&p.kind))
                    .unwrap_or(Value::Null)
            };
            out.insert(f.param.clone(), v);
        }
        Ok(out)
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

fn spec_default(kind: &ParamKind) -> Value {
    match kind {
        ParamKind::Int { default, .. } => Value::from(*default),
        ParamKind::Number { default, .. } => Value::from(*default),
        ParamKind::Choice { default, .. } => Value::from(*default),
        ParamKind::Bool { default } => Value::from(*default),
        ParamKind::Rows { .. } => Value::Array(Vec::new()),
    }
}

fn check_condition(c: &Condition, earlier: &[&str]) -> Result<(), String> {
    if !earlier.contains(&c.field.as_str()) {
        return Err(format!(
            "`visible_if` names {}, which is not an earlier field",
            c.field
        ));
    }
    if c.equals.is_none() && c.not_equals.is_none() && c.at_least.is_none() && c.at_most.is_none() {
        return Err("`visible_if` has no test".into());
    }
    Ok(())
}

/// Whether `v` is something this kind of generator parameter accepts.
fn param_value(kind: &ParamKind, v: &Value) -> Result<(), String> {
    match kind {
        ParamKind::Int { min, max, .. } => match v.as_i64() {
            Some(n) if (*min..=*max).contains(&n) => Ok(()),
            _ => Err(format!("must be a whole number from {min} to {max}")),
        },
        ParamKind::Number { min, max, .. } => match v.as_f64() {
            Some(x) if x.is_finite() && x >= *min && x <= *max => Ok(()),
            _ => Err(format!("must be a number from {min} to {max}")),
        },
        ParamKind::Choice { values, .. } => match v.as_str() {
            Some(s) if values.contains(&s) => Ok(()),
            _ => Err(format!("must be one of {}", values.join(", "))),
        },
        ParamKind::Bool { .. } => v
            .as_bool()
            .map(|_| ())
            .ok_or_else(|| "must be true or false".into()),
        ParamKind::Rows { .. } => v
            .as_array()
            .map(|_| ())
            .ok_or_else(|| "must be rows".into()),
    }
}

fn check_field_against(f: &FieldDecl, kind: &ParamKind) -> Result<(), String> {
    let kind_ok = |want: FieldKind| {
        if f.kind == want {
            Ok(())
        } else {
            Err(format!("a {:?} field cannot fill this parameter", f.kind).to_lowercase())
        }
    };
    match kind {
        ParamKind::Int { min, max, default } => {
            kind_ok(FieldKind::Number)?;
            let (lo, hi) = (f.min.unwrap_or(*min as f64), f.max.unwrap_or(*max as f64));
            if !whole(lo) || !whole(hi) || lo < *min as f64 || hi > *max as f64 || lo > hi {
                return Err(format!(
                    "the range {lo} to {hi} is not whole numbers inside {min} to {max}"
                ));
            }
            if f.step.is_some_and(|s| !whole(s) || s < 1.0) {
                return Err("the step of a whole-number field is a whole number".into());
            }
            let d = f
                .default
                .as_ref()
                .map_or(Some(*default as f64), Value::as_f64);
            if !d.is_some_and(|d| whole(d) && d >= lo && d <= hi) {
                return Err("the default is not a whole number inside the range".into());
            }
        }
        ParamKind::Number { min, max, default } => {
            kind_ok(FieldKind::Number)?;
            let (lo, hi) = (f.min.unwrap_or(*min), f.max.unwrap_or(*max));
            if !(lo.is_finite() && hi.is_finite()) || lo < *min || hi > *max || lo > hi {
                return Err(format!(
                    "the range {lo} to {hi} is not inside {min} to {max}"
                ));
            }
            if f.step.is_some_and(|s| !(s.is_finite() && s > 0.0)) {
                return Err("the step must be above zero".into());
            }
            let d = f.default.as_ref().map_or(Some(*default), Value::as_f64);
            if !d.is_some_and(|d| d.is_finite() && d >= lo && d <= hi) {
                return Err("the default is not inside the range".into());
            }
        }
        ParamKind::Choice { values, default } => {
            kind_ok(FieldKind::Choice)?;
            if f.options.is_empty() || f.options.len() > MAX_OPTIONS {
                return Err(format!("needs 1 to {MAX_OPTIONS} options"));
            }
            for o in &f.options {
                if !values.contains(&o.value.as_str()) {
                    return Err(format!(
                        "option {:?} is not accepted (the generator takes {})",
                        o.value,
                        values.join(", ")
                    ));
                }
                if !text_ok(&o.label, 60) {
                    return Err("an option label is empty or too long".into());
                }
            }
            let d = f
                .default
                .as_ref()
                .and_then(Value::as_str)
                .unwrap_or(default);
            if !f.options.iter().any(|o| o.value == d) {
                return Err(format!("the default {d:?} is not one of the options"));
            }
        }
        ParamKind::Bool { .. } => {
            kind_ok(FieldKind::Toggle)?;
            if f.default.as_ref().is_some_and(|d| !d.is_boolean()) {
                return Err("the default must be true or false".into());
            }
        }
        ParamKind::Rows { columns, max_rows } => {
            kind_ok(FieldKind::Table)?;
            if f.columns.is_empty() || f.columns.len() > MAX_COLUMNS {
                return Err(format!("needs 1 to {MAX_COLUMNS} columns"));
            }
            let declared: Vec<(&str, ColumnKind)> = f
                .columns
                .iter()
                .map(|c| {
                    (
                        c.id.as_str(),
                        match c.kind {
                            ColumnType::Number => ColumnKind::Number,
                            ColumnType::Text | ColumnType::Choice => ColumnKind::Text,
                            ColumnType::Toggle => ColumnKind::Bool,
                        },
                    )
                })
                .collect();
            if declared.as_slice() != *columns {
                return Err("the columns do not match what the generator reads".into());
            }
            if f.columns
                .iter()
                .any(|c| !ident_ok(&c.id) || !text_ok(&c.label, 40))
            {
                return Err("a column id or label is not valid".into());
            }
            for c in &f.columns {
                let choice = c.kind == ColumnType::Choice;
                if choice != !c.options.is_empty() {
                    return Err(format!(
                        "column {}: options belong to a choice column and it needs at least one",
                        c.id
                    ));
                }
                if let Some(d) = &c.default {
                    let probe = Value::Array(vec![json!({ c.id.clone(): d })]);
                    let one = FieldDecl {
                        columns: vec![c.clone()],
                        min_rows: None,
                        max_rows: None,
                        ..f.clone()
                    };
                    if answer_ok(&one, &probe).is_err() {
                        return Err(format!("column {}: the default is not valid", c.id));
                    }
                }
                if c.options.len() > MAX_OPTIONS
                    || c.options
                        .iter()
                        .any(|o| !ident_ok(&o.value) || !text_ok(&o.label, MAX_TEXT))
                {
                    return Err(format!("column {}: an option is not valid", c.id));
                }
            }
            let (lo, hi) = (f.min_rows.unwrap_or(0), f.max_rows.unwrap_or(*max_rows));
            if hi > *max_rows || lo > hi {
                return Err(format!("the row limits must lie inside 0 to {max_rows}"));
            }
        }
    }
    Ok(())
}

/// Whether the person's answer for a shown field can be used.
fn answer_ok(f: &FieldDecl, v: &Value) -> Result<(), String> {
    match f.kind {
        FieldKind::Number => {
            let x = v
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or("enter a number")?;
            let (lo, hi) = (f.min.unwrap_or(f64::MIN), f.max.unwrap_or(f64::MAX));
            if x < lo || x > hi {
                return Err(format!("must be from {lo} to {hi}{}", unit_after(&f.unit)));
            }
            Ok(())
        }
        FieldKind::Choice => match v.as_str() {
            Some(s) if f.options.iter().any(|o| o.value == s) => Ok(()),
            _ => Err("choose one of the options".into()),
        },
        FieldKind::Toggle => v.as_bool().map(|_| ()).ok_or_else(|| "on or off".into()),
        FieldKind::Table => {
            let rows = v.as_array().ok_or("add rows")?;
            let (lo, hi) = (f.min_rows.unwrap_or(0), f.max_rows.unwrap_or(usize::MAX));
            if rows.len() < lo || rows.len() > hi {
                return Err(format!("needs {lo} to {hi} rows"));
            }
            for (n, row) in rows.iter().enumerate() {
                for c in &f.columns {
                    let cell = row.get(&c.id).unwrap_or(&Value::Null);
                    let bad = |why: &str| format!("row {}, {}: {why}", n + 1, c.label);
                    match c.kind {
                        ColumnType::Number => {
                            let x = cell
                                .as_f64()
                                .filter(|x| x.is_finite())
                                .ok_or_else(|| bad("enter a number"))?;
                            if c.min.is_some_and(|m| x < m) || c.max.is_some_and(|m| x > m) {
                                return Err(bad("outside the allowed range"));
                            }
                        }
                        ColumnType::Text => {
                            if !cell.as_str().is_some_and(|s| {
                                s.chars().count() <= 60 && !s.chars().any(char::is_control)
                            }) {
                                return Err(bad("enter short text"));
                            }
                        }
                        ColumnType::Choice => {
                            if !cell
                                .as_str()
                                .is_some_and(|s| c.options.iter().any(|o| o.value == s))
                            {
                                return Err(bad("choose one of the options"));
                            }
                        }
                        ColumnType::Toggle => {
                            if !cell.is_boolean() {
                                return Err(bad("on or off"));
                            }
                        }
                    }
                }
            }
            Ok(())
        }
    }
}

/// What a new row holds: the first option of a choice, off, the smallest number, empty text.
pub fn new_row(columns: &[ColumnDecl]) -> Value {
    let mut row = serde_json::Map::new();
    for c in columns {
        let v = match c.kind {
            _ if c.default.is_some() => c.default.clone().unwrap_or(Value::Null),
            ColumnType::Number => json!(c.min.unwrap_or(0.0)),
            ColumnType::Text => json!(""),
            ColumnType::Choice => json!(c.options.first().map_or("", |o| o.value.as_str())),
            ColumnType::Toggle => json!(false),
        };
        row.insert(c.id.clone(), v);
    }
    Value::Object(row)
}

/// Rows from pasted text: one row per line, cells separated by tabs (a spreadsheet copy), or by
/// semicolons or commas when the line has no tab. A first line that spells the column labels is
/// skipped. A choice cell is matched by option value or label (case does not matter); a toggle
/// takes yes/no, true/false, on/off, 1/0 or x. Every row is checked like a typed one, and the
/// first bad cell is named with its line number.
pub fn parse_rows(columns: &[ColumnDecl], text: &str) -> Result<Vec<Value>, String> {
    let mut rows = Vec::new();
    let mut first = true;
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let sep = if line.contains('\t') {
            '\t'
        } else if line.contains(';') {
            ';'
        } else {
            ','
        };
        let cells: Vec<&str> = line.split(sep).map(str::trim).collect();
        if std::mem::take(&mut first)
            && cells
                .iter()
                .zip(columns)
                .all(|(c, d)| c.eq_ignore_ascii_case(&d.label) || c.eq_ignore_ascii_case(&d.id))
            && cells.len() == columns.len()
        {
            continue;
        }
        if cells.len() != columns.len() {
            return Err(format!(
                "line {}: {} cells, the table has {} columns",
                n + 1,
                cells.len(),
                columns.len()
            ));
        }
        let mut row = serde_json::Map::new();
        for (c, cell) in columns.iter().zip(cells) {
            let bad = |why: &str| format!("line {}, {}: {why}", n + 1, c.label);
            let v = match c.kind {
                ColumnType::Number => {
                    let x: f64 = cell
                        .replace(',', ".")
                        .parse()
                        .ok()
                        .filter(|x: &f64| x.is_finite())
                        .ok_or_else(|| bad("not a number"))?;
                    if c.integer && x.fract() != 0.0 {
                        return Err(bad("a whole number"));
                    }
                    json!(x)
                }
                ColumnType::Text => json!(cell),
                ColumnType::Choice => {
                    let o = c
                        .options
                        .iter()
                        .find(|o| {
                            o.value.eq_ignore_ascii_case(cell) || o.label.eq_ignore_ascii_case(cell)
                        })
                        .ok_or_else(|| bad("not one of the options"))?;
                    json!(o.value)
                }
                ColumnType::Toggle => match cell.to_lowercase().as_str() {
                    "yes" | "y" | "true" | "on" | "1" | "x" | "ja" => json!(true),
                    "no" | "n" | "false" | "off" | "0" | "" | "nee" => json!(false),
                    _ => return Err(bad("yes or no")),
                },
            };
            row.insert(c.id.clone(), v);
        }
        rows.push(Value::Object(row));
    }
    Ok(rows)
}

fn unit_after(unit: &str) -> String {
    if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::generators::{GENERATORS, GeneratorSpec, ParamKind, ParamSpec};
    use super::*;
    use serde_json::json;

    const CRANE: &str = r#"
format = 1
[wizard]
id = "configure"
title = "New crane project"
generator = "generate.crane_project"

[[field]]
id = "units"
label = "Hoist units"
kind = "number"
param = "hoist_units"
min = 1
max = 4
default = 1
section = "Hoists"

[[field]]
id = "hoist"
label = "Hoist drive"
kind = "choice"
param = "hoist_drive"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]

[[field]]
id = "travel"
label = "Travel drive"
kind = "choice"
param = "travel_drive"
default = "frequency"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]
visible_if = { field = "units", at_least = 2 }
"#;

    fn crane() -> Wizard {
        Wizard::parse(CRANE, GENERATORS).unwrap()
    }

    #[test]
    fn a_good_wizard_reads_and_starts_from_defaults() {
        let w = crane();
        let d = w.defaults(GENERATORS);
        assert_eq!(d["units"], json!(1));
        assert_eq!(d["hoist"], json!("two_speed"), "the generator's default");
        assert_eq!(d["travel"], json!("frequency"));
        assert_eq!(w.submit, "Create project");
    }

    #[test]
    fn a_field_shows_only_when_its_condition_holds() {
        let w = crane();
        let mut a = w.defaults(GENERATORS);
        assert!(w.is_visible(0, &a) && w.is_visible(1, &a));
        assert!(!w.is_visible(2, &a));
        a.insert("units".into(), json!(3));
        assert!(w.is_visible(2, &a));
    }

    #[test]
    fn hidden_answers_are_not_checked_and_give_the_generator_default() {
        let w = crane();
        let mut a = w.defaults(GENERATORS);
        a.insert("travel".into(), json!("rubbish"));
        let p = w.params(&a, GENERATORS).unwrap();
        assert_eq!(
            p["travel_drive"],
            json!("two_speed"),
            "hidden: generator default"
        );
        assert_eq!(p["hoist_units"], json!(1));
        a.insert("units".into(), json!(2));
        let bad = w.params(&a, GENERATORS).unwrap_err();
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].field, "travel");
    }

    #[test]
    fn answers_outside_the_range_or_not_whole_are_refused() {
        let w = crane();
        let mut a = w.defaults(GENERATORS);
        for (v, ok) in [
            (json!(4), true),
            (json!(5), false),
            (json!(0), false),
            (json!(2.5), false),
            (json!("2"), false),
        ] {
            a.insert("units".into(), v.clone());
            a.insert("travel".into(), json!("two_speed"));
            assert_eq!(w.params(&a, GENERATORS).is_ok(), ok, "{v}");
        }
    }

    #[test]
    fn a_wizard_may_only_call_generators_the_program_offers() {
        let text = CRANE.replace("generate.crane_project", "generate.anything");
        let why = Wizard::parse(&text, GENERATORS).unwrap_err();
        assert!(why.contains("not a generator this program offers"), "{why}");
    }

    #[test]
    fn ranges_and_choices_must_stay_inside_what_the_generator_accepts() {
        let wide = CRANE.replace("max = 4", "max = 9");
        let why = Wizard::parse(&wide, GENERATORS).unwrap_err();
        assert!(why.contains("field units"), "{why}");
        let odd = CRANE.replace(
            r#"{ value = "frequency", label = "Frequency drive" }]
visible_if"#,
            r#"{ value = "steam", label = "Steam" }]
visible_if"#,
        );
        let why = Wizard::parse(&odd, GENERATORS).unwrap_err();
        assert!(why.contains("steam"), "{why}");
        let wrong_kind = CRANE.replace(r#"kind = "number""#, r#"kind = "toggle""#);
        assert!(Wizard::parse(&wrong_kind, GENERATORS).is_err());
        let nope = CRANE.replace(r#"param = "hoist_units""#, r#"param = "sky_hooks""#);
        assert!(
            Wizard::parse(&nope, GENERATORS)
                .unwrap_err()
                .contains("sky_hooks")
        );
    }

    #[test]
    fn structure_mistakes_are_refused() {
        let twice = CRANE.replace(r#"id = "hoist""#, r#"id = "units""#);
        assert!(
            Wizard::parse(&twice, GENERATORS)
                .unwrap_err()
                .contains("twice")
        );
        let same_param = CRANE.replace(r#"param = "travel_drive""#, r#"param = "hoist_drive""#);
        assert!(Wizard::parse(&same_param, GENERATORS).is_err());
        let later = CRANE.replace(r#"field = "units""#, r#"field = "travel""#);
        assert!(
            Wizard::parse(&later, GENERATORS)
                .unwrap_err()
                .contains("earlier field")
        );
        let empty_if = CRANE.replace(
            r#"{ field = "units", at_least = 2 }"#,
            r#"{ field = "units" }"#,
        );
        assert!(
            Wizard::parse(&empty_if, GENERATORS)
                .unwrap_err()
                .contains("no test")
        );
        let engine = CRANE.replace(
            r#"title = "New crane project""#,
            "title = \"x\"\nengine = \"engine.wasm\"",
        );
        assert!(
            Wizard::parse(&engine, GENERATORS)
                .unwrap_err()
                .contains("engine")
        );
        assert!(Wizard::parse(&format!("{CRANE}\n[surprise]\nx=1"), GENERATORS).is_err());
        assert!(Wizard::parse(&CRANE.replace("format = 1", "format = 2"), GENERATORS).is_err());
        assert!(Wizard::parse(&"x".repeat(MAX_FILE_BYTES + 1), GENERATORS).is_err());
        let fixed_clash = CRANE.replace(
            "generator = \"generate.crane_project\"",
            "generator = \"generate.crane_project\"\nfixed = { hoist_units = 2 }",
        );
        assert!(Wizard::parse(&fixed_clash, GENERATORS).is_err());
        let fixed_bad = CRANE.replace(
            "generator = \"generate.crane_project\"",
            "generator = \"generate.crane_project\"\nfixed = { nothing = 2 }",
        );
        assert!(Wizard::parse(&fixed_bad, GENERATORS).is_err());
    }

    #[test]
    fn fixed_answers_go_to_the_generator_without_a_field() {
        let text = CRANE.replace(
            "generator = \"generate.crane_project\"",
            "generator = \"generate.plant_project\"\nfixed = { plant = \"control_centre\" }",
        );
        // the crane fields no longer match this generator
        assert!(Wizard::parse(&text, GENERATORS).is_err());
        let plant = r#"
format = 1
[wizard]
id = "mcc"
title = "Motor control centre"
generator = "generate.plant_project"
fixed = { plant = "control_centre" }
[[field]]
id = "n"
label = "Feeders"
kind = "number"
param = "count"
min = 1
max = 8
default = 4
[[field]]
id = "rev"
label = "Reversing feeders"
kind = "toggle"
param = "extra"
"#;
        let w = Wizard::parse(plant, GENERATORS).unwrap();
        let p = w.params(&w.defaults(GENERATORS), GENERATORS).unwrap();
        assert_eq!(p["plant"], json!("control_centre"));
        assert_eq!(p["count"], json!(4));
        assert_eq!(p["extra"], json!(false));
    }

    const ROWS: &[(&str, ColumnKind)] =
        &[("load_t", ColumnKind::Number), ("note", ColumnKind::Text)];
    const SPECTRUM: &[GeneratorSpec] = &[GeneratorSpec {
        opens_project: true,
        id: "generate.spectrum",
        makes: "test",
        params: &[ParamSpec {
            name: "lifts",
            kind: ParamKind::Rows {
                columns: ROWS,
                max_rows: 5,
            },
        }],
    }];

    use super::super::generators::ColumnKind;

    #[test]
    fn a_table_collects_repeating_rows() {
        let text = r#"
format = 1
[wizard]
id = "duty"
title = "Duty"
generator = "generate.spectrum"
[[field]]
id = "lifts"
label = "Load spectrum"
kind = "table"
param = "lifts"
min_rows = 1
max_rows = 3
columns = [
  { id = "load_t", label = "Load", kind = "number", unit = "t", min = 0, max = 50 },
  { id = "note", label = "Note", kind = "text" },
]
"#;
        let w = Wizard::parse(text, SPECTRUM).unwrap();
        let mut a = w.defaults(SPECTRUM);
        assert!(w.params(&a, SPECTRUM).is_err(), "needs one row");
        a.insert("lifts".into(), json!([{ "load_t": 12.5, "note": "full" }]));
        assert!(w.params(&a, SPECTRUM).is_ok());
        a.insert("lifts".into(), json!([{ "load_t": 99, "note": "x" }]));
        let bad = w.params(&a, SPECTRUM).unwrap_err();
        assert!(bad[0].why.contains("row 1"), "{bad:?}");
        let row = json!({ "load_t": 1, "note": "x" });
        a.insert("lifts".into(), Value::Array(vec![row; 4]));
        assert!(w.params(&a, SPECTRUM).is_err(), "too many rows");
        // columns must match what the generator reads
        assert!(
            Wizard::parse(&text.replace(r#"id = "note""#, r#"id = "memo""#), SPECTRUM).is_err()
        );
    }

    const FEEDERS: &[(&str, ColumnKind)] = &[
        ("name", ColumnKind::Text),
        ("count", ColumnKind::Number),
        ("starter", ColumnKind::Text),
        ("heater", ColumnKind::Bool),
    ];
    const LINEUP: &[GeneratorSpec] = &[GeneratorSpec {
        opens_project: true,
        id: "generate.lineup",
        makes: "test",
        params: &[ParamSpec {
            name: "feeders",
            kind: ParamKind::Rows {
                columns: FEEDERS,
                max_rows: 40,
            },
        }],
    }];
    const FEEDER_WIZARD: &str = r#"
format = 1
[wizard]
id = "lineup"
title = "Lineup"
generator = "generate.lineup"
[[field]]
id = "feeders"
label = "Feeders"
kind = "table"
param = "feeders"
min_rows = 1
max_rows = 40
columns = [
  { id = "name", label = "Name", kind = "text" },
  { id = "count", label = "Count", kind = "number", min = 1, max = 20, default = 1 },
  { id = "starter", label = "Starter", kind = "choice", default = "dol", options = [
    { value = "dol", label = "DOL" }, { value = "star-delta", label = "Star-delta" },
    { value = "drive", label = "Drive" } ] },
  { id = "heater", label = "Heater", kind = "toggle" },
]
"#;

    #[test]
    fn choice_and_toggle_columns_are_checked_and_new_rows_use_the_defaults() {
        let w = Wizard::parse(FEEDER_WIZARD, LINEUP).unwrap();
        let cols = &w.fields[0].columns;
        assert_eq!(
            new_row(cols),
            json!({ "name": "", "count": 1, "starter": "dol", "heater": false })
        );
        let mut a = w.defaults(LINEUP);
        let row = json!({ "name": "P1", "count": 2, "starter": "drive", "heater": true });
        a.insert("feeders".into(), Value::Array(vec![row]));
        assert!(w.params(&a, LINEUP).is_ok());
        let bad = json!({ "name": "P1", "count": 2, "starter": "wye", "heater": true });
        a.insert("feeders".into(), Value::Array(vec![bad]));
        assert!(w.params(&a, LINEUP).unwrap_err()[0].why.contains("options"));
        let bad = json!({ "name": "P1", "count": 2, "starter": "dol", "heater": "yes" });
        a.insert("feeders".into(), Value::Array(vec![bad]));
        assert!(w.params(&a, LINEUP).is_err());
        // a choice column needs options, other columns must not have them, defaults must fit
        let no_opts = FEEDER_WIZARD.replace(
            r#"default = "dol", options"#,
            r#"default = "dol", x_options"#,
        );
        assert!(Wizard::parse(&no_opts, LINEUP).is_err());
        let bad_default = FEEDER_WIZARD.replace(r#"default = "dol""#, r#"default = "wye""#);
        assert!(Wizard::parse(&bad_default, LINEUP).is_err());
        let bad_count = FEEDER_WIZARD.replace("max = 20, default = 1", "max = 20, default = 99");
        assert!(Wizard::parse(&bad_count, LINEUP).is_err());
        // the generator reads the toggle as a switch: a text column cannot stand in for it
        let wrong = FEEDER_WIZARD.replace(r#"kind = "toggle""#, r#"kind = "text""#);
        assert!(Wizard::parse(&wrong, LINEUP).is_err());
    }

    #[test]
    fn pasted_rows_are_read_like_typed_ones() {
        let w = Wizard::parse(FEEDER_WIZARD, LINEUP).unwrap();
        let cols = &w.fields[0].columns;
        let tsv = "Name\tCount\tStarter\tHeater\nPump 1\t2\tStar-delta\tyes\n\nFan\t1\tdrive\t\n";
        let rows = parse_rows(cols, tsv).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            json!({ "name": "Pump 1", "count": 2.0, "starter": "star-delta", "heater": true })
        );
        assert_eq!(rows[1]["heater"], json!(false));
        // semicolons and commas, no header; a decimal comma is not a separator there
        let rows = parse_rows(cols, "Mixer;1;DOL;x").unwrap();
        assert_eq!(rows[0]["starter"], json!("dol"));
        let rows = parse_rows(cols, "Mixer,1,dol,0").unwrap();
        assert_eq!(rows[0]["heater"], json!(false));
        // the problem names the line and the column
        let e = parse_rows(cols, "A\t1\tdol\tno\nB\t1\twye\tno").unwrap_err();
        assert!(e.contains("line 2") && e.contains("Starter"), "{e}");
        assert!(
            parse_rows(cols, "A\t1\tdol")
                .unwrap_err()
                .contains("3 cells")
        );
        // pasted rows still pass the form's own check
        let mut a = w.defaults(LINEUP);
        a.insert(
            "feeders".into(),
            Value::Array(vec![
                json!({ "name": "x", "count": 99, "starter": "dol", "heater": false }),
            ]),
        );
        assert!(w.params(&a, LINEUP).is_err());
    }
}
