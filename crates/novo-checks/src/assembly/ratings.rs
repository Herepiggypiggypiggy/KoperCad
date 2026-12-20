//! The rated values of the assembly (IEC 61439-1 clause 5) and the fields of
//! the rating plate and documentation (clause 6).

use std::collections::BTreeMap;

/// How a field is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Number,
}

/// Whether the rating plate needs the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// On the plate (or in the documentation) always.
    Plate,
    /// In the technical documentation, may also be on the plate.
    Documentation,
    /// Entered when it applies.
    Optional,
}

/// One field of the ratings.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// Project property key, `assembly.<key>`.
    pub key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub kind: Kind,
    pub need: Need,
    /// Clause pointer into IEC 61439-1.
    pub clause: &'static str,
    /// The value a field has when never entered (empty: none).
    pub default: &'static str,
}

const fn f(
    key: &'static str,
    label: &'static str,
    unit: &'static str,
    kind: Kind,
    need: Need,
    clause: &'static str,
    default: &'static str,
) -> Field {
    Field {
        key,
        label,
        unit,
        kind,
        need,
        clause,
        default,
    }
}

use Kind::{Number as N, Text as T};
use Need::{Documentation as D, Optional as O, Plate as P};

/// Every field, in the order of the form.
pub const FIELDS: &[Field] = &[
    f("maker", "Assembly manufacturer", "", T, P, "6.1", ""),
    f("type", "Type designation or number", "", T, P, "6.1", ""),
    f("serial", "Serial number", "", T, P, "6.1", ""),
    f("date", "Date of manufacture", "", T, P, "6.1", ""),
    f("standard", "Standard", "", T, P, "6.1", "IEC 61439-2"),
    f("un", "Rated operational voltage Un", "V", N, P, "5.2.1", ""),
    f("ui", "Rated insulation voltage Ui", "V", N, D, "5.2.3", ""),
    f(
        "uimp",
        "Rated impulse withstand Uimp",
        "kV",
        N,
        D,
        "5.2.4",
        "",
    ),
    f(
        "ina",
        "Rated current of the assembly InA",
        "A",
        N,
        P,
        "5.3.1",
        "",
    ),
    f("rdf", "Rated diversity factor", "", N, D, "5.4", "1"),
    f("freq", "Rated frequency", "Hz", N, P, "5.5", "50"),
    f(
        "icw",
        "Rated short-time withstand Icw",
        "kA",
        N,
        D,
        "5.3.5",
        "",
    ),
    f("icw_t", "Duration of Icw", "s", N, D, "5.3.5", "1"),
    f(
        "icc",
        "Conditional short-circuit current Icc",
        "kA",
        N,
        D,
        "5.3.6",
        "",
    ),
    f(
        "scpd",
        "Short-circuit protective device for Icc",
        "",
        T,
        D,
        "5.3.6",
        "",
    ),
    f("ip", "Degree of protection (IP)", "", T, P, "6.1", ""),
    f("earthing", "Earthing system", "", T, D, "6.2", "TN-S"),
    f("pollution", "Pollution degree", "", T, D, "7.1", "3"),
    f(
        "ambient",
        "Highest ambient temperature",
        "°C",
        N,
        D,
        "7.1.1",
        "35",
    ),
    f("indoor", "Indoor or outdoor", "", T, D, "7.1", "indoor"),
    f("class", "Protection class (I or II)", "", T, D, "8.4", "I"),
    f(
        "form",
        "Form of internal separation",
        "",
        T,
        O,
        "-2 (forms)",
        "",
    ),
    f("mass", "Mass", "kg", N, O, "6.1", ""),
];

/// Property key of a field.
pub fn key_of(field: &Field) -> String {
    format!("assembly.{}", field.key)
}

/// The entered values of the assembly.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ratings {
    values: BTreeMap<&'static str, String>,
}

impl Ratings {
    pub fn set(&mut self, key: &str, value: &str) {
        if let Some(f) = FIELDS.iter().find(|f| f.key == key) {
            let v = value.trim();
            if v.is_empty() {
                self.values.remove(f.key);
            } else {
                self.values.insert(f.key, v.to_string());
            }
        }
    }

    /// The entered text, or `None` when never entered.
    pub fn entered(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// The entered text, else the field's default, else empty.
    pub fn text(&self, key: &str) -> String {
        self.entered(key)
            .map(str::to_string)
            .or_else(|| {
                FIELDS
                    .iter()
                    .find(|f| f.key == key)
                    .filter(|f| !f.default.is_empty())
                    .map(|f| f.default.to_string())
            })
            .unwrap_or_default()
    }

    /// The value as a number (a comma counts as the decimal mark).
    pub fn number(&self, key: &str) -> Option<f64> {
        let t = self.text(key);
        let n: f64 = t
            .trim()
            .trim_end_matches(|c: char| c.is_alphabetic() || c == ' ')
            .replace(',', ".")
            .parse()
            .ok()?;
        (n.is_finite() && n >= 0.0).then_some(n)
    }

    /// Fields that the plate needs and that were never entered and have no
    /// default.
    pub fn missing(&self, need: Need) -> Vec<&'static Field> {
        FIELDS
            .iter()
            .filter(|f| f.need == need && self.text(f.key).is_empty())
            .collect()
    }

    /// Whether a text field is a valid number where one is wanted.
    pub fn bad_numbers(&self) -> Vec<&'static Field> {
        FIELDS
            .iter()
            .filter(|f| f.kind == Kind::Number && self.entered(f.key).is_some())
            .filter(|f| self.number(f.key).is_none())
            .collect()
    }

    /// Ui must not be below Un (5.2.2): the insulation must cover the
    /// operational voltage. `None` when either is missing.
    pub fn insulation_covers_operation(&self) -> Option<bool> {
        Some(self.number("ui")? >= self.number("un")?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_numbers() {
        let mut r = Ratings::default();
        assert_eq!(r.text("standard"), "IEC 61439-2");
        assert_eq!(r.number("freq"), Some(50.0));
        r.set("un", "400 V");
        assert_eq!(r.number("un"), Some(400.0));
        r.set("ina", "6,3");
        assert_eq!(r.number("ina"), Some(6.3));
        r.set("ina", "abc");
        assert_eq!(r.bad_numbers().len(), 1);
        r.set("ina", "");
        assert!(r.bad_numbers().is_empty());
    }

    #[test]
    fn missing_plate_fields() {
        let mut r = Ratings::default();
        let m: Vec<_> = r.missing(Need::Plate).iter().map(|f| f.key).collect();
        assert!(m.contains(&"maker") && m.contains(&"un") && m.contains(&"ip"));
        assert!(!m.contains(&"standard") && !m.contains(&"freq"));
        r.set("maker", "KoperVonk");
        assert!(!r.missing(Need::Plate).iter().any(|f| f.key == "maker"));
    }

    #[test]
    fn insulation_must_cover_operation() {
        let mut r = Ratings::default();
        assert_eq!(r.insulation_covers_operation(), None);
        r.set("un", "690");
        r.set("ui", "400");
        assert_eq!(r.insulation_covers_operation(), Some(false));
        r.set("ui", "690");
        assert_eq!(r.insulation_covers_operation(), Some(true));
    }
}
