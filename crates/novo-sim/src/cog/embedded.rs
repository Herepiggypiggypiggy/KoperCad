//! The copy of a cog a project carries (project properties `cog:<file>` and `cog:<file>:st`),
//! so a project runs without the library folder.

use novo_core::{Project, Value};

use super::model::Cog;
use super::spec::CogError;

/// The project property that holds a cog's `.cog.toml` text.
pub fn toml_key(file: &str) -> String {
    format!("cog:{file}")
}

/// The project property that holds a cog's program text.
pub fn st_key(file: &str) -> String {
    format!("cog:{file}:st")
}

/// A cog the project carries a copy of.
pub fn embedded(project: &Project, file: &str) -> Option<Result<Cog, CogError>> {
    let props = &project.info().properties;
    let (Some(Value::Text(toml)), Some(Value::Text(st))) =
        (props.get(&toml_key(file)), props.get(&st_key(file)))
    else {
        return None;
    };
    Some(Cog::from_texts(file, toml, st))
}

/// A lookup that finds cogs only in the project's own copies. The program runs in the
/// sandboxed interpreter either way; callers that ask a person before running a copy (the
/// app) pass their own lookup instead.
pub fn embedded_lookup(project: &Project) -> impl Fn(&str) -> Result<Cog, String> + '_ {
    move |file| match embedded(project, file) {
        Some(Ok(cog)) => Ok(cog),
        Some(Err(e)) => Err(e.to_string()),
        None => Err("the project carries no copy of this cog".into()),
    }
}
