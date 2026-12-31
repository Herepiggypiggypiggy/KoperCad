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

/// Format 2 adds `[[step]]` and `step` on fields; a format 1 file is one step.
pub const WIZARD_FORMAT: u32 = 2;
pub const MAX_STEPS: usize = 12;
pub const MAX_FILE_BYTES: usize = 192 * 1024;
pub const MAX_FIELDS: usize = 160;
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
    /// Free short text.
    Text,
    /// One part from the catalogue; the options come from the host ([`PickProvider`]) for the
    /// field's `source` and the earlier answers it filters by, with `options` as the fallback.
    Pick,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionDecl {
    pub value: String,
    pub label: String,
    /// A field option only: offered when an earlier answer says so (a dependent choice).
    pub when: Option<Condition>,
}

/// Where a `pick` field's options come from.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PickSource {
    /// The kind of part the host looks up (for example `motor`).
    pub query: String,
    /// Catalogue attribute -> earlier field whose answer filters on it.
    #[serde(default)]
    pub filter_by: BTreeMap<String, String>,
    /// Catalogue attribute -> fixed value.
    #[serde(default)]
    pub filter_eq: BTreeMap<String, Value>,
}

/// The host's side of a `pick` field: parts of a kind that pass the filters, as options (value =
/// part id, label = what the person reads). `None` means the host does not know the query; the
/// field's own `options` are used then.
pub trait PickProvider {
    fn pick(&self, query: &str, filters: &BTreeMap<String, Value>) -> Option<Vec<OptionDecl>>;
}

/// No host lookups: `pick` fields use their own options.
pub struct NoPicks;

impl PickProvider for NoPicks {
    fn pick(&self, _: &str, _: &BTreeMap<String, Value>) -> Option<Vec<OptionDecl>> {
        None
    }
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
    /// The answer is one of these.
    pub one_of: Option<Vec<Value>>,
    /// The answer is none of these.
    pub none_of: Option<Vec<Value>>,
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
    /// The step (window page) the field sits on; required when the wizard declares steps.
    #[serde(default)]
    pub in_step: String,
    /// `pick` fields: the catalogue lookup.
    pub source: Option<PickSource>,
    /// A `text` or `pick` field that may stay empty.
    #[serde(default)]
    pub optional: bool,
    /// A `number` field that must be changed from its starting value (a nameplate figure that is
    /// never guessed): the starting value is a problem until the person has entered one.
    #[serde(default)]
    pub required: bool,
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

/// A true-or-false generator parameter the wizard works out from the answers instead of asking.
/// It is true when any group holds, and a group holds when all its conditions do (a condition on
/// a hidden field does not hold).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Derive {
    pub param: String,
    pub any: Vec<Vec<Condition>>,
}

/// One page of a stepped wizard. Fields name their step with `in_step`; a step with no shown field is skipped.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDecl {
    pub id: String,
    pub title: String,
    /// The one "?" sentence of the step.
    #[serde(default)]
    pub help: String,
    /// Skip the whole step unless an earlier field has this answer.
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

/// A ready set of answers for a common case. The fields listed in `estimates` hold planning
/// values the person still has to confirm (a motor current to read from the nameplate).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetDecl {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub help: String,
    pub values: BTreeMap<String, Value>,
    #[serde(default)]
    pub estimates: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    wizard: Head,
    #[serde(default)]
    step: Vec<StepDecl>,
    #[serde(default)]
    field: Vec<FieldDecl>,
    #[serde(default)]
    derive: Vec<Derive>,
    #[serde(default)]
    preset: Vec<PresetDecl>,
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
    /// Parameters worked out from the answers (see [`Derive`]).
    pub derives: Vec<Derive>,
    /// Empty for a single-page wizard.
    pub steps: Vec<StepDecl>,
    pub fields: Vec<FieldDecl>,
    /// Ready answer sets the form offers to start from.
    pub presets: Vec<PresetDecl>,
}

/// One answer that cannot be used, by field id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub field: String,
    pub why: String,
    /// The table row (from 0) the problem is in; `None` for the field as a whole.
    pub row: Option<usize>,
}

pub type Answers = BTreeMap<String, Value>;

