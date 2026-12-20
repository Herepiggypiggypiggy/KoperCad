//! The capability registry: what the running add-ons offer by name, so a generator or a screen
//! asks "is `crane.overhead` available at version 0.2 or newer" instead of naming an add-on.
//!
//! The registry reads three content kinds of add-on API 3: `machine-module` (a machine's
//! interface descriptor), `plc-library` (PLC function blocks) and `site-template`. It reads only
//! the identity header of each file; what the rest of a descriptor means belongs to the crate
//! that reads that kind (the site crate for modules). A file with a bad header is left out and
//! named in [`Capabilities::problems`]; the add-on's other files stay. A switched-off, failed or
//! removed add-on offers nothing, which is the whole "kit not installed" rule: the caller asks the
//! registry and gets no answer.
//!
//! Header, the same shape for the three kinds (table name in brackets):
//!
//! ```toml
//! [module]            # [library] for a plc-library, [template] for a site-template
//! id = "crane.overhead"   # lower-case letters, digits, '-', '_' and '.', 2 to 64 characters
//! version = "0.2.0"       # optional, default 1.0.0
//! name = "Overhead crane"  # optional
//! domain = "crane"         # optional: crane, pump-station, conveyor, packaging, mcc, plc, building, generic
//! ```

use std::collections::BTreeMap;

use crate::manifest::valid_id;
use crate::store::AddonSet;
use crate::version::{Requirement, Version};

/// The kinds the registry lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CapabilityKind {
    MachineModule,
    PlcLibrary,
    SiteTemplate,
}

impl CapabilityKind {
    pub const ALL: [CapabilityKind; 3] = [
        CapabilityKind::MachineModule,
        CapabilityKind::PlcLibrary,
        CapabilityKind::SiteTemplate,
    ];

    /// The `[[contribute]] kind` of this capability.
    pub fn content_kind(self) -> &'static str {
        match self {
            CapabilityKind::MachineModule => "machine-module",
            CapabilityKind::PlcLibrary => "plc-library",
            CapabilityKind::SiteTemplate => "site-template",
        }
    }

    /// The header table of a file of this kind.
    pub fn header_table(self) -> &'static str {
        match self {
            CapabilityKind::MachineModule => "module",
            CapabilityKind::PlcLibrary => "library",
            CapabilityKind::SiteTemplate => "template",
        }
    }
}

/// One thing a running add-on offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub kind: CapabilityKind,
    pub id: String,
    pub version: Version,
    pub name: String,
    /// Empty when the file names none.
    pub domain: String,
    pub addon_id: String,
    pub addon_name: String,
    /// Package path of the file.
    pub file: String,
}

/// Every capability of the running add-ons, in a stable order (kind, id).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub items: Vec<Capability>,
    /// One line per file left out: `<add-on name>: <file>: <why>`.
    pub problems: Vec<String>,
}

fn valid_capability_id(s: &str) -> bool {
    let n = s.chars().count();
    (2..=64).contains(&n)
        && s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
        && !s.ends_with('.')
        && !s.contains("..")
}

/// Reads the identity header of one file; the error is a plain sentence.
pub fn read_header(
    kind: CapabilityKind,
    text: &str,
) -> Result<(String, Version, String, String), String> {
    let value: toml::Table = toml::from_str(text).map_err(|e| format!("not readable: {e}"))?;
    let table = kind.header_table();
    let head = value
        .get(table)
        .and_then(toml::Value::as_table)
        .ok_or_else(|| format!("has no [{table}] table with an id"))?;
    let id = head
        .get("id")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| format!("[{table}] has no id"))?;
    if !valid_capability_id(id) {
        return Err(format!(
            "[{table}] id {id:?} must be 2 to 64 characters: lower-case letters, digits, '-', '_' and '.'"
        ));
    }
    let version = match head.get("version") {
        None => Version::new(1, 0, 0),
        Some(v) => v
            .as_str()
            .and_then(Version::parse)
            .ok_or_else(|| format!("[{table}] version must look like 1.2.3"))?,
    };
    let text_of = |k: &str| {
        head.get(k)
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let name = text_of("name");
    if name.chars().count() > 80 {
        return Err(format!("[{table}] name is longer than 80 characters"));
    }
    let domain = text_of("domain");
    if !domain.is_empty() && !valid_id(&domain, 2, 40) {
        return Err(format!("[{table}] domain {domain:?} is not a plain name"));
    }
    Ok((id.to_owned(), version, name, domain))
}

impl Capabilities {
    /// Reads the three kinds from the running add-ons of `set`.
    pub fn load(set: &AddonSet) -> Capabilities {
        let mut out = Capabilities::default();
        let mut seen: BTreeMap<(CapabilityKind, String), String> = BTreeMap::new();
        for kind in CapabilityKind::ALL {
            for item in set.content(kind.content_kind()).items {
                for f in item.files.iter().filter(|f| f.path == item.main) {
                    match read_header(kind, &f.text) {
                        Err(why) => out
                            .problems
                            .push(format!("{}: {}: {why}", item.addon_name, f.path)),
                        Ok((id, version, name, domain)) => {
                            let key = (kind, id.clone());
                            if let Some(first) = seen.get(&key) {
                                out.problems.push(format!(
                                    "{}: {}: {} {id} is already offered by {first}; the first one is used",
                                    item.addon_name,
                                    f.path,
                                    kind.content_kind()
                                ));
                                continue;
                            }
                            seen.insert(key, item.addon_name.clone());
                            out.items.push(Capability {
                                kind,
                                name: if name.is_empty() { id.clone() } else { name },
                                id,
                                version,
                                domain,
                                addon_id: item.addon_id.clone(),
                                addon_name: item.addon_name.clone(),
                                file: f.path.clone(),
                            });
                        }
                    }
                }
            }
            for note in set.content(kind.content_kind()).notes {
                out.problems.push(note);
            }
        }
        out.items
            .sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
        out
    }

    pub fn get(&self, kind: CapabilityKind, id: &str) -> Option<&Capability> {
        self.items.iter().find(|c| c.kind == kind && c.id == id)
    }

    /// Whether `id` is offered at all.
    pub fn has(&self, kind: CapabilityKind, id: &str) -> bool {
        self.get(kind, id).is_some()
    }

    /// Whether `id` is offered in a version `range` allows (`range` as in `requires_app`).
    /// An unreadable range matches nothing.
    pub fn has_version(&self, kind: CapabilityKind, id: &str, range: &str) -> bool {
        match (self.get(kind, id), Requirement::parse(range)) {
            (Some(c), Some(r)) => r.matches(c.version),
            _ => false,
        }
    }

    /// All of one kind.
    pub fn of_kind(&self, kind: CapabilityKind) -> impl Iterator<Item = &Capability> {
        self.items.iter().filter(move |c| c.kind == kind)
    }

    /// The machine modules of one domain, for example `crane`.
    pub fn modules_in(&self, domain: &str) -> Vec<&Capability> {
        self.of_kind(CapabilityKind::MachineModule)
            .filter(|c| c.domain == domain)
            .collect()
    }

    /// The add-on ids that offer something, sorted: "which kits are present".
    pub fn addon_ids(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.items.iter().map(|c| c.addon_id.as_str()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}
