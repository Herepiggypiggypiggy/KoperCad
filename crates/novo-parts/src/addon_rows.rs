//! Part rows an add-on brings (`*.parts.toml`, contribution kind `parts` of add-on API 3).
//!
//! A kit's parts file is plain data in the catalogue's own row format, written as TOML:
//!
//! ```toml
//! format = 1
//!
//! [[part]]
//! manufacturer = "Siemens"
//! order_number = "3RT2026-1BB40"
//! description = "Contactor 11 kW, 24 V DC coil"
//! letter_codes = ["K"]
//! data = { rated_current_a = 25.0, coil_voltage_v = 24.0 }
//! sources = { rated_current_a = "maker_datasheet", coil_voltage_v = "maker_datasheet" }
//! provenance = { source = "authored", licence_note = "Values from the public datasheet" }
//! ```
//!
//! The reader is stricter than the catalogue importer on one point: **every technical value
//! carries its source** (`maker_datasheet`, `typed` or `estimated`; an unknown source is not
//! accepted) and every row names its provenance, so a kit can never bring a number whose origin
//! the user cannot see. The rows join the catalogue between the starter parts and the user's own
//! file ([`set_addon_parts`], read by `Catalog::load_default` and [`Catalog::with_addon_rows`]),
//! so the user's own edits still win and a removed add-on leaves no row behind.

use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;

use crate::catalog::{Catalog, CatalogPart};
use crate::pins::CONNECTION_SOURCE_KEY;
use crate::schema::DataSource;

/// The newest `format` this reader understands.
pub const PARTS_FILE_FORMAT: u32 = 1;
/// Most rows in one file (a maker catalogue is imported with the importer, not shipped in a kit).
pub const MAX_ROWS: usize = 20_000;
/// Largest file the reader looks at, in bytes.
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartsFile {
    format: u32,
    #[serde(default, rename = "part")]
    parts: Vec<CatalogPart>,
}

/// Why a parts file was not accepted. Names the row (1-based) when one row is the problem.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PartsFileError {
    #[error("the parts file is too large ({0} bytes)")]
    TooLarge(usize),
    #[error("the parts file cannot be read: {0}")]
    Format(String),
    #[error("the parts file is format {0}; this program reads format {PARTS_FILE_FORMAT}")]
    FormatVersion(u32),
    #[error("the parts file has {0} rows; the most is {MAX_ROWS}")]
    TooMany(usize),
    #[error("row {row} ({part}): {why}")]
    Row {
        row: usize,
        part: String,
        why: String,
    },
}

