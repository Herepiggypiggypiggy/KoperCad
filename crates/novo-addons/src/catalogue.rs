//! The add-on catalogue: `index.json` of the public `kopercad-addons` repository.
//!
//! Pure: this module reads an index and checks downloaded bytes. Fetching is done by the app, only
//! when the person presses Refresh or Install. Nothing here trusts the network: a package from the
//! catalogue is checked against the index (size, SHA-256) and then goes through the same install
//! prompt, signature and trust checks as a file the person picked.
//!
//! ```json
//! { "format": 1, "updated": "2026-12-10",
//!   "addons": [ { "id": "controllers", "name": "Controllers", "version": "0.2.0",
//!                 "publisher": "KoperVonk", "description": "...",
//!                 "requires_app": ">=0.1.0", "api_version": 2,
//!                 "requires_addons": [],
//!                 "requires": [ { "id": "plc-kit", "version": ">=0.2" } ],
//!                 "recommends": [ { "id": "crane-kit" } ],
//!                 "size": 123456, "sha256": "<64 hex>",
//!                 "url": "https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/controllers-0.2.0/controllers-0.2.0.kcaddon" } ] }
//! ```
//! Several versions of one id may be listed; [`Catalogue::offers`] picks the newest one this
//! program can run.

use serde::Deserialize;

use crate::manifest::{API_VERSION, valid_id};
use crate::trust::sha256_hex;
use crate::version::{Requirement, Version};

/// The address of the index the program reads when the person presses Refresh.
pub const INDEX_URL: &str =
    "https://raw.githubusercontent.com/Herepiggypiggypiggy/kopercad-addons/main/index.json";
/// Only packages from these places are downloaded (https only).
pub const ALLOWED_PREFIXES: &[&str] = &[
    "https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/",
    "https://raw.githubusercontent.com/Herepiggypiggypiggy/kopercad-addons/",
];
pub const MAX_INDEX_BYTES: usize = 1024 * 1024;
const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub requires_app: String,
    #[serde(default = "one")]
    pub api_version: u32,
    /// Older spelling of `requires`: ids only, any version.
    #[serde(default)]
    pub requires_addons: Vec<String>,
    /// Add-ons that must be installed and running first (the manifest's `[dependencies]`).
    #[serde(default)]
    pub requires: Vec<Companion>,
    /// Add-ons it works better with; offered, never forced.
    #[serde(default)]
    pub recommends: Vec<Companion>,
    pub size: u64,
    pub sha256: String,
    pub url: String,
}

/// A companion add-on named by a catalogue row.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Companion {
    pub id: String,
    #[serde(default = "any")]
    pub version: String,
}

fn any() -> String {
    "*".to_owned()
}

fn is_hex_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalogue {
    pub updated: String,
    pub entries: Vec<Entry>,
    /// Rows that were left out, each with the reason, for the details line.
    pub skipped: Vec<String>,
}

#[derive(Deserialize)]
struct Raw {
    format: u32,
    #[serde(default)]
    updated: String,
    addons: Vec<serde_json::Value>,
}

impl Catalogue {
    /// Reads an index. A row that breaks a rule is skipped and named; the others stay usable.
    pub fn parse(text: &str) -> Result<Catalogue, String> {
        if text.len() > MAX_INDEX_BYTES {
            return Err("the catalogue is too large to be real".into());
        }
        let raw: Raw = serde_json::from_str(text)
            .map_err(|e| format!("the catalogue could not be read: {e}"))?;
        if raw.format != FORMAT {
            return Err(format!(
                "the catalogue uses format {}, this program reads format {FORMAT}; update KoperCAD",
                raw.format
            ));
        }
        let mut out = Catalogue {
            updated: raw.updated,
            ..Catalogue::default()
        };
        for value in raw.addons {
            match serde_json::from_value::<Entry>(value.clone()) {
                Err(e) => out.skipped.push(format!("a row: {e}")),
                Ok(entry) => match entry.problem() {
                    Some(p) => out.skipped.push(format!("{}: {p}", entry.id)),
                    None => out.entries.push(entry),
                },
            }
        }
        Ok(out)
    }

    /// For each id the newest version this program can run, sorted by name. `installed` is the
    /// add-on ids already on the machine; a row says what it still needs.
    pub fn offers(&self, app: Version) -> Vec<&Entry> {
        let mut best: Vec<(&Entry, Version)> = Vec::new();
        for e in &self.entries {
            let Some(v) = Version::parse(&e.version) else {
                continue;
            };
            if !e.runs_on(app) {
                continue;
            }
            match best.iter_mut().find(|(b, _)| b.id == e.id) {
                Some(slot) if v > slot.1 => *slot = (e, v),
                Some(_) => {}
                None => best.push((e, v)),
            }
        }
        let mut out: Vec<&Entry> = best.into_iter().map(|(e, _)| e).collect();
        out.sort_by_key(|e| e.name.to_lowercase());
        out
    }
}

