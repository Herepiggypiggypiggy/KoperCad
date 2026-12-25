//! PLC family profiles (`*.family.toml`, add-on content kind `plc-family`): what differs from
//! one controller family to the next, as data. Pure: nothing here touches a project.
//!
//! ```toml
//! format = 1
//!
//! [family]
//! id = "siemens-s7-1500"
//! name = "Siemens S7-1500 and ET 200SP"
//! maker = "Siemens"
//! address_style = "siemens"      # iec, siemens, rockwell or plain
//! tag_format = "tia"             # csv, plcopen, tia or studio5000 (a tag file the program writes)
//! bus = "profinet"
//!
//! [limits]                       # every limit is optional; a stated one needs a source below
//! max_modules_per_rack = 32
//! coupler_max_modules = 64
//! backplane_current_a = 1.0
//!
//! [sources]
//! max_modules_per_rack = "Siemens S7-1500 system manual, edition 12/2023, page 40"
//! ```
//!
//! A limit nobody read from a maker document stays out of the file (the planning code then says
//! "no maker limit read") or is marked `estimate`: `sources.<limit> = "estimate: <reason>"`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::address::AddressStyle;

/// The newest `format` this reader understands.
pub const FAMILY_FORMAT: u32 = 1;
/// Largest file read, in bytes.
pub const MAX_FILE_BYTES: usize = 64 * 1024;

/// The tag files the program can write.
pub const TAG_FORMATS: [&str; 4] = ["csv", "plcopen", "tia", "studio5000"];
/// The buses a profile may name.
pub const BUSES: [&str; 8] = [
    "profinet",
    "ethercat",
    "ethernet-ip",
    "modbus-tcp",
    "profibus",
    "can-open",
    "io-link",
    "none",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    family: Head,
    #[serde(default)]
    limits: Limits,
    #[serde(default)]
    sources: BTreeMap<String, String>,
    #[serde(default)]
    station: Option<StationModules>,
}

/// The maker modules the I/O wizard builds a station of this family from, by order number. The
/// part data (channels, losses, draw, size) comes from the add-on's parts rows.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StationModules {
    pub cpu: String,
    /// The interface module of a remote I/O node; left out where the library has none.
    #[serde(default)]
    pub coupler: Option<String>,
    /// Signal modules the CPU rack takes, the CPU not counted.
    /// Left out where the maker states no count: the internal bus current then limits the rack.
    #[serde(default)]
    pub rack_cards_max: Option<u32>,
    /// Signal modules one interface module serves; left out like `rack_cards_max`.
    #[serde(default)]
    pub remote_cards_max: Option<u32>,
    /// Modules of the CPU rack.
    pub cards: Vec<String>,
    /// Modules behind the interface module.
    #[serde(default)]
    pub remote_cards: Vec<String>,
    /// Where the two card limits come from.
    pub source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Head {
    id: String,
    name: String,
    maker: String,
    address_style: String,
    tag_format: String,
    bus: String,
}

/// The numeric limits a family can state. `None` means "no maker value read".
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// Modules a central rack takes, CPU included.
    pub max_modules_per_rack: Option<u32>,
    /// Modules one remote I/O coupler serves.
    pub coupler_max_modules: Option<u32>,
    /// Current the backplane of the CPU or coupler can give its modules, A.
    pub backplane_current_a: Option<f64>,
    /// Devices one bus line of the controller takes.
    pub max_bus_nodes: Option<u32>,
}

impl Limits {
    fn stated(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.max_modules_per_rack.is_some() {
            v.push("max_modules_per_rack");
        }
        if self.coupler_max_modules.is_some() {
            v.push("coupler_max_modules");
        }
        if self.backplane_current_a.is_some() {
            v.push("backplane_current_a");
        }
        if self.max_bus_nodes.is_some() {
            v.push("max_bus_nodes");
        }
        v
    }
}

/// A family profile that passed [`parse_family`].
#[derive(Debug, Clone, PartialEq)]
pub struct FamilyProfile {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub address_style: AddressStyle,
    /// One of [`TAG_FORMATS`].
    pub tag_format: String,
    /// One of [`BUSES`].
    pub bus: String,
    pub limits: Limits,
    /// Where each stated limit comes from.
    pub sources: BTreeMap<String, String>,
    pub station: Option<StationModules>,
}

impl FamilyProfile {
    /// Whether a limit's source says it is an estimate and not a maker value.
    pub fn is_estimate(&self, limit: &str) -> bool {
        self.sources
            .get(limit)
            .is_some_and(|s| s.trim_start().to_lowercase().starts_with("estimate"))
    }
}

/// Why a profile was refused, in plain words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FamilyError {
    #[error("the family file is too large ({0} bytes)")]
    TooLarge(usize),
    #[error("the family file cannot be read: {0}")]
    Format(String),
    #[error("the family file is format {0}; this program reads format {FAMILY_FORMAT}")]
    FormatVersion(u32),
    #[error("{0}")]
    Invalid(String),
}

