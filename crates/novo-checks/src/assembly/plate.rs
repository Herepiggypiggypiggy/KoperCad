//! Rating plate and documentation (IEC 61439-1 clauses 6.1 and 6.2).

use super::ratings::{FIELDS, Need, Ratings};

/// One line of the plate: label, value with unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub label: &'static str,
    pub value: String,
    pub clause: &'static str,
    pub from_default: bool,
}

/// The plate as far as it can be filled, and what is missing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plate {
    pub lines: Vec<Line>,
    pub missing: Vec<&'static str>,
}

impl Plate {
    pub fn complete(&self) -> bool {
        self.missing.is_empty()
    }
}

fn with_unit(value: &str, unit: &str) -> String {
    if unit.is_empty() {
        value.to_string()
    } else {
        format!("{value} {unit}")
    }
}

/// The plate lines (needs `Plate`) then the documentation values (needs
/// `Documentation`), entered values only.
pub fn plate(r: &Ratings) -> Plate {
    let mut p = Plate::default();
    for need in [Need::Plate, Need::Documentation] {
        for f in FIELDS.iter().filter(|f| f.need == need) {
            let v = r.text(f.key);
            if v.is_empty() {
                if need == Need::Plate {
                    p.missing.push(f.label);
                }
                continue;
            }
            p.lines.push(Line {
                label: f.label,
                value: with_unit(&v, f.unit),
                clause: f.clause,
                from_default: r.entered(f.key).is_none(),
            });
        }
    }
    p
}

/// Documents the user of the assembly is owed (clause 6.2).
#[derive(Debug, Clone, Copy)]
pub struct Document {
    pub title: &'static str,
    /// What KoperCAD produces for it, if anything.
    pub from: Option<&'static str>,
}

pub const DOCUMENTS: &[Document] = &[
    Document {
        title: "Circuit diagrams",
        from: Some("Drawing set (Handover)"),
    },
    Document {
        title: "Device and part list",
        from: Some("Parts list (Handover)"),
    },
    Document {
        title: "Wire and terminal lists",
        from: Some("Wire list, Terminal plan (Handover)"),
    },
    Document {
        title: "Rating plate data",
        from: Some("This record"),
    },
    Document {
        title: "Design verification record",
        from: Some("This record"),
    },
    Document {
        title: "Routine verification record",
        from: Some("This record"),
    },
    Document {
        title: "Instructions for transport, installation and operation",
        from: None,
    },
    Document {
        title: "Maintenance instructions",
        from: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_fills_as_values_are_entered() {
        let mut r = Ratings::default();
        let p = plate(&r);
        assert!(!p.complete());
        assert!(p.missing.contains(&"Assembly manufacturer"));
        for (k, v) in [
            ("maker", "KoperVonk"),
            ("type", "MCC-1"),
            ("serial", "0001"),
            ("date", "2026-12"),
            ("un", "400"),
            ("ina", "125"),
            ("ip", "IP54"),
        ] {
            r.set(k, v);
        }
        let p = plate(&r);
        assert!(p.complete(), "{:?}", p.missing);
        assert!(
            p.lines
                .iter()
                .any(|l| l.value == "400 V" && !l.from_default)
        );
        assert!(p.lines.iter().any(|l| l.value == "50 Hz" && l.from_default));
    }
}
