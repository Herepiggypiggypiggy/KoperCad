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
    #[serde(default)]
    pub requires_addons: Vec<String>,
    pub size: u64,
    pub sha256: String,
    pub url: String,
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
        None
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
