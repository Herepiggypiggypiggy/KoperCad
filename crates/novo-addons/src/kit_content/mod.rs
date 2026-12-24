//! What running add-ons contribute as content (add-on API 3): templates, wizards and parts files.
//! (Examples and cogs libraries are read by their own modules.)
//!
//! [`Content::load`] reads the files of the running add-ons, checks each one and keeps what
//! passed. A file that fails the check is left out and the reason goes to
//! [`Content::problems`] (the add-on's Details), so one bad file never hides the add-on's
//! other rows. Everything is pure: no window, no project.

pub mod crane_answers;
pub mod files;
pub mod flow;
pub mod generators;
pub mod template;
pub mod wizard;

use crate::store::AddonSet;
use generators::GENERATORS;
pub use template::Template;
pub use wizard::Wizard;

/// A template of one add-on.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateEntry {
    pub addon_id: String,
    pub addon_name: String,
    pub template: Template,
}

impl TemplateEntry {
    /// `addon.<add-on id>.template.<id>`: the id the palette and the screens use.
    pub fn full_id(&self) -> String {
        format!("addon.{}.template.{}", self.addon_id, self.template.id)
    }
}

/// A wizard of one add-on.
#[derive(Debug, Clone, PartialEq)]
pub struct WizardEntry {
    pub addon_id: String,
    pub addon_name: String,
    pub wizard: Wizard,
}

/// A standard profile an add-on carries (`*.standard.toml`), for the wizard's profile pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEntry {
    pub addon_id: String,
    pub addon_name: String,
    pub file: String,
    /// `[profile] id`.
    pub id: String,
    /// `[profile] name` when given, else the id.
    pub label: String,
    /// The file's text, for the crane generator.
    pub text: String,
}

/// The text of one data file of the crane generator (module set, rule set or symbol map).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitText {
    pub addon_id: String,
    /// `module-set`, `rule-set` or `symbol-map`.
    pub kind: String,
    pub file: String,
    pub text: String,
}

/// The text of one parts file, for `novo-parts` to read (this crate does not depend on it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartsText {
    pub addon_id: String,
    pub addon_name: String,
    pub file: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub templates: Vec<TemplateEntry>,
    pub wizards: Vec<WizardEntry>,
    pub parts: Vec<PartsText>,
    pub profiles: Vec<ProfileEntry>,
    /// Module sets, rule sets and symbol maps, in the order the add-ons list them.
    pub kit: Vec<KitText>,
    /// One line per file that was left out: `<add-on name>: <file>: <why>`.
    pub problems: Vec<String>,
}

impl Content {
    /// The crane generator's data files of one kind, in order.
    pub fn kit_texts(&self, kind: &str) -> Vec<&str> {
        self.kit
            .iter()
            .filter(|k| k.kind == kind)
            .map(|k| k.text.as_str())
            .collect()
    }

    /// Reads the template, wizard and parts files of the running add-ons.
    pub fn load(set: &AddonSet) -> Content {
        let mut out = Content::default();
        for e in set.enabled() {
            let Some(m) = &e.manifest else { continue };
            let name = m.addon.name.clone();
            for c in &m.contributions {
                let kind = c.kind.as_str();
                if !matches!(
                    kind,
                    "template"
                        | "wizard"
                        | "parts"
                        | "standard-profile"
                        | "module-set"
                        | "rule-set"
                        | "symbol-map"
                        | "plc-family"
                ) {
                    continue;
                }
                let read = set
                    .read_file(&e.id, &c.file)
                    .map_err(|err| err.to_string())
                    .and_then(|b| {
                        String::from_utf8(b).map_err(|_| "not valid UTF-8 text".to_owned())
                    });
                let text = match read {
                    Ok(t) => t,
                    Err(why) => {
                        out.problems.push(format!("{name}: {}: {why}", c.file));
                        continue;
                    }
                };
                match kind {
                    "template" => match Template::parse(&text, GENERATORS) {
                        Ok(template) => out.templates.push(TemplateEntry {
                            addon_id: e.id.clone(),
                            addon_name: name.clone(),
                            template,
                        }),
                        Err(why) => out.problems.push(format!("{name}: {}: {why}", c.file)),
                    },
                    "wizard" => match Wizard::parse(&text, GENERATORS) {
                        Ok(wizard) => out.wizards.push(WizardEntry {
                            addon_id: e.id.clone(),
                            addon_name: name.clone(),
                            wizard,
                        }),
                        Err(why) => out.problems.push(format!("{name}: {}: {why}", c.file)),
                    },
                    "standard-profile" => match profile_entry(&text) {
                        Ok((id, label)) => out.profiles.push(ProfileEntry {
                            addon_id: e.id.clone(),
                            addon_name: name.clone(),
                            file: c.file.clone(),
                            id,
                            label,
                            text: text.clone(),
                        }),
                        Err(why) => out.problems.push(format!("{name}: {}: {why}", c.file)),
                    },
                    "module-set" | "rule-set" | "symbol-map" | "plc-family" => {
                        out.kit.push(KitText {
                            addon_id: e.id.clone(),
                            kind: kind.to_owned(),
                            file: c.file.clone(),
                            text,
                        })
                    }
                    _ => out.parts.push(PartsText {
                        addon_id: e.id.clone(),
                        addon_name: name.clone(),
                        file: c.file.clone(),
                        text,
                    }),
                }
            }
        }
        out.tidy();
        out
    }

