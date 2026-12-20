//! Turns the user's answers into module instances: which modules are active for each crane, and
//! which variant each takes.

use super::condition::{Context, Val, eval_all};
use super::module_set::{ModuleSet, Param, ParamType, matches_id};
use super::naming::{Side, facing};

/// All answers: project-wide values and one set of values per crane (later wins).
#[derive(Debug, Clone, Default)]
pub struct ProjectInput {
    pub values: Context,
    pub cranes: Vec<Context>,
    /// Number of the first crane (0 or 1 is the first crane of the project). A project that holds
    /// only the second crane of a tandem sets 2, so its facing and codes stay those of crane 2.
    pub first_crane: u32,
}

/// One active module of one crane.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub module: String,
    pub variant: Option<String>,
    /// 1-based crane number.
    pub crane: u32,
    /// The full context the module was resolved in, including `variant`.
    pub ctx: Context,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResolveError {
    NoCranes,
    Condition(String),
    /// A module has variants but none matches.
    NoVariant {
        module: String,
        crane: u32,
    },
    /// Two active modules exclude each other.
    Excluded {
        module: String,
        other: String,
        crane: u32,
    },
    /// An answer does not fit its parameter.
    BadAnswer {
        param: String,
    },
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoCranes => write!(f, "the project has no crane"),
            Self::Condition(c) => write!(f, "condition `{c}` cannot be read"),
            Self::NoVariant { module, crane } => {
                write!(f, "no variant of module `{module}` fits crane {crane}")
            }
            Self::Excluded {
                module,
                other,
                crane,
            } => {
                write!(
                    f,
                    "on crane {crane} module `{module}` excludes the active module `{other}`"
                )
            }
            Self::BadAnswer { param } => write!(f, "the answer for `{param}` does not fit it"),
        }
    }
}

impl std::error::Error for ResolveError {}

fn side(s: Side) -> &'static str {
    if s == Side::Ahead { "ahead" } else { "astern" }
}

fn fits(p: &Param, v: &Val) -> bool {
    let type_ok = matches!(
        (p.ty, v),
        (ParamType::Bool, Val::Bool(_))
            | (ParamType::Int, Val::Int(_))
            | (ParamType::Number, Val::Int(_))
            | (ParamType::Number, Val::Text(_))
            | (ParamType::Enum | ParamType::Text, Val::Text(_))
            | (ParamType::Rows, _)
    );
    let number_ok =
        !matches!((p.ty, v), (ParamType::Number, Val::Text(t)) if t.parse::<f64>().is_err());
    type_ok && number_ok && (p.values.is_empty() || p.ty == ParamType::Text || p.values.contains(v))
}

fn context(set: &ModuleSet, input: &ProjectInput, crane: usize) -> Result<Context, ResolveError> {
    let mut c = Context::new();
    for p in &set.params {
        if let Some(d) = &p.default {
            c.insert(p.name.clone(), d.clone());
        }
    }
    for (k, v) in input.values.iter().chain(input.cranes[crane].iter()) {
        if let Some(p) = set.params.iter().find(|p| p.name == *k)
            && !fits(p, v)
        {
            return Err(ResolveError::BadAnswer { param: k.clone() });
        }
        c.insert(k.clone(), v.clone());
    }
    let n = input.first_crane.max(1) + crane as u32;
    c.insert("crane.index".into(), i64::from(n).into());
    // The controller provides the hoist selection: a pendant with a selector, or a radio profile
    // with a selection output. Derived here unless the answers say it.
    let given = input
        .values
        .iter()
        .chain(input.cranes[crane].iter())
        .any(|(k, _)| k == "hoist.selector.controller");
    if !given {
        let text = |k: &str| match c.get(k) {
            Some(Val::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let on = |k: &str| matches!(c.get(k), Some(Val::Bool(true)));
        let by_controller = match text("controller.kind").as_str() {
            "pendant" => on("pendant.selector"),
            "radio" => matches!(
                text("radio.profile").as_str(),
                "radio_10" | "radio_multi_hoist"
            ),
            _ => false,
        };
        c.insert("hoist.selector.controller".into(), Val::Bool(by_controller));
    }
    c.insert("cranes".into(), (input.cranes.len() as i64).into());
    let f = facing(n);
    c.insert("collision_side".into(), Val::Text(side(f.collision).into()));
    c.insert(
        "end_limit_side".into(),
        Val::Text(side(f.end_limits).into()),
    );
    Ok(c)
}

fn ev(w: &[String], ctx: &Context) -> Result<bool, ResolveError> {
    eval_all(w, ctx).map_err(|e| ResolveError::Condition(e.to_string()))
}

/// Active modules per crane in document order.
pub fn resolve(set: &ModuleSet, input: &ProjectInput) -> Result<Vec<Instance>, ResolveError> {
    if input.cranes.is_empty() {
        return Err(ResolveError::NoCranes);
    }
    let mut out: Vec<Instance> = Vec::new();
    for ci in 0..input.cranes.len() {
        let crane = input.first_crane.max(1) + ci as u32;
        let base = context(set, input, ci)?;
        let first = out.len();
        for m in &set.modules {
            if !ev(&m.when, &base)? {
                continue;
            }
            let mut ctx = base.clone();
            let variant = if m.variants.is_empty() {
                None
            } else {
                let mut found = None;
                for v in &m.variants {
                    if ev(&v.when, &base)? {
                        found = Some(v.id.clone());
                        break;
                    }
                }
                let v = found.ok_or_else(|| ResolveError::NoVariant {
                    module: m.id.clone(),
                    crane,
                })?;
                ctx.insert("variant".into(), Val::Text(v.clone()));
                ctx.insert(format!("variant.{}", m.id), Val::Text(v.clone()));
                Some(v)
            };
            out.push(Instance {
                module: m.id.clone(),
                variant,
                crane,
                ctx,
            });
        }
        // Exclusions among the modules of this crane.
        let mine = &out[first..];
        for inst in mine {
            let m = set
                .modules
                .iter()
                .find(|m| m.id == inst.module)
                .expect("known module");
            if let Some(o) = m.excludes.iter().find(|e| {
                mine.iter()
                    .any(|i| i.module != m.id && matches_id(e, &i.module))
            }) {
                return Err(ResolveError::Excluded {
                    module: m.id.clone(),
                    other: o.clone(),
                    crane,
                });
            }
        }
    }
    Ok(out)
}