fn ident_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// An option's value: an identifier, or a short code such as a channel `A` that a generator
/// reads as it is.
fn value_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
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
        if file.format < 2
            && (!file.step.is_empty() || file.field.iter().any(|f| !f.in_step.is_empty()))
        {
            return Err("steps need wizard format 2".into());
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
            derives: file.derive,
            steps: file.step,
            fields: file.field,
            presets: file.preset,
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
        self.check_steps()?;
        self.check_presets()?;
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
            if f.source.is_some() && f.kind != FieldKind::Pick {
                return Err(at("only a pick has a `source`"));
            }
            for o in &f.options {
                if let Some(c) = &o.when {
                    check_condition(c, &ids)
                        .map_err(|why| at(&format!("option {}: {why}", o.value)))?;
                }
            }
            if f.columns
                .iter()
                .flat_map(|c| &c.options)
                .any(|o| o.when.is_some())
            {
                return Err(at("`when` belongs to field options, not column options"));
            }
            ids.push(&f.id);
            params.push(&f.param);
        }
        let ids: Vec<&str> = self.fields.iter().map(|f| f.id.as_str()).collect();
        for (n, d) in self.derives.iter().enumerate() {
            let at = |why: &str| format!("derive {}: {why}", d.param);
            let p = spec
                .param(&d.param)
                .ok_or_else(|| at(&format!("{} has no such parameter", spec.id)))?;
            if !matches!(p.kind, ParamKind::Bool { .. }) {
                return Err(at("only a true-or-false parameter can be derived"));
            }
            if params.contains(&d.param.as_str())
                || self.fixed.contains_key(&d.param)
                || self.derives[..n].iter().any(|o| o.param == d.param)
            {
                return Err(at("the parameter is already filled"));
            }
            if d.any.is_empty()
                || d.any.len() > 8
                || d.any.iter().any(|g| g.is_empty() || g.len() > 8)
            {
                return Err(at("needs 1 to 8 groups of 1 to 8 conditions"));
            }
            for c in d.any.iter().flatten() {
                check_condition(c, &ids).map_err(|why| at(&why))?;
            }
        }
        for (name, value) in &self.fixed {
            let p = spec
                .param(name)
                .ok_or_else(|| format!("fixed {name}: {} has no such parameter", spec.id))?;
            param_value(&p.kind, value).map_err(|why| format!("fixed {name}: {why}"))?;
        }
        Ok(())
    }

    /// The step checks: ids, text, order of the fields, conditions on earlier fields only.
    fn check_steps(&self) -> Result<(), String> {
        if self.steps.is_empty() {
            if self.fields.iter().any(|f| !f.in_step.is_empty()) {
                return Err("a field names a step but the wizard declares none".into());
            }
            return Ok(());
        }
        if self.steps.len() > MAX_STEPS {
            return Err(format!("more than {MAX_STEPS} steps"));
        }
        let mut last = 0;
        for f in &self.fields {
            let k = self
                .step_index(&f.in_step)
                .ok_or_else(|| format!("field {}: step {:?} is not declared", f.id, f.in_step))?;
            if k < last {
                return Err(format!(
                    "field {}: fields must follow the order of the steps",
                    f.id
                ));
            }
            last = k;
        }
        for (i, st) in self.steps.iter().enumerate() {
            let at = |why: &str| format!("step {}: {why}", st.id);
            if !ident_ok(&st.id)
                || !text_ok(&st.title, 60)
                || st.help.chars().count() > MAX_TEXT * 2
            {
                return Err(at("the id, title or help is not valid"));
            }
            if self.steps[..i].iter().any(|o| o.id == st.id) {
                return Err(at("the id is used twice"));
            }
            if !self.fields.iter().any(|f| f.in_step == st.id) {
                return Err(at("no field sits on it"));
            }
            if let Some(c) = &st.visible_if {
                let earlier: Vec<&str> = self
                    .fields
                    .iter()
                    .filter(|f| self.step_index(&f.in_step).is_some_and(|k| k < i))
                    .map(|f| f.id.as_str())
                    .collect();
                check_condition(c, &earlier).map_err(|why| at(&why))?;
            }
        }
        Ok(())
    }

    /// Position of a declared step.
    pub fn step_index(&self, id: &str) -> Option<usize> {
        self.steps.iter().position(|s| s.id == id)
    }

    /// Every preset names fields of this wizard with answers those fields can take.
    fn check_presets(&self) -> Result<(), String> {
        let mut ids: Vec<&str> = Vec::new();
        if self.presets.len() > 24 {
            return Err("more than 24 presets".into());
        }
        for p in &self.presets {
            let at = |why: &str| format!("preset {}: {why}", p.id);
            if !ident_ok(&p.id) || !text_ok(&p.title, 60) || p.help.chars().count() > MAX_TEXT {
                return Err(at("the id, title or help is not valid"));
            }
            if ids.contains(&p.id.as_str()) {
                return Err(at("the id is used twice"));
            }
            ids.push(&p.id);
            for (field, v) in &p.values {
                let f = self
                    .fields
                    .iter()
                    .find(|f| &f.id == field)
                    .ok_or_else(|| at(&format!("there is no field {field}")))?;
                if let Some((_, why)) = answer_problems(f, v, &f.options).first() {
                    return Err(at(&format!("{field}: {why}")));
                }
            }
            if let Some(e) = p.estimates.iter().find(|e| !p.values.contains_key(*e)) {
                return Err(at(&format!("the estimate {e} has no value")));
            }
        }
        Ok(())
    }

    /// Starts from the parameters a project kept (see [`super::generators::kept_prefix`]): each field whose parameter is among them
    /// takes that value when it is a valid answer for the field (the first of its options for a
    /// choice is not assumed: an invalid or missing value leaves the default). Fields that are
    /// not shown keep their defaults. Returns how many answers were taken.
    pub fn prefill(
        &self,
        answers: &mut Answers,
        kept: &BTreeMap<String, Value>,
        picks: &dyn PickProvider,
    ) -> usize {
        let mut taken = 0;
        for _ in 0..=self.fields.len() {
            // Taking one answer can show another field, so go round until nothing changes.
            let mut again = false;
            for (i, f) in self.fields.iter().enumerate() {
                let Some(kept_v) = kept.get(&f.param) else {
                    continue;
                };
                // Rows kept by an older kit lack the columns added since: they take the column default.
                let v = &with_column_defaults(f, kept_v);
                if answers.get(&f.id) == Some(v) || !self.is_visible(i, answers) {
                    continue;
                }
                let offered = self.options_of(i, answers, picks);
                if answer_problems(f, v, &offered).is_empty() {
                    answers.insert(f.id.clone(), v.clone());
                    taken += 1;
                    again = true;
                }
            }
            if !again {
                break;
            }
        }
        taken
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
        self.step_shown(&f.in_step, answers)
            && f.visible_if.as_ref().is_none_or(|c| self.holds(c, answers))
    }

    /// Whether the step's own condition holds (a step without one always does).
    fn step_shown(&self, step: &str, answers: &Answers) -> bool {
        self.steps
            .iter()
            .find(|s| s.id == step)
            .and_then(|s| s.visible_if.as_ref())
            .is_none_or(|c| self.holds(c, answers))
    }

    /// Whether a condition holds: its field is shown and its answer passes every test.
    fn holds(&self, c: &Condition, answers: &Answers) -> bool {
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
            && c.one_of
                .as_ref()
                .is_none_or(|l| l.iter().any(|e| same(v, e)))
            && c.none_of
                .as_ref()
                .is_none_or(|l| !l.iter().any(|e| same(v, e)))
    }

    /// The options a `choice` or `pick` field offers now: the host's parts for a pick (narrowed
    /// by the earlier answers it filters on), else the declared options whose `when` holds.
    /// Empty for other kinds.
    pub fn options_of(
        &self,
        index: usize,
        answers: &Answers,
        picks: &dyn PickProvider,
    ) -> Vec<OptionDecl> {
        let Some(f) = self.fields.get(index) else {
            return Vec::new();
        };
        if !matches!(f.kind, FieldKind::Choice | FieldKind::Pick) {
            return Vec::new();
        }
        if let Some(src) = &f.source {
            let mut filters = src.filter_eq.clone();
            for (attr, from) in &src.filter_by {
                filters.insert(
                    attr.clone(),
                    answers.get(from).cloned().unwrap_or(Value::Null),
                );
            }
            if let Some(found) = picks.pick(&src.query, &filters) {
                return found;
            }
        }
        f.options
            .iter()
            .filter(|o| o.when.as_ref().is_none_or(|c| self.holds(c, answers)))
            .cloned()
            .collect()
    }

    /// After an answer changed: every shown `choice` or `pick` whose answer is no longer one of
    /// its options falls back to its default when that is still offered, else to the first
    /// option, else (nothing is offered) to empty. Returns the ids that changed, so the form can
    /// say so. Repeats until stable, because one reset can change what a later field offers.
    pub fn reconcile(
        &self,
        answers: &mut Answers,
        generators: &[GeneratorSpec],
        picks: &dyn PickProvider,
    ) -> Vec<String> {
        let spec = generators.iter().find(|g| g.id == self.generator);
        let mut changed: Vec<String> = Vec::new();
        for _ in 0..=self.fields.len() {
            let mut again = false;
            for (i, f) in self.fields.iter().enumerate() {
                if !matches!(f.kind, FieldKind::Choice | FieldKind::Pick)
                    || !self.is_visible(i, answers)
                {
                    continue;
                }
                let offered = self.options_of(i, answers, picks);
                let now = answers.get(&f.id).and_then(Value::as_str).unwrap_or("");
                if offered.iter().any(|o| o.value == now) || (now.is_empty() && f.optional) {
                    continue;
                }
                let default = f
                    .default
                    .as_ref()
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| {
                        spec.and_then(|s| s.param(&f.param))
                            .and_then(|p| match p.kind {
                                ParamKind::Choice { default, .. }
                                | ParamKind::Text { default, .. } => Some(default.to_owned()),
                                _ => None,
                            })
                    });
                let pick = offered
                    .iter()
                    .find(|o| Some(&o.value) == default.as_ref())
                    .or_else(|| offered.first())
                    .map_or(String::new(), |o| o.value.clone());
                answers.insert(f.id.clone(), json!(pick));
                if !changed.contains(&f.id) {
                    changed.push(f.id.clone());
                }
                again = true;
            }
            if !again {
                break;
            }
        }
        changed
    }

    /// What is wrong with the shown fields' answers (hidden fields are not looked at). The
    /// parts of a `pick` field are its own `options` here; see [`Wizard::problems_with`].
    pub fn problems(&self, answers: &Answers, generators: &[GeneratorSpec]) -> Vec<Problem> {
        self.problems_with(answers, generators, &NoPicks)
    }

    /// Like [`Wizard::problems`], with the host's parts for `pick` fields. A table gives one
    /// problem per bad cell, each with its row.
    pub fn problems_with(
        &self,
        answers: &Answers,
        generators: &[GeneratorSpec],
        picks: &dyn PickProvider,
    ) -> Vec<Problem> {
        let spec = generators.iter().find(|g| g.id == self.generator);
        let mut out = Vec::new();
        for (i, f) in self.fields.iter().enumerate() {
            if !self.is_visible(i, answers) {
                continue;
            }
            let v = answers.get(&f.id).unwrap_or(&Value::Null);
            let kind = spec.and_then(|s| s.param(&f.param)).map(|p| p.kind);
            let offered = self.options_of(i, answers, picks);
            let mut found = answer_problems(f, v, &offered);
            if found.is_empty()
                && let Some(why) = kind.and_then(|k| param_value(&k, v).err())
            {
                found.push((None, why));
            }
            out.extend(found.into_iter().map(|(row, why)| Problem {
                field: f.id.clone(),
                why,
                row,
            }));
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
        self.params_with(answers, generators, &NoPicks)
    }

    /// Like [`Wizard::params`], with the host's parts for `pick` fields.
    pub fn params_with(
        &self,
        answers: &Answers,
        generators: &[GeneratorSpec],
        picks: &dyn PickProvider,
    ) -> Result<BTreeMap<String, Value>, Vec<Problem>> {
        let problems = self.problems_with(answers, generators, picks);
        if !problems.is_empty() {
            return Err(problems);
        }
        Ok(self.params_unchecked(answers, generators))
    }

    /// The parameters for the answers as they are, whether or not they are complete. For a live
    /// preview only: Create goes through [`Wizard::params_with`].
    pub fn params_unchecked(
        &self,
        answers: &Answers,
        generators: &[GeneratorSpec],
    ) -> BTreeMap<String, Value> {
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
        for d in &self.derives {
            let on = d
                .any
                .iter()
                .any(|group| group.iter().all(|c| self.holds(c, answers)));
            out.insert(d.param.clone(), json!(on));
        }
        out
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
        ParamKind::Text { default, .. } => Value::from(*default),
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
    if c.equals.is_none()
        && c.not_equals.is_none()
        && c.at_least.is_none()
        && c.at_most.is_none()
        && c.one_of.is_none()
        && c.none_of.is_none()
    {
        return Err("`visible_if` has no test".into());
    }
    if c.one_of
        .iter()
        .chain(&c.none_of)
        .any(|l| l.is_empty() || l.len() > MAX_OPTIONS)
    {
        return Err("`one_of` and `none_of` list 1 to 40 values".into());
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
        ParamKind::Text { max_len, .. } => match v.as_str() {
            Some(t) if t.chars().count() <= *max_len && !t.chars().any(char::is_control) => Ok(()),
            _ => Err(format!("must be text of at most {max_len} characters")),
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
    if f.required && f.kind != FieldKind::Number {
        return Err("`required` belongs to a number field".into());
    }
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
        ParamKind::Text { max_len, default } => {
            if !matches!(f.kind, FieldKind::Text | FieldKind::Pick) {
                return Err("a field of this kind cannot fill a text parameter".into());
            }
            if f.max
                .is_some_and(|m| !whole(m) || m < 1.0 || m > *max_len as f64)
            {
                return Err(format!("the length limit must be 1 to {max_len}"));
            }
            if f.default
                .as_ref()
                .is_some_and(|d| !d.as_str().is_some_and(|t| t.chars().count() <= *max_len))
            {
                return Err("the default is not text inside the limit".into());
            }
            if default.chars().count() > *max_len {
                return Err("the generator's own default is too long".into());
            }
            match (f.kind, &f.source) {
                (FieldKind::Pick, Some(src)) => {
                    if !ident_ok(&src.query)
                        || src.filter_by.len() + src.filter_eq.len() > 8
                        || src
                            .filter_by
                            .keys()
                            .chain(src.filter_eq.keys())
                            .any(|k| !ident_ok(k))
                    {
                        return Err("the pick source is not valid".into());
                    }
                }
                (FieldKind::Pick, None) => return Err("a pick needs a `source`".into()),
                (_, Some(_)) => return Err("only a pick has a `source`".into()),
                _ => {}
            }
            if f.kind == FieldKind::Text && !f.options.is_empty() {
                return Err("a text field has no options".into());
            }
            if f.options.len() > MAX_OPTIONS
                || f.options
                    .iter()
                    .any(|o| !value_ok(&o.value) || !text_ok(&o.label, MAX_TEXT))
            {
                return Err("an option is not valid".into());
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
                        .any(|o| !value_ok(&o.value) || !text_ok(&o.label, MAX_TEXT))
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

/// Whether the person's answer for a shown field can be used (the field's own options).
fn answer_ok(f: &FieldDecl, v: &Value) -> Result<(), String> {
    match answer_problems(f, v, &f.options).into_iter().next() {
        Some((_, why)) => Err(why),
        None => Ok(()),
    }
}

/// Everything wrong with the answer, by table row (`None`: the field as a whole). `offered` is
/// what a `choice` or `pick` field offers now.
fn answer_problems(
    f: &FieldDecl,
    v: &Value,
    offered: &[OptionDecl],
) -> Vec<(Option<usize>, String)> {
    let one = |why: String| vec![(None, why)];
    match f.kind {
        FieldKind::Number => {
            let Some(x) = v.as_f64().filter(|x| x.is_finite()) else {
                return one("enter a number".into());
            };
            let (lo, hi) = (f.min.unwrap_or(f64::MIN), f.max.unwrap_or(f64::MAX));
            if x < lo || x > hi {
                return one(format!("must be from {lo} to {hi}{}", unit_after(&f.unit)));
            }
            let start = f.default.as_ref().and_then(Value::as_f64).unwrap_or(0.0);
            if f.required && x == start {
                return one("enter a value".into());
            }
            Vec::new()
        }
        FieldKind::Choice | FieldKind::Pick => match v.as_str() {
            Some(s) if offered.iter().any(|o| o.value == s) => Vec::new(),
            Some("") if f.optional => Vec::new(),
            _ if offered.is_empty() => one("nothing fits the earlier answers".into()),
            _ => one("choose one of the options".into()),
        },
        FieldKind::Toggle => {
            if v.is_boolean() {
                Vec::new()
            } else {
                one("on or off".into())
            }
        }
        FieldKind::Text => {
            let max = f.max.map_or(MAX_TEXT, |m| m as usize);
            match v.as_str() {
                Some(t) if t.trim().is_empty() && !f.optional => one("enter text".into()),
                Some(t) if t.chars().count() <= max && !t.chars().any(char::is_control) => {
                    Vec::new()
                }
                _ => one(format!("enter text of at most {max} characters")),
            }
        }
        FieldKind::Table => {
            let Some(rows) = v.as_array() else {
                return one("add rows".into());
            };
            let (lo, hi) = (f.min_rows.unwrap_or(0), f.max_rows.unwrap_or(usize::MAX));
            if rows.len() < lo || rows.len() > hi {
                return one(format!("needs {lo} to {hi} rows"));
            }
            let mut out = Vec::new();
            for (n, row) in rows.iter().enumerate() {
                for c in &f.columns {
                    let cell = row.get(&c.id).unwrap_or(&Value::Null);
                    let mut bad = |why: &str| {
                        out.push((Some(n), format!("row {}, {}: {why}", n + 1, c.label)));
                    };
                    match c.kind {
                        ColumnType::Number => {
                            if let Some(why) = number_cell_problem(c, cell) {
                                bad(&why);
                            }
                        }
                        ColumnType::Text => {
                            if !cell.as_str().is_some_and(|s| {
                                s.chars().count() <= 60 && !s.chars().any(char::is_control)
                            }) {
                                bad("enter short text");
                            }
                        }
                        ColumnType::Choice => {
                            if !cell
                                .as_str()
                                .is_some_and(|s| c.options.iter().any(|o| o.value == s))
                            {
                                bad("choose one of the options");
                            }
                        }
                        ColumnType::Toggle => {
                            if !cell.is_boolean() {
                                bad("on or off");
                            }
                        }
                    }
                }
            }
            out
        }
    }
}

/// What is wrong with the cell of a number column, with the range it allows.
pub fn number_cell_problem(c: &ColumnDecl, cell: &Value) -> Option<String> {
    let Some(x) = cell.as_f64().filter(|x| x.is_finite()) else {
        return Some("enter a number".into());
    };
    if c.min.is_some_and(|m| x < m) || c.max.is_some_and(|m| x > m) {
        return Some(match (c.min, c.max) {
            (Some(lo), Some(hi)) => format!("must be from {lo} to {hi}"),
            (Some(lo), None) => format!("must be at least {lo}"),
            (None, hi) => format!("must be at most {}", hi.unwrap_or_default()),
        });
    }
    (c.integer && x.fract() != 0.0).then(|| "a whole number".into())
}

/// The rows of a table with the cells they lack filled from the column defaults (a project kept
/// before a column was added); any other value is returned as it is.
fn with_column_defaults(f: &FieldDecl, v: &Value) -> Value {
    let (FieldKind::Table, Some(rows)) = (f.kind, v.as_array()) else {
        return v.clone();
    };
    Value::Array(
        rows.iter()
            .map(|r| {
                let mut r = r.clone();
                if let Some(o) = r.as_object_mut() {
                    for c in &f.columns {
                        if let (false, Some(d)) = (o.contains_key(&c.id), &c.default) {
                            o.insert(c.id.clone(), d.clone());
                        }
                    }
                }
                r
            })
            .collect(),
    )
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
/// semicolons or commas when the line has no tab. A first line that spells the column labels (with
/// or without their units in brackets, as the table shows them) is skipped. A choice cell is matched by option value or label (case does not matter); a toggle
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
            && cells.iter().zip(columns).all(|(c, d)| {
                c.eq_ignore_ascii_case(&d.label)
                    || c.eq_ignore_ascii_case(&d.id)
                    || (!d.unit.is_empty()
                        && c.eq_ignore_ascii_case(&format!("{} [{}]", d.label, d.unit)))
            })
            && cells.len() == columns.len()
        {
            continue;
        }
        // Trailing columns that declare a default may be left out (a sheet without them).
        let optional = columns
            .iter()
            .skip(cells.len())
            .all(|c| c.default.is_some() && c.kind == ColumnType::Text);
        if cells.len() > columns.len() || !(cells.len() == columns.len() || optional) {
            return Err(format!(
                "line {}: {} cells, the table has {} columns",
                n + 1,
                cells.len(),
                columns.len()
            ));
        }
        let cells_read = cells.len();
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
                    let v = json!(x);
                    if let Some(why) = number_cell_problem(c, &v) {
                        return Err(bad(&why));
                    }
                    v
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
        for c in columns.iter().skip(cells_read) {
            row.insert(c.id.clone(), c.default.clone().unwrap_or_else(|| json!("")));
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
        assert!(Wizard::parse(&CRANE.replace("format = 1", "format = 3"), GENERATORS).is_err());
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
        into_site: false,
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
        into_site: false,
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
    fn a_first_line_with_the_units_in_brackets_is_a_header_too() {
        let with_unit = FEEDER_WIZARD.replace(
            r#"{ id = "count", label = "Count", kind = "number","#,
            r#"{ id = "count", label = "Count", kind = "number", unit = "pcs","#,
        );
        let w = Wizard::parse(&with_unit, LINEUP).unwrap();
        let cols = &w.fields[0].columns;
        // the line the Paste rows box shows, and the bare names, both skip as a header
        for head in [
            "Name;Count [pcs];Starter;Heater",
            "Name;Count;Starter;Heater",
        ] {
            let rows = parse_rows(cols, &format!("{head}\nPump;2;dol;no")).unwrap();
            assert_eq!(rows.len(), 1, "{head}");
        }
        // a first line that is a real row is still a row
        assert_eq!(parse_rows(cols, "Pump;2;dol;no").unwrap().len(), 1);
    }

    #[test]
    fn a_header_line_is_told_from_a_row_column_by_column() {
        // ids differ from labels here, so each way of spelling a column can be told apart
        let w = FEEDER_WIZARD
            .replace(
                r#"{ id = "count", label = "Count", kind = "number","#,
                r#"{ id = "count", label = "Amount", kind = "number", unit = "pcs","#,
            )
            .replace(
                r#"{ id = "name", label = "Name""#,
                r#"{ id = "name", label = "Feeder name""#,
            );
        let w = Wizard::parse(&w, LINEUP).unwrap();
        let cols = &w.fields[0].columns;
        let skipped = |first: &str| {
            parse_rows(cols, &format!("{first}\nPump;2;dol;no"))
                .map(|r| r.len() == 1)
                .unwrap_or(false)
        };
        // by the column ids only
        assert!(skipped("name;count;starter;heater"));
        // by the labels with their units, only
        assert!(skipped("Feeder name;Amount [pcs];Starter;Heater"));
        // the bare labels
        assert!(skipped("Feeder name;Amount;Starter;Heater"));
        // the right unit but another label is not a header: it is read as a row and refused
        assert!(parse_rows(cols, "Feeder name;Whatever [pcs];Starter;Heater").is_err());
        // a unit that does not belong to the column is not a header either
        assert!(parse_rows(cols, "Feeder name;Amount [m];Starter;Heater").is_err());
        // a first line that is a real row is a row
        assert_eq!(parse_rows(cols, "Pump;2;dol;no").unwrap().len(), 1);
    }

    #[test]
    fn a_number_outside_its_range_is_named_with_the_range() {
        let w = Wizard::parse(FEEDER_WIZARD, LINEUP).unwrap();
        let cols = &w.fields[0].columns;
        let e = parse_rows(cols, "Pump;0;dol;no").unwrap_err();
        assert!(e.contains("line 1") && e.contains("must be"), "{e}");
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

    // --- dependent options, catalogue picks, text, per-row problems (format 2) ---

    const FIXTURE: GeneratorSpec = GeneratorSpec {
        id: "generate.fixture",
        makes: "A test generator",
        opens_project: true,
        into_site: false,
        params: &[
            ParamSpec {
                name: "drive",
                kind: ParamKind::Choice {
                    values: &["two_speed", "frequency"],
                    default: "two_speed",
                },
            },
            ParamSpec {
                name: "flag",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "extra",
                kind: ParamKind::Bool { default: false },
            },
            ParamSpec {
                name: "family",
                kind: ParamKind::Choice {
                    values: &["a", "b", "c"],
                    default: "a",
                },
            },
            ParamSpec {
                name: "motor",
                kind: ParamKind::Text {
                    max_len: 24,
                    default: "",
                },
            },
            ParamSpec {
                name: "number",
                kind: ParamKind::Text {
                    max_len: 12,
                    default: "",
                },
            },
            ParamSpec {
                name: "rows",
                kind: ParamKind::Rows {
                    columns: &[
                        ("name", super::super::generators::ColumnKind::Text),
                        ("count", super::super::generators::ColumnKind::Number),
                    ],
                    max_rows: 4,
                },
            },
        ],
    };

    const PICKS: &str = r#"
format = 2
[wizard]
id = "picks"
title = "Picks"
generator = "generate.fixture"

[[step]]
id = "one"
title = "One"

[[field]]
id = "number"
label = "Project number"
kind = "text"
param = "number"
in_step = "one"
max = 12
optional = true

[[field]]
id = "drive"
label = "Drive"
kind = "choice"
param = "drive"
in_step = "one"
options = [
  { value = "two_speed", label = "Two-speed" },
  { value = "frequency", label = "Frequency drive" },
]

[[field]]
id = "motor"
label = "Motor"
kind = "pick"
param = "motor"
in_step = "one"
source = { query = "motor", filter_by = { drive = "drive" }, filter_eq = { frame = "any" } }
options = [{ value = "m-fallback", label = "Fallback motor" }]

[[field]]
id = "rows"
label = "Rows"
kind = "table"
param = "rows"
in_step = "one"
max_rows = 4
columns = [
  { id = "name", label = "Name", kind = "text" },
  { id = "count", label = "Count", kind = "number", min = 1, max = 4, integer = true },
]
"#;

    struct Fixture;

    impl PickProvider for Fixture {
        fn pick(&self, query: &str, f: &BTreeMap<String, Value>) -> Option<Vec<OptionDecl>> {
            assert_eq!(f["frame"], json!("any"), "fixed filters arrive");
            let o = |v: &str, l: &str| OptionDecl {
                value: v.into(),
                label: l.into(),
                when: None,
            };
            match (query, f["drive"].as_str()) {
                ("motor", Some("two_speed")) => Some(vec![
                    o("pc-1", "Pole-changing 1"),
                    o("pc-2", "Pole-changing 2"),
                ]),
                ("motor", Some("frequency")) => Some(vec![o("fd-1", "Drive-rated 1")]),
                _ => None,
            }
        }
    }

    fn picks() -> Wizard {
        Wizard::parse(PICKS, &[FIXTURE]).unwrap()
    }

    #[test]
    fn a_pick_offers_the_hosts_parts_narrowed_by_the_earlier_answer() {
        let w = picks();
        let mut a = w.defaults(&[FIXTURE]);
        let at = w.fields.iter().position(|f| f.id == "motor").unwrap();
        let ids = |a: &Answers| -> Vec<String> {
            w.options_of(at, a, &Fixture)
                .into_iter()
                .map(|o| o.value)
                .collect()
        };
        assert_eq!(ids(&a), ["pc-1", "pc-2"]);
        a.insert("drive".into(), json!("frequency"));
        assert_eq!(ids(&a), ["fd-1"]);
        // Without a host the field's own options are used.
        assert_eq!(w.options_of(at, &a, &NoPicks)[0].value, "m-fallback");
    }

    #[test]
    fn a_pick_answer_must_be_one_of_the_parts_offered_now() {
        let w = picks();
        let mut a = w.defaults(&[FIXTURE]);
        a.insert("motor".into(), json!("pc-2"));
        assert!(w.problems_with(&a, &[FIXTURE], &Fixture).is_empty());
        a.insert("drive".into(), json!("frequency"));
        let bad = w.problems_with(&a, &[FIXTURE], &Fixture);
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].field, "motor");
    }

    #[test]
    fn reconcile_resets_an_answer_the_new_choice_no_longer_offers() {
        let w = picks();
        let mut a = w.defaults(&[FIXTURE]);
        w.reconcile(&mut a, &[FIXTURE], &Fixture);
        assert_eq!(
            a["motor"],
            json!("pc-1"),
            "first part when the default is not offered"
        );
        a.insert("motor".into(), json!("pc-2"));
        assert!(
            w.reconcile(&mut a, &[FIXTURE], &Fixture).is_empty(),
            "still offered: kept"
        );
        a.insert("drive".into(), json!("frequency"));
        assert_eq!(w.reconcile(&mut a, &[FIXTURE], &Fixture), ["motor"]);
        assert_eq!(a["motor"], json!("fd-1"));
    }

    const DEPENDENT: &str = r#"
format = 2
[wizard]
id = "dep"
title = "Dependent"
generator = "generate.fixture"

[[step]]
id = "one"
title = "One"

[[field]]
id = "drive"
label = "Drive"
kind = "choice"
param = "drive"
in_step = "one"
options = [
  { value = "two_speed", label = "Two-speed" },
  { value = "frequency", label = "Frequency drive" },
]

[[field]]
id = "family"
label = "Family"
kind = "choice"
param = "family"
in_step = "one"
options = [
  { value = "a", label = "Family A", when = { field = "drive", equals = "two_speed" } },
  { value = "b", label = "Family B", when = { field = "drive", equals = "two_speed" } },
  { value = "c", label = "Family C", when = { field = "drive", equals = "frequency" } },
]
default = "b"
"#;

    #[test]
    fn options_can_depend_on_an_earlier_answer_and_a_stale_answer_is_a_problem() {
        let w = Wizard::parse(DEPENDENT, &[FIXTURE]).unwrap();
        let mut a = w.defaults(&[FIXTURE]);
        let offered = |a: &Answers| -> Vec<String> {
            w.options_of(1, a, &NoPicks)
                .into_iter()
                .map(|o| o.value)
                .collect()
        };
        assert_eq!(offered(&a), ["a", "b"]);
        assert!(w.problems(&a, &[FIXTURE]).is_empty());
        a.insert("drive".into(), json!("frequency"));
        assert_eq!(offered(&a), ["c"]);
        let bad = w.problems(&a, &[FIXTURE]);
        assert_eq!(bad[0].field, "family", "b is no longer offered");
        // The reset prefers the default, else the first option offered.
        assert_eq!(w.reconcile(&mut a, &[FIXTURE], &NoPicks), ["family"]);
        assert_eq!(a["family"], json!("c"));
        a.insert("drive".into(), json!("two_speed"));
        w.reconcile(&mut a, &[FIXTURE], &NoPicks);
        assert_eq!(a["family"], json!("b"), "the default, offered again");
    }

    #[test]
    fn when_with_nothing_offered_says_so() {
        let mut w = Wizard::parse(DEPENDENT, &[FIXTURE]).unwrap();
        w.fields[1].options.truncate(2);
        let mut a = w.defaults(&[FIXTURE]);
        a.insert("drive".into(), json!("frequency"));
        let bad = w.problems(&a, &[FIXTURE]);
        assert_eq!(bad[0].why, "nothing fits the earlier answers");
    }

    const CHOICE_ON_TEXT: &str = r#"
format = 2
[wizard]
id = "dep"
title = "Dependent"
generator = "generate.fixture"

[[step]]
id = "one"
title = "One"

[[field]]
id = "drive"
label = "Drive"
kind = "choice"
param = "drive"
in_step = "one"
options = [
  { value = "two_speed", label = "Two-speed" },
  { value = "frequency", label = "Frequency drive" },
]

[[field]]
id = "motor"
label = "Motor"
kind = "choice"
param = "motor"
in_step = "one"
"#;

    #[test]
    fn a_text_param_takes_a_choice_only_through_a_pick_or_text_field() {
        let e = Wizard::parse(CHOICE_ON_TEXT, &[FIXTURE]).unwrap_err();
        assert!(e.contains("cannot fill"), "{e}");
    }

    #[test]
    fn text_is_limited_and_optional_text_may_stay_empty() {
        let w = picks();
        let mut a = w.defaults(&[FIXTURE]);
        a.insert("motor".into(), json!("m-fallback"));
        assert!(w.problems(&a, &[FIXTURE]).is_empty(), "optional and empty");
        a.insert("number".into(), json!("a-very-long-project-number"));
        assert_eq!(w.problems(&a, &[FIXTURE])[0].field, "number");
        a.insert("number".into(), json!("bad\u{7}"));
        assert_eq!(w.problems(&a, &[FIXTURE])[0].field, "number");
        a.insert("number".into(), json!("P-100"));
        assert!(w.problems(&a, &[FIXTURE]).is_empty());
    }

    #[test]
    fn a_table_names_every_bad_row() {
        let w = picks();
        let mut a = w.defaults(&[FIXTURE]);
        a.insert("motor".into(), json!("m-fallback"));
        a.insert(
            "rows".into(),
            json!([
                { "name": "a", "count": 2 },
                { "name": "b", "count": 9 },
                { "name": "c", "count": 1.5 },
            ]),
        );
        let bad = w.problems(&a, &[FIXTURE]);
        assert_eq!(
            bad.iter().map(|p| p.row).collect::<Vec<_>>(),
            [Some(1), Some(2)]
        );
        assert!(bad[0].why.starts_with("row 2"), "{}", bad[0].why);
        assert!(bad[1].why.contains("whole number"));
    }

    #[test]
    fn pick_and_text_declarations_are_checked_when_read() {
        let bad = |from: &str, to: &str, why: &str| {
            let e = Wizard::parse(&PICKS.replace(from, to), &[FIXTURE]).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        bad(
            "source = { query = \"motor\", filter_by = { drive = \"drive\" }, filter_eq = { frame = \"any\" } }\n",
            "",
            "needs a `source`",
        );
        bad(
            "kind = \"pick\"",
            "kind = \"text\"",
            "only a pick has a `source`",
        );
        bad("max = 12", "max = 99", "length limit");
        bad(
            "{ value = \"m-fallback\", label = \"Fallback motor\" }",
            "{ value = \"m-fallback\", label = \"Fallback motor\", when = { field = \"later\", equals = 1 } }",
            "earlier field",
        );
        bad(
            "{ id = \"count\", label = \"Count\", kind = \"number\", min = 1, max = 4, integer = true }",
            "{ id = \"count\", label = \"Count\", kind = \"number\", min = 1, max = 4, integer = true }, { id = \"kind\", label = \"Kind\", kind = \"choice\", options = [{ value = \"a\", label = \"A\", when = { field = \"drive\", equals = \"x\" } }] }",
            "columns do not match",
        );
    }

    #[test]
    fn the_review_shows_the_label_of_a_pick() {
        let w = picks();
        let mut a = w.defaults(&[FIXTURE]);
        w.reconcile(&mut a, &[FIXTURE], &Fixture);
        let r = w.review(&a, &Fixture);
        let motor = r.iter().find(|l| l.label == "Motor").unwrap();
        assert_eq!(motor.value, "Pole-changing 1");
    }

    #[test]
    fn prefill_takes_valid_kept_values_and_follows_what_they_show() {
        let w = crane();
        let mut a = w.defaults(GENERATORS);
        let kept: BTreeMap<String, Value> = [
            ("hoist_units".to_owned(), json!(3)),
            ("travel_drive".to_owned(), json!("two_speed")),
            ("hoist_drive".to_owned(), json!("rubbish")),
        ]
        .into();
        // `travel` shows only with two or more units, so it is taken after `units`.
        assert_eq!(w.prefill(&mut a, &kept, &NoPicks), 2);
        assert_eq!(a["units"], json!(3));
        assert_eq!(a["travel"], json!("two_speed"));
        assert_eq!(
            a["hoist"],
            json!("two_speed"),
            "the invalid value left the default"
        );
    }

    #[test]
    fn prefill_leaves_hidden_fields_alone() {
        let w = crane();
        let mut a = w.defaults(GENERATORS);
        let kept: BTreeMap<String, Value> =
            [("travel_drive".to_owned(), json!("two_speed"))].into();
        assert_eq!(w.prefill(&mut a, &kept, &NoPicks), 0);
        assert_eq!(a["travel"], json!("frequency"));
    }

    #[test]
    fn a_condition_can_list_the_answers_it_wants_or_refuses() {
        let text = CRANE.replace(
            "visible_if = { field = \"units\", at_least = 2 }",
            "visible_if = { field = \"hoist\", none_of = [\"frequency\"] }",
        );
        let w = Wizard::parse(&text, GENERATORS).unwrap();
        let mut a = w.defaults(GENERATORS);
        assert!(w.is_visible(2, &a), "two-speed hoist: shown");
        a.insert("hoist".into(), json!("frequency"));
        assert!(!w.is_visible(2, &a));
        let one = text.replace(
            "none_of = [\"frequency\"]",
            "one_of = [\"frequency\", \"x\"]",
        );
        let w = Wizard::parse(&one, GENERATORS).unwrap();
        assert!(w.is_visible(2, &a));
        let empty = text.replace("none_of = [\"frequency\"]", "one_of = []");
        assert!(
            Wizard::parse(&empty, GENERATORS)
                .unwrap_err()
                .contains("one_of")
        );
    }

    const DERIVED: &str = r#"
format = 2
[wizard]
id = "derived"
title = "Derived"
generator = "generate.fixture"

[[step]]
id = "one"
title = "One"

[[field]]
id = "drive"
label = "Drive"
kind = "choice"
param = "drive"
in_step = "one"
options = [
  { value = "two_speed", label = "Two-speed" },
  { value = "frequency", label = "Frequency drive" },
]

[[field]]
id = "extra"
label = "Extra"
kind = "toggle"
param = "extra"
in_step = "one"
default = false
visible_if = { field = "drive", equals = "frequency" }

[[derive]]
param = "flag"
any = [
  [{ field = "drive", equals = "two_speed" }],
  [{ field = "drive", equals = "frequency" }, { field = "extra", equals = true }],
]
"#;

    #[test]
    fn a_derived_parameter_is_true_when_any_group_holds_and_never_asked() {
        let w = Wizard::parse(DERIVED, &[FIXTURE]).unwrap();
        let mut a = w.defaults(&[FIXTURE]);
        let flag = |a: &Answers| w.params(a, &[FIXTURE]).unwrap()["flag"].clone();
        assert_eq!(flag(&a), json!(true), "first group");
        a.insert("drive".into(), json!("frequency"));
        assert_eq!(flag(&a), json!(false), "second group needs the toggle");
        a.insert("extra".into(), json!(true));
        assert_eq!(flag(&a), json!(true));
        // A hidden field never makes a group hold.
        a.insert("drive".into(), json!("two_speed"));
        a.insert("extra".into(), json!(true));
        assert_eq!(
            flag(&a),
            json!(true),
            "first group again, the toggle is hidden"
        );
        assert!(w.fields.iter().all(|f| f.param != "flag"));
    }

    #[test]
    fn derive_declarations_are_checked_when_read() {
        let bad = |from: &str, to: &str, why: &str| {
            let e = Wizard::parse(&DERIVED.replace(from, to), &[FIXTURE]).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        bad(
            "param = \"flag\"",
            "param = \"drive\"",
            "only a true-or-false",
        );
        bad(
            "param = \"flag\"",
            "param = \"nothing\"",
            "no such parameter",
        );
        bad(
            "field = \"extra\", equals = true",
            "field = \"ghost\", equals = true",
            "earlier field",
        );
        bad("any = [", "any = [\n  [],", "needs 1 to 8");
    }

    #[test]
    fn a_required_number_must_leave_its_starting_value() {
        let text = CRANE.replace(
            "default = 1\nsection = \"Hoists\"",
            "default = 1\nrequired = true\nsection = \"Hoists\"",
        );
        let w = Wizard::parse(&text, GENERATORS).unwrap();
        let mut a = w.defaults(GENERATORS);
        let bad = w.problems(&a, GENERATORS);
        assert_eq!(
            (bad[0].field.as_str(), bad[0].why.as_str()),
            ("units", "enter a value")
        );
        a.insert("units".into(), json!(2));
        assert!(w.problems(&a, GENERATORS).is_empty());
        let on_choice = text.replace(
            "kind = \"choice\"\nparam = \"hoist_drive\"",
            "kind = \"choice\"\nrequired = true\nparam = \"hoist_drive\"",
        );
        assert!(
            Wizard::parse(&on_choice, GENERATORS)
                .unwrap_err()
                .contains("number field")
        );
    }
}