/// Why a row is in an [`InstallPlan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The person ticked it.
    Selected,
    /// Another add-on in the plan requires it.
    RequiredBy(String),
}

/// One install in a plan: an add-on and the version to fetch (an update when one is installed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step<'a> {
    pub entry: &'a Entry,
    pub why: Why,
    /// The installed version this replaces, if any.
    pub update_from: Option<Version>,
}

/// The ordered separate installs behind "Install selected". Requirements come before what needs
/// them. Every step is its own package with its own install prompt and signature check; a plan is
/// a list, never a bundle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstallPlan<'a> {
    pub steps: Vec<Step<'a>>,
    /// Requirements the catalogue cannot meet for this program; the add-on needing them is not
    /// in `steps`.
    pub blocked: Vec<String>,
}

impl Catalogue {
    /// The recommended companions of `id` that are not running yet and that the catalogue offers.
    pub fn recommended_for(
        &self,
        id: &str,
        app: Version,
        running: &std::collections::BTreeMap<String, Version>,
    ) -> Vec<&Entry> {
        let offers = self.offers(app);
        let Some(row) = offers.iter().find(|e| e.id == id) else {
            return Vec::new();
        };
        row.recommends
            .iter()
            .filter(|c| {
                let want = Requirement::parse(&c.version);
                !running
                    .get(&c.id)
                    .is_some_and(|v| want.as_ref().is_some_and(|r| r.matches(*v)))
            })
            .filter_map(|c| offers.iter().find(|e| e.id == c.id).copied())
            .collect()
    }

    /// What installing the `selected` ids needs: their requirements first (transitively), each
    /// once, skipping what already runs in range. `running` is installed and running add-ons by
    /// id. A requirement the catalogue cannot meet blocks the add-on that needs it and says why.
    pub fn install_plan<'a>(
        &'a self,
        selected: &[&str],
        app: Version,
        running: &std::collections::BTreeMap<String, Version>,
    ) -> InstallPlan<'a> {
        let offers = self.offers(app);
        let mut plan = InstallPlan::default();
        let mut visiting: Vec<String> = Vec::new();
        for id in selected {
            if running.contains_key(*id) && !plan.steps.iter().any(|s| s.entry.id == *id) {
                // Already running: nothing to install unless an update is wanted elsewhere.
                continue;
            }
            self.add_step(
                id,
                Why::Selected,
                &offers,
                running,
                &mut visiting,
                &mut plan,
            );
        }
        plan
    }

    fn add_step<'a>(
        &self,
        id: &str,
        why: Why,
        offers: &[&'a Entry],
        running: &std::collections::BTreeMap<String, Version>,
        visiting: &mut Vec<String>,
        plan: &mut InstallPlan<'a>,
    ) -> bool {
        if plan.steps.iter().any(|s| s.entry.id == id) {
            return true;
        }
        if visiting.iter().any(|v| v == id) {
            // A cycle of requirements: both end up in the plan; order inside it does not matter.
            return true;
        }
        let Some(entry) = offers.iter().find(|e| e.id == id).copied() else {
            plan.blocked.push(format!(
                "{id} is not in the catalogue for this version of KoperCAD"
            ));
            return false;
        };
        visiting.push(id.to_owned());
        let mut ok = true;
        for c in entry.all_requires() {
            let want = Requirement::parse(&c.version);
            let fine = running
                .get(&c.id)
                .is_some_and(|v| want.as_ref().is_some_and(|r| r.matches(*v)));
            if fine {
                continue;
            }
            let offered_ok = offers.iter().find(|e| e.id == c.id).is_some_and(|e| {
                Version::parse(&e.version)
                    .zip(want.as_ref())
                    .is_some_and(|(v, r)| r.matches(v))
            });
            if !offered_ok {
                plan.blocked.push(format!(
                    "{} needs {} {}, which the catalogue does not offer for this KoperCAD",
                    entry.name, c.id, c.version
                ));
                ok = false;
                continue;
            }
            if !self.add_step(
                &c.id,
                Why::RequiredBy(entry.name.clone()),
                offers,
                running,
                visiting,
                plan,
            ) {
                ok = false;
            }
        }
        visiting.pop();
        if ok && !plan.steps.iter().any(|s| s.entry.id == id) {
            plan.steps.push(Step {
                entry,
                why,
                update_from: running.get(id).copied(),
            });
        }
        ok
    }
}

