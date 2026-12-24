//! Template entries (`*.template.toml`, contribution kind `template` of add-on API 3).
//!
//! A template is one row in File > Templates and examples, under the add-on's name. It either
//! opens one of the add-on's wizards (`wizard = "<wizard id>"`) or runs a generator at once with
//! fixed answers (`generator = "generate.crane_project"` and a `[template.params]` table).
//! With `wizard`, `[template.params]` are the answers the wizard starts from.
//!
//! ```toml
//! format = 1
//!
//! [template]
//! id = "overhead-crane"
//! name = "Overhead crane"
//! description = "Girder, hoists and radio, sized by the configurator."
//! wizard = "configure"
//! keywords = ["crane", "hoist"]
//! ```

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::generators::{GeneratorSpec, ParamKind};

pub const TEMPLATE_FORMAT: u32 = 1;
pub const MAX_FILE_BYTES: usize = 32 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    template: Template,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub id: String,
    /// At most 40 characters: the card title and the Ctrl K row.
    pub name: String,
    /// At most 160 characters: one sentence on the card.
    pub description: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    /// What the Ctrl K row says before the name, at most 24 characters; empty means
    /// "New from template". A template that makes no project (a check) says what it does.
    #[serde(default)]
    pub verb: String,
    /// The id of a wizard of the same add-on to open.
    pub wizard: Option<String>,
    /// Or a generator to run with `params`.
    pub generator: Option<String>,
    #[serde(default)]
    pub params: BTreeMap<String, Value>,
}

impl Template {
    pub fn parse(text: &str, generators: &[GeneratorSpec]) -> Result<Template, String> {
        if text.len() > MAX_FILE_BYTES {
            return Err(format!(
                "the template file is too large ({} bytes)",
                text.len()
            ));
        }
        let file: File = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        if file.format == 0 || file.format > TEMPLATE_FORMAT {
            return Err(format!(
                "the template is format {}; this program reads format {TEMPLATE_FORMAT}",
                file.format
            ));
        }
        let t = file.template;
        t.check(generators)?;
        Ok(t)
    }

    fn check(&self, generators: &[GeneratorSpec]) -> Result<(), String> {
        let word = |s: &str| {
            !s.is_empty()
                && s.len() <= 40
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        };
        let short = |s: &str, max: usize| {
            !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
        };
        if !word(&self.id) {
            return Err(format!(
                "the template id {:?} is not a short lowercase word",
                self.id
            ));
        }
        if !short(&self.name, 40) {
            return Err("the name is empty or longer than 40 characters".into());
        }
        if self.verb.len() > 24 || self.verb.chars().any(char::is_control) {
            return Err("the verb is at most 24 characters".to_owned());
        }
        if !short(&self.description, 160) {
            return Err("the description is empty or longer than 160 characters".into());
        }
        if self.keywords.len() > 12 || self.keywords.iter().any(|k| !short(k, 24)) {
            return Err("at most 12 keywords of 24 characters".into());
        }
        match (&self.wizard, &self.generator) {
            (Some(w), None) => {
                if !word(w) {
                    return Err(format!("the wizard id {w:?} is not a short lowercase word"));
                }
            }
            (None, Some(g)) => {
                let spec = generators
                    .iter()
                    .find(|s| s.id == *g)
                    .ok_or_else(|| format!("{g} is not a generator this program offers"))?;
                check_params(spec, &self.params)?;
            }
            _ => return Err("name exactly one of `wizard` and `generator`".into()),
        }
        Ok(())
    }
}

/// Every value in `params` is one the generator takes. A template that opens a wizard is checked
/// with that wizard's generator, when the add-on's content is read.
pub(super) fn check_params(
    spec: &GeneratorSpec,
    params: &BTreeMap<String, Value>,
) -> Result<(), String> {
    let g = spec.id;
    for (name, value) in params {
        let p = spec
            .param(name)
            .ok_or_else(|| format!("{g} has no parameter {name}"))?;
        let ok = match p.kind {
            ParamKind::Int { min, max, .. } => {
                value.as_i64().is_some_and(|n| (min..=max).contains(&n))
            }
            ParamKind::Number { min, max, .. } => {
                value.as_f64().is_some_and(|x| x >= min && x <= max)
            }
            ParamKind::Choice { values, .. } => value.as_str().is_some_and(|s| values.contains(&s)),
            ParamKind::Text { max_len, .. } => {
                value.as_str().is_some_and(|t| t.chars().count() <= max_len)
            }
            ParamKind::Bool { .. } => value.is_boolean(),
            ParamKind::Rows { .. } => value.is_array(),
        };
        if !ok {
            return Err(format!("the value of {name} is not accepted by {g}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::generators::GENERATORS;
    use super::*;

    #[test]
    fn a_wizard_template_may_preset_answers_its_generator_takes() {
        let text = format!("{WIZ}[template.params]\nfamily = \"wago-750\"\n");
        let t = Template::parse(&text, GENERATORS).unwrap();
        let spec = GENERATORS
            .iter()
            .find(|g| g.id == "generate.plc_station")
            .unwrap();
        assert!(check_params(spec, &t.params).is_ok());
        let bad = [("family".to_owned(), Value::from("nobody"))].into();
        assert!(check_params(spec, &bad).unwrap_err().contains("family"));
    }

    const WIZ: &str =
        "format = 1\n[template]\nid = \"a\"\nname = \"A\"\ndescription = \"d\"\nwizard = \"w\"\n";
    const DIRECT: &str = "format = 1\n[template]\nid = \"a\"\nname = \"A\"\ndescription = \"d\"\ngenerator = \"generate.crane_project\"\nparams = { hoist_units = 3 }\n";

    #[test]
    fn a_verb_is_optional_and_short() {
        assert_eq!(Template::parse(WIZ, GENERATORS).unwrap().verb, "");
        let with = WIZ.replace("wizard = ", "verb = \"Crane check\"\nwizard = ");
        assert_eq!(
            Template::parse(&with, GENERATORS).unwrap().verb,
            "Crane check"
        );
        let long = WIZ.replace(
            "wizard = ",
            "verb = \"a verb that is much too long to fit\"\nwizard = ",
        );
        assert!(Template::parse(&long, GENERATORS).is_err());
    }

    #[test]
    fn both_shapes_read() {
        assert_eq!(
            Template::parse(WIZ, GENERATORS).unwrap().wizard.as_deref(),
            Some("w")
        );
        assert!(
            Template::parse(DIRECT, GENERATORS)
                .unwrap()
                .generator
                .is_some()
        );
    }

    #[test]
    fn mistakes_are_refused() {
        let bad = |t: String| Template::parse(&t, GENERATORS).is_err();
        assert!(bad(WIZ.replace("wizard = \"w\"\n", "")), "needs a target");
        assert!(bad(format!("{DIRECT}wizard = \"w\"\n")), "not both");
        assert!(bad(DIRECT.replace("hoist_units = 3", "hoist_units = 30")));
        assert!(bad(DIRECT.replace("hoist_units", "sky")));
        assert!(bad(DIRECT.replace("generate.crane_project", "generate.x")));
        assert!(bad(WIZ.replace(
            "name = \"A\"",
            &format!("name = \"{}\"", "n".repeat(41))
        )));
        assert!(bad(WIZ.replace("id = \"a\"", "id = \"Bad Id\"")));
        // `params` of a wizard template are checked when the content is loaded, against the
        // generator of its wizard (`a_wizard_template_may_preset_answers_its_generator_takes`)
        assert!(bad(WIZ.replace("format = 1", "format = 7")));
    }
}
