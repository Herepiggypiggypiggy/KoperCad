//! Part of the former single-file `dataportal.rs`; no behaviour change.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Bound {
    Min,
    Max,
}

/// Whether a name marks the lower or the upper end of a range.
pub(super) fn bound(k: &str) -> Option<Bound> {
    if k.contains("min") || k.contains("from") || k.contains("lower") {
        Some(Bound::Min)
    } else if k.contains("max") || k.contains("upper") || (k.ends_with("to") && k.len() > 2) {
        Some(Bound::Max)
    } else {
        None
    }
}

/// Splits `en_US@Text;nl_NL@Tekst;` into language and text. Text without a
/// language prefix comes back under the language `""`.
pub(crate) fn multilingual(value: &str) -> Vec<(String, String)> {
    pub(super) fn lang_prefix(piece: &str) -> Option<(&str, &str)> {
        let (lang, text) = piece.split_once('@')?;
        let ok = (2..=8).contains(&lang.len())
            && lang
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '_' || c == '-')
            && lang.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        ok.then_some((lang, text))
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for piece in value.split(';') {
        match lang_prefix(piece) {
            Some((lang, text)) => out.push((lang.to_owned(), text.trim().to_owned())),
            None => match out.last_mut() {
                // A `;` inside the text: the piece belongs to the one before.
                Some((_, text)) => {
                    text.push(';');
                    text.push_str(piece);
                }
                None => out.push((String::new(), piece.to_owned())),
            },
        }
    }
    for (_, t) in &mut out {
        *t = t.trim().trim_end_matches(';').trim().to_owned();
    }
    out.retain(|(_, t)| !t.is_empty());
    out
}

/// The text to show: English, then Dutch, German, French, else the first.
pub(super) fn preferred(texts: &[(String, String)]) -> Option<&(String, String)> {
    for want in ["en", "nl", "de", "fr", ""] {
        if let Some(t) = texts.iter().find(|(l, _)| {
            l.split(['_', '-'])
                .next()
                .unwrap_or("")
                .eq_ignore_ascii_case(want)
        }) {
            return Some(t);
        }
    }
    texts.first()
}

/// A length in mm. A number without a unit is in the file's length unit.
pub(super) fn length_mm(value: &str, file_unit: f64) -> Option<f64> {
    let q = parse_quantity(value)?;
    let f = if q.unit.is_empty() {
        file_unit
    } else {
        Dim::Length.factor(&q.unit)?
    };
    let v = q.low * f;
    v.is_finite().then_some(v)
}

pub(super) fn number(value: &str) -> Option<f64> {
    parse_quantity(value)
        .map(|q| q.low)
        .filter(|v| v.is_finite())
}

pub(super) fn count(value: &str) -> Option<u32> {
    let v = number(value)?;
    (v >= 0.0 && v.fract() == 0.0 && v < 1e6).then_some(v as u32)
}

/// A range written in one value or the single value of one end.
pub(super) fn quantity_in(value: &str, dim: Dim) -> Option<(f64, f64)> {
    let q = parse_quantity(value)?;
    let f = dim.factor(&q.unit)?;
    Some((q.low * f, q.high * f))
}

/// `MAKER.ARTICLE` into the maker code and the article, when the first part
/// looks like a maker code (2 to 6 letters).
pub(super) fn split_id(id: &str) -> (Option<&str>, &str) {
    if let Some((prefix, rest)) = id.split_once('.')
        && (2..=6).contains(&prefix.len())
        && prefix.chars().all(|c| c.is_ascii_alphabetic())
        && !rest.is_empty()
    {
        return (Some(prefix), rest);
    }
    (None, id)
}

/// Maker codes in file names and part numbers, and the maker they stand for.
pub(super) const MAKER_CODES: &[(&str, &str)] = &[
    ("SE", "Schneider Electric"),
    ("SCHNEI", "Schneider Electric"),
    ("SIE", "Siemens"),
    ("SIEMEN", "Siemens"),
    ("PXC", "Phoenix Contact"),
    ("WER", "Weidmüller"),
    ("WIS", "Wieland"),
    ("RIT", "Rittal"),
    ("RITTAL", "Rittal"),
    ("ETN", "Eaton"),
    ("WAGO", "WAGO"),
    ("LAPP", "LAPP"),
    ("ILME", "ILME"),
];

pub(super) fn maker_for_code(code: &str) -> Option<String> {
    let c = code.to_ascii_uppercase();
    MAKER_CODES
        .iter()
        .find(|(k, _)| *k == c)
        .map(|(_, v)| (*v).to_owned())
}

/// The maker's usual name when a recipe knows it (`Siemens AG` to `Siemens`).
pub(super) fn canonical_maker(name: &str) -> String {
    recipe_for(name)
        .map(|r| r.manufacturer.to_owned())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| name.trim().to_owned())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Part,
    ConnectionPoints,
    Construction,
    AccessoryList,
    AccessoryPlacement,
    Manufacturer,
    PropertyDefinition,
}

impl Kind {
    pub(super) fn of_element(name: &str) -> Option<Kind> {
        Some(match name {
            "part" | "article" | "product" => Kind::Part,
            "connectionpoints" | "connectionpoint" | "connections" => Kind::ConnectionPoints,
            "construction" | "drilling" | "drillings" | "mounting" => Kind::Construction,
            "accessorylist" | "accessories" => Kind::AccessoryList,
            "accessoryplacementlist" | "accessoryplacement" => Kind::AccessoryPlacement,
            "manufacturer" | "manufacturers" => Kind::Manufacturer,
            "propertydefinition" | "propertydefinitions" => Kind::PropertyDefinition,
            _ => return None,
        })
    }

    pub(super) fn of_file_name(name: &str) -> Option<Kind> {
        let lower = name.to_ascii_lowercase();
        let stem = lower.strip_suffix(".xml").unwrap_or(&lower);
        let last = stem.rsplit('.').next()?;
        Kind::of_element(last)
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Kind::Part => "part",
            Kind::ConnectionPoints => "connection points",
            Kind::Construction => "construction",
            Kind::AccessoryList => "accessory list",
            Kind::AccessoryPlacement => "accessory placement",
            Kind::Manufacturer => "manufacturer",
            Kind::PropertyDefinition => "property definition",
        }
    }
}

/// The part a companion file is about, from its name: `WAGO.2002-1201`
/// out of `WAGO.2002-1201.connectionpoints.xml`.
pub(super) fn stem_of(file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let lower = name.to_ascii_lowercase();
    let mut end = name.len();
    if lower.ends_with(".xml") {
        end -= 4;
    }
    if let Some(dot) = name[..end].rfind('.')
        && Kind::of_element(&lower[dot + 1..end]).is_some()
    {
        end = dot;
    }
    name[..end].to_owned()
}

pub(super) fn note_once(list: &mut Vec<String>, s: impl Into<String>) {
    let s = s.into();
    if !list.contains(&s) {
        list.push(s);
    }
}

// --------------------------------------------------------------- the reader