/// Reads one `*.parts.toml`. All rows are checked; the first problem names the row.
pub fn parse_parts_file(text: &str) -> Result<Vec<CatalogPart>, PartsFileError> {
    if text.len() > MAX_FILE_BYTES {
        return Err(PartsFileError::TooLarge(text.len()));
    }
    let file: PartsFile =
        toml::from_str(text).map_err(|e| PartsFileError::Format(e.message().to_owned()))?;
    if file.format == 0 || file.format > PARTS_FILE_FORMAT {
        return Err(PartsFileError::FormatVersion(file.format));
    }
    if file.parts.len() > MAX_ROWS {
        return Err(PartsFileError::TooMany(file.parts.len()));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(file.parts.len());
    for (i, mut part) in file.parts.into_iter().enumerate() {
        part.tidy();
        let label = format!("{} {}", part.manufacturer, part.order_number);
        let row = |why: String| PartsFileError::Row {
            row: i + 1,
            part: label.trim().to_owned(),
            why,
        };
        part.check().map_err(row)?;
        if !seen.insert(part.key()) {
            return Err(row("the same maker and order number appears twice".into()));
        }
        match &part.provenance {
            Some(p) if !p.source.trim().is_empty() => {}
            _ => return Err(row("the row names no provenance (source)".into())),
        }
        for key in part.data.keys() {
            if part.source_of(key) == DataSource::Unknown {
                return Err(row(format!(
                    "the value {key} has no source (maker_datasheet, typed or estimated)"
                )));
            }
        }
        if part.dimensions.is_none() && part.dimensions_source != DataSource::Unknown {
            return Err(row("dimensions_source is given, but no dimensions".into()));
        }
        // The connection data of the terminals has one source mark of its own.
        let terminals = !part.terminals.is_empty();
        if let Some(stray) = part.sources.keys().find(|k| {
            !(part.data.contains_key(*k) || terminals && k.as_str() == CONNECTION_SOURCE_KEY)
        }) {
            return Err(row(format!(
                "a source is given for {stray}, which has no value"
            )));
        }
        out.push(part);
    }
    Ok(out)
}

static ADDON_PARTS: RwLock<Vec<CatalogPart>> = RwLock::new(Vec::new());
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Differs after every [`set_addon_parts`].
pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Replaces the rows add-ons bring. The app calls this whenever the add-on set changes, with
/// the rows of the running add-ons only.
pub fn set_addon_parts(rows: Vec<CatalogPart>) {
    if let Ok(mut held) = ADDON_PARTS.write() {
        *held = rows;
        GENERATION.fetch_add(1, Ordering::Release);
    }
}

/// The rows add-ons bring right now.
pub fn addon_parts() -> Vec<CatalogPart> {
    ADDON_PARTS.read().map(|p| p.clone()).unwrap_or_default()
}

impl Catalog {
    /// Adds the rows add-ons bring. A part the catalogue already has is kept as it is, so the
    /// starter parts and the user's own edits win over a kit.
    pub fn with_addon_rows(mut self) -> Catalog {
        for part in addon_parts() {
            if self.get(&part.key()).is_none() {
                self.upsert(part);
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
format = 1

[[part]]
manufacturer = "Acme"
order_number = "HC-25"
description = "Hoist contactor"
letter_codes = ["K"]
data = { rated_current_a = 25.0, poles = 3 }
sources = { rated_current_a = "maker_datasheet", poles = "typed" }
dimensions = { width_mm = 45, height_mm = 80, depth_mm = 90 }
provenance = { source = "authored", licence_note = "test" }
"#;

    #[test]
    fn a_size_says_where_it_came_from_and_no_mark_is_unknown() {
        let rows = parse_parts_file(GOOD).unwrap();
        assert_eq!(rows[0].dimensions_source, DataSource::Unknown);
        let marked = GOOD.replace(
            "provenance =",
            "dimensions_source = \"estimated\"\nprovenance =",
        );
        let rows = parse_parts_file(&marked).unwrap();
        assert_eq!(rows[0].dimensions_source, DataSource::Estimated);
        let no_size = marked.replace(
            "dimensions = { width_mm = 45, height_mm = 80, depth_mm = 90 }\n",
            "",
        );
        assert!(parse_parts_file(&no_size).is_err());
    }

    #[test]
    fn terminals_may_say_where_their_connection_data_came_from() {
        let text = GOOD.replace(
            r#"poles = "typed" }"#,
            r#"poles = "typed", connection_data = "maker_datasheet" }"#,
        );
        assert!(
            parse_parts_file(&text).is_err(),
            "no terminals, so nothing to mark"
        );
        let text = format!("{text}[[part.terminals]]\nname = \"1\"\nwire_mm2 = [0.14, 4.0]\n");
        assert!(parse_parts_file(&text).is_ok());
    }

    #[test]
    fn a_good_file_reads() {
        let rows = parse_parts_file(GOOD).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].order_number, "HC-25");
        assert_eq!(
            rows[0].source_of("rated_current_a"),
            DataSource::MakerDatasheet
        );
        assert_eq!(rows[0].dimensions.unwrap().width_mm, 45.0);
    }

    #[test]
    fn a_value_without_a_source_is_refused() {
        let text = GOOD.replace(r#", poles = "typed""#, "");
        let why = parse_parts_file(&text).unwrap_err().to_string();
        assert!(why.contains("row 1") && why.contains("poles"), "{why}");
        let text = GOOD.replace(r#""typed""#, r#""somewhere""#);
        // an unknown word reads as unknown, which is refused too
        assert!(parse_parts_file(&text).is_err());
    }

    #[test]
    fn provenance_is_required() {
        let text = GOOD.replace(
            r#"provenance = { source = "authored", licence_note = "test" }"#,
            "",
        );
        assert!(
            parse_parts_file(&text)
                .unwrap_err()
                .to_string()
                .contains("provenance")
        );
    }

    #[test]
    fn duplicates_unknown_fields_and_bad_formats_are_refused() {
        let twice = format!("{GOOD}{}", GOOD.replace("format = 1", ""));
        assert!(
            parse_parts_file(&twice)
                .unwrap_err()
                .to_string()
                .contains("twice")
        );
        let stray = GOOD.replace("poles = 3", "poles = 3, nonsense = 1");
        assert!(
            parse_parts_file(&stray)
                .unwrap_err()
                .to_string()
                .contains("nonsense"),
            "an extra data key still needs a source"
        );
        assert!(parse_parts_file("format = 2").is_err());
        assert!(parse_parts_file("format = 1\nsurprise = 1").is_err());
        assert!(parse_parts_file("not toml [").is_err());
        let orphan = GOOD.replace(r#"sources = {"#, r#"sources = { ghost = "typed","#);
        assert!(
            parse_parts_file(&orphan)
                .unwrap_err()
                .to_string()
                .contains("ghost")
        );
    }

    #[test]
    fn kit_rows_join_below_the_starter_and_user_parts() {
        let rows = parse_parts_file(GOOD).unwrap();
        set_addon_parts(rows);
        let cat = Catalog::new().with_addon_rows();
        assert!(cat.find("Acme", "HC-25").is_some());
        // A row already there is kept.
        let mut own = Catalog::new();
        own.upsert(CatalogPart {
            manufacturer: "Acme".into(),
            order_number: "HC-25".into(),
            description: "mine".into(),
            ..CatalogPart::default()
        });
        let merged = own.with_addon_rows();
        assert_eq!(merged.find("Acme", "HC-25").unwrap().description, "mine");
        set_addon_parts(Vec::new());
        assert!(Catalog::new().with_addon_rows().is_empty());
    }
}
