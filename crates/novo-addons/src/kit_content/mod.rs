//! What running add-ons contribute as content (add-on API 3): templates, wizards and parts files.
//! (Examples and cogs libraries are read by their own modules.)
//!
//! [`Content::load`] reads the files of the running add-ons, checks each one and keeps what
//! passed. A file that fails the check is left out and the reason goes to
//! [`Content::problems`] (the add-on's Details), so one bad file never hides the add-on's
//! other rows. Everything is pure: no window, no project.

pub mod files;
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
    /// One line per file that was left out: `<add-on name>: <file>: <why>`.
    pub problems: Vec<String>,
}

impl Content {
    /// Reads the template, wizard and parts files of the running add-ons.
    pub fn load(set: &AddonSet) -> Content {
        let mut out = Content::default();
        for e in set.enabled() {
            let Some(m) = &e.manifest else { continue };
            let name = m.addon.name.clone();
            for c in &m.contributions {
                let kind = c.kind.as_str();
                if !matches!(kind, "template" | "wizard" | "parts") {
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