impl Entry {
    fn problem(&self) -> Option<String> {
        if !valid_id(&self.id, 2, 48) {
            return Some("not a valid add-on id".into());
        }
        if Version::parse(&self.version).is_none() {
            return Some(format!("version {:?} is not a version", self.version));
        }
        if !self.requires_app.is_empty() && Requirement::parse(&self.requires_app).is_none() {
            return Some("requires_app is not readable".into());
        }
        if !is_hex_sha256(&self.sha256) {
            return Some("sha256 is not 64 hex digits".into());
        }
        if self.size == 0 || self.size > crate::package::Limits::DEFAULT.max_package_bytes {
            return Some("size is out of range".into());
        }
        if !self.url_allowed() {
            return Some("download address is not on the catalogue's release page".into());
        }
        if self.requires_addons.iter().any(|d| !valid_id(d, 2, 48)) {
            return Some("requires_addons holds a bad id".into());
        }
        for c in self.requires.iter().chain(&self.recommends) {
            if !valid_id(&c.id, 2, 48) || c.id == self.id {
                return Some(format!(
                    "companion {:?} is not a valid other add-on id",
                    c.id
                ));
            }
            if Requirement::parse(&c.version).is_none() {
                return Some(format!(
                    "companion {} has an unreadable version range",
                    c.id
                ));
            }
        }
        None
    }

    /// Hard requirements, the old `requires_addons` ids included (any version).
    pub fn all_requires(&self) -> Vec<Companion> {
        let mut out: Vec<Companion> = self.requires.clone();
        for id in &self.requires_addons {
            if !out.iter().any(|c| &c.id == id) {
                out.push(Companion {
                    id: id.clone(),
                    version: any(),
                });
            }
        }
        out
    }

    pub fn url_allowed(&self) -> bool {
        !self.url.contains("..")
            && self.url.ends_with(".kcaddon")
            && ALLOWED_PREFIXES.iter().any(|p| self.url.starts_with(p))
    }

    /// Whether this program (version and add-on API) can run the add-on.
    pub fn runs_on(&self, app: Version) -> bool {
        let app_ok = self.requires_app.is_empty()
            || Requirement::parse(&self.requires_app).is_some_and(|r| r.matches(app));
        app_ok && (1..=API_VERSION).contains(&self.api_version)
    }

    /// Checks downloaded bytes against the row. The install prompt still follows.
    pub fn check_download(&self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() as u64 != self.size {
            return Err(format!(
                "the download is {} bytes, the catalogue says {}; nothing was installed",
                bytes.len(),
                self.size
            ));
        }
        if !sha256_hex(bytes).eq_ignore_ascii_case(&self.sha256) {
            return Err(
                "the download does not match the catalogue's checksum; nothing was installed"
                    .into(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, ver: &str, bytes: &[u8]) -> String {
        format!(
            r#"{{"id":"{id}","name":"{id}","version":"{ver}","requires_app":">=0.1.0","api_version":2,
            "size":{},"sha256":"{}","url":"{}controllers-{ver}/{id}-{ver}.kcaddon"}}"#,
            bytes.len(),
            sha256_hex(bytes),
            ALLOWED_PREFIXES[0]
        )
    }

    #[test]
    fn newest_runnable_version_wins_and_bad_rows_are_named() {
        let b = b"pkg";
        let text = format!(
            r#"{{"format":1,"addons":[{},{},{{"id":"X","name":"bad"}},
            {{"id":"evil","name":"e","version":"1.0.0","size":3,"sha256":"{}","url":"https://example.com/e.kcaddon"}}]}}"#,
            row("controllers", "0.1.0", b),
            row("controllers", "0.2.0", b),
            sha256_hex(b)
        );
        let c = Catalogue::parse(&text).unwrap();
        assert_eq!(c.skipped.len(), 2, "{:?}", c.skipped);
        let offers = c.offers(Version::parse("0.1.0").unwrap());
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].version, "0.2.0");
    }

    #[test]
    fn download_must_match_size_and_checksum() {
        let c = Catalogue::parse(&format!(
            r#"{{"format":1,"addons":[{}]}}"#,
            row("controllers", "0.2.0", b"abc")
        ))
        .unwrap();
        let e = &c.entries[0];
        assert!(e.check_download(b"abc").is_ok());
        assert!(e.check_download(b"abd").is_err());
        assert!(e.check_download(b"abcd").is_err());
    }

    #[test]
    fn too_new_format_and_html_are_refused() {
        assert!(
            Catalogue::parse(r#"{"format":2,"addons":[]}"#)
                .unwrap_err()
                .contains("update")
        );
        assert!(Catalogue::parse("<html>").is_err());
    }
}