fn valid_id(s: &str) -> bool {
    let n = s.chars().count();
    (2..=64).contains(&n)
        && s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Reads and checks one profile.
pub fn parse_family(text: &str) -> Result<FamilyProfile, FamilyError> {
    if text.len() > MAX_FILE_BYTES {
        return Err(FamilyError::TooLarge(text.len()));
    }
    let file: File = toml::from_str(text).map_err(|e| FamilyError::Format(e.message().into()))?;
    if file.format != FAMILY_FORMAT {
        return Err(FamilyError::FormatVersion(file.format));
    }
    let h = file.family;
    let bad = |why: String| Err(FamilyError::Invalid(why));
    if !valid_id(&h.id) {
        return bad(format!(
            "the family id {:?} must be lower-case letters, digits and '-', starting with a letter",
            h.id
        ));
    }
    if h.name.trim().is_empty() || h.maker.trim().is_empty() {
        return bad(format!("{}: the family needs a name and a maker", h.id));
    }
    let Ok(address_style) = h.address_style.parse::<AddressStyle>() else {
        return bad(format!(
            "{}: address_style {:?} is not one of iec, siemens, rockwell, plain",
            h.id, h.address_style
        ));
    };
    if !TAG_FORMATS.contains(&h.tag_format.as_str()) {
        return bad(format!(
            "{}: tag_format {:?} is not one the program writes ({})",
            h.id,
            h.tag_format,
            TAG_FORMATS.join(", ")
        ));
    }
    if !BUSES.contains(&h.bus.as_str()) {
        return bad(format!(
            "{}: bus {:?} is not one of {}",
            h.id,
            h.bus,
            BUSES.join(", ")
        ));
    }
    let stated = file.limits.stated();
    for limit in &stated {
        if file.sources.get(*limit).is_none_or(|s| s.trim().is_empty()) {
            return bad(format!(
                "{}: the limit {limit} has no source; name the maker document or write \"estimate: <reason>\"",
                h.id
            ));
        }
    }
    for key in file.sources.keys() {
        if !stated.contains(&key.as_str()) {
            return bad(format!(
                "{}: a source is given for {key}, which is not a stated limit",
                h.id
            ));
        }
    }
    if file.limits.max_modules_per_rack == Some(0) || file.limits.coupler_max_modules == Some(0) {
        return bad(format!("{}: a module limit of 0 leaves no module", h.id));
    }
    if file.limits.backplane_current_a.is_some_and(|a| a <= 0.0) {
        return bad(format!("{}: the backplane current must be above 0", h.id));
    }
    if let Some(st) = &file.station {
        let words = [&st.cpu, &st.source];
        if words.iter().any(|w| w.trim().is_empty()) || st.cards.is_empty() {
            return bad(format!(
                "{}: [station] needs a cpu, cards and a source",
                h.id
            ));
        }
        let coupler = st.coupler.as_deref().is_some_and(|c| !c.trim().is_empty());
        if coupler == st.remote_cards.is_empty() {
            return bad(format!(
                "{}: [station] takes a coupler and remote_cards together or neither",
                h.id
            ));
        }
        if st.rack_cards_max == Some(0) || st.remote_cards_max == Some(0) {
            return bad(format!("{}: a card limit of 0 leaves no card", h.id));
        }
    }
    Ok(FamilyProfile {
        id: h.id,
        name: h.name,
        maker: h.maker,
        address_style,
        tag_format: h.tag_format,
        bus: h.bus,
        limits: file.limits,
        sources: file.sources,
        station: file.station,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = r#"
format = 1
[family]
id = "demo-family"
name = "Demo"
maker = "Demo Co"
address_style = "rockwell"
tag_format = "studio5000"
bus = "ethernet-ip"
[limits]
max_modules_per_rack = 13
backplane_current_a = 2.0
[sources]
max_modules_per_rack = "Demo manual, page 3"
backplane_current_a = "estimate: planning value"
"#;

    #[test]
    fn a_complete_profile_is_read() {
        let p = parse_family(OK).unwrap();
        assert_eq!(p.address_style, AddressStyle::Rockwell);
        assert_eq!(p.limits.max_modules_per_rack, Some(13));
        assert!(p.is_estimate("backplane_current_a"));
        assert!(!p.is_estimate("max_modules_per_rack"));
        assert_eq!(p.limits.coupler_max_modules, None);
    }

    #[test]
    fn a_profile_without_limits_is_fine() {
        let t = OK.split("[limits]").next().unwrap();
        assert!(parse_family(t).is_ok());
    }

    #[test]
    fn a_limit_without_a_source_is_refused() {
        let t = OK.replace("backplane_current_a = \"estimate: planning value\"\n", "");
        let e = parse_family(&t).unwrap_err().to_string();
        assert!(e.contains("backplane_current_a has no source"), "{e}");
    }

    #[test]
    fn a_source_for_an_unstated_limit_is_refused() {
        let t = format!("{OK}max_bus_nodes = \"x\"\n");
        let e = parse_family(&t).unwrap_err().to_string();
        assert!(e.contains("not a stated limit"), "{e}");
    }

    #[test]
    fn unknown_words_are_refused_in_plain_words() {
        for (from, to, want) in [
            ("rockwell", "weird", "address_style"),
            ("studio5000", "excel", "tag_format"),
            ("ethernet-ip", "carrier-pigeon", "bus"),
            ("demo-family", "Demo Family", "family id"),
            ("= 13", "= 0", "leaves no module"),
        ] {
            let e = parse_family(&OK.replace(from, to)).unwrap_err().to_string();
            assert!(e.contains(want), "{want}: {e}");
        }
        let e = parse_family(&OK.replace("format = 1", "format = 2")).unwrap_err();
        assert!(matches!(e, FamilyError::FormatVersion(2)));
        assert!(parse_family("nonsense [").is_err());
    }
}