    /// Drops repeated ids (the first stays) and templates that open a wizard their add-on lacks.
    fn tidy(&mut self) {
        let mut notes = Vec::new();
        let mut seen = std::collections::HashSet::new();
        self.templates.retain(|t| {
            let fresh = seen.insert(t.full_id());
            if !fresh {
                notes.push(format!(
                    "{}: template {} appears twice; the first one is used",
                    t.addon_name, t.template.id
                ));
            }
            fresh
        });
        let mut seen = std::collections::HashSet::new();
        self.wizards.retain(|w| {
            let fresh = seen.insert((w.addon_id.clone(), w.wizard.id.clone()));
            if !fresh {
                notes.push(format!(
                    "{}: wizard {} appears twice; the first one is used",
                    w.addon_name, w.wizard.id
                ));
            }
            fresh
        });
        let wizards = &self.wizards;
        self.templates.retain(|t| {
            let ok = t.template.wizard.as_ref().is_none_or(|w| {
                wizards
                    .iter()
                    .any(|x| x.addon_id == t.addon_id && x.wizard.id == *w)
            });
            if !ok {
                notes.push(format!(
                    "{}: template {} opens a wizard this add-on does not have",
                    t.addon_name, t.template.id
                ));
            }
            ok
        });
        // the starting answers of a wizard template must be ones its generator takes
        self.templates.retain(|t| {
            let Some(id) = &t.template.wizard else {
                return true;
            };
            let spec = wizards
                .iter()
                .find(|x| x.addon_id == t.addon_id && x.wizard.id == *id)
                .and_then(|x| GENERATORS.iter().find(|g| g.id == x.wizard.generator));
            let Some(spec) = spec else {
                return true;
            };
            template::check_params(spec, &t.template.params)
                .map_err(|why| {
                    notes.push(format!(
                        "{}: template {}: {why}",
                        t.addon_name, t.template.id
                    ));
                })
                .is_ok()
        });
        self.problems.extend(notes);
    }

    pub fn wizard(&self, addon_id: &str, id: &str) -> Option<&WizardEntry> {
        self.wizards
            .iter()
            .find(|w| w.addon_id == addon_id && w.wizard.id == id)
    }

    pub fn template(&self, full_id: &str) -> Option<&TemplateEntry> {
        self.templates.iter().find(|t| t.full_id() == full_id)
    }
}

/// The id and the label of a standard profile file: `[profile] id` (a short lowercase word) and
/// the optional `[profile] name`. The profile's content is read by the generator, not here.
fn profile_entry(text: &str) -> Result<(String, String), String> {
    if text.len() > 512 * 1024 {
        return Err("the profile file is too large".into());
    }
    let doc: toml::Table = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    let head = doc
        .get("profile")
        .and_then(toml::Value::as_table)
        .ok_or("there is no [profile] table")?;
    let id = head
        .get("id")
        .and_then(toml::Value::as_str)
        .filter(|id| {
            !id.is_empty()
                && id.len() <= 40
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        })
        .ok_or("[profile] id is missing or not a short lowercase word")?;
    let label = head
        .get("name")
        .and_then(toml::Value::as_str)
        .filter(|n| {
            !n.trim().is_empty() && n.chars().count() <= 60 && !n.chars().any(char::is_control)
        })
        .unwrap_or(id);
    Ok((id.to_owned(), label.to_owned()))
}

#[cfg(test)]
mod profile_tests {
    use super::profile_entry;

    #[test]
    fn a_profile_names_itself() {
        assert_eq!(
            profile_entry("[profile]\nid = \"basic\"\nname = \"Basic profile\"").unwrap(),
            ("basic".into(), "Basic profile".into())
        );
        assert_eq!(
            profile_entry("[profile]\nid = \"basic\"").unwrap().1,
            "basic",
            "the id when there is no name"
        );
    }

    #[test]
    fn a_profile_without_a_good_id_is_refused() {
        for bad in [
            "x = 1",
            "[profile]\nname = \"No id\"",
            "[profile]\nid = \"Has Space\"",
            "[profile\nid = 1",
        ] {
            assert!(profile_entry(bad).is_err(), "{bad}");
        }
    }
}
