//! Routine verification (IEC 61439-1 clause 11): what is done to every unit
//! that leaves the workshop, signed per unit.
//!
//! The dielectric test values are KoperCAD's own copy of the table values
//! and are to be checked against the company's licensed edition.

use super::verification::{Outcome, Record};

/// One routine item.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub id: &'static str,
    pub clause: &'static str,
    pub title: &'static str,
    /// What the person checks, in our words.
    pub checks: &'static str,
    /// A measured value is recorded (insulation resistance, test voltage).
    pub value: Option<&'static str>,
}

pub const ITEMS: &[Item] = &[
    Item {
        id: "ip",
        clause: "11.2",
        title: "Degree of protection of the enclosure",
        checks: "Inspect the enclosure as built against the verified design",
        value: None,
    },
    Item {
        id: "clearances",
        clause: "11.3",
        title: "Clearances and creepage distances",
        checks: "Inspect, measure where in doubt",
        value: None,
    },
    Item {
        id: "shock",
        clause: "11.4",
        title: "Protection against electric shock and protective circuit",
        checks: "Inspect bonding, check continuity of the protective circuit",
        value: None,
    },
    Item {
        id: "devices",
        clause: "11.5",
        title: "Incorporation of built-in components",
        checks: "Compare with the circuit diagrams and the device list",
        value: None,
    },
    Item {
        id: "circuits",
        clause: "11.6",
        title: "Internal electrical circuits and connections",
        checks: "Inspect wiring and joints, spot-check tightening torque",
        value: None,
    },
    Item {
        id: "terminals",
        clause: "11.7",
        title: "Terminals for external conductors",
        checks: "Inspect number, type and marking against the diagrams",
        value: None,
    },
    Item {
        id: "mechanical",
        clause: "11.8",
        title: "Mechanical operation",
        checks: "Operate handles, doors, interlocks",
        value: None,
    },
    Item {
        id: "dielectric",
        clause: "11.9",
        title: "Dielectric properties",
        checks: "Power-frequency test, or insulation resistance as the alternative the norm allows",
        value: Some("MΩ or test V"),
    },
    Item {
        id: "function",
        clause: "11.10",
        title: "Wiring, operational performance and function",
        checks: "Test the function against the diagrams as far as the specification asks",
        value: None,
    },
];

/// Power-frequency test voltage in volts for a rated insulation voltage `ui`
/// (the main circuit table of 11.9, own copy, check against the owned
/// edition), or `None` above the table.
pub fn dielectric_test_v(ui_v: f64) -> Option<f64> {
    match ui_v {
        v if v <= 60.0 => Some(1000.0),
        v if v <= 300.0 => Some(1500.0),
        v if v <= 690.0 => Some(1890.0),
        v if v <= 800.0 => Some(2000.0),
        v if v <= 1000.0 => Some(2200.0),
        _ => None,
    }
}

/// Smallest insulation resistance in megohm that allows the resistance
/// measurement in place of the dielectric test: 1000 ohm per volt of the
/// circuit's rated voltage (11.9, own copy, check against the owned
/// edition). The measuring voltage is at least 500 V.
pub fn min_insulation_mohm(un_v: f64) -> f64 {
    un_v * 1000.0 / 1.0e6
}

/// Whether a typed measured value meets the minimum resistance, `None` when
/// the text is not a number.
pub fn resistance_ok(value: &str, un_v: f64) -> Option<bool> {
    let v: f64 = value
        .trim()
        .trim_end_matches(|c: char| c.is_alphabetic() || c == 'Ω' || c == ' ')
        .replace(',', ".")
        .parse()
        .ok()?;
    Some(v >= min_insulation_mohm(un_v))
}

/// One unit's routine record: the units are named by their serial number.
pub fn unit_complete(records: &[(&Item, Option<Record>)]) -> (usize, usize, bool) {
    let done = records
        .iter()
        .filter(|(_, r)| r.as_ref().is_some_and(|r| r.gaps(false).is_empty()))
        .count();
    let failed = records
        .iter()
        .any(|(_, r)| r.as_ref().is_some_and(|r| r.result == Outcome::Fail));
    (done, records.len(), failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_items_and_table() {
        assert_eq!(ITEMS.len(), 9);
        assert_eq!(dielectric_test_v(400.0), Some(1890.0));
        assert_eq!(dielectric_test_v(60.0), Some(1000.0));
        assert_eq!(dielectric_test_v(1500.0), None);
    }

    #[test]
    fn resistance_minimum() {
        assert!((min_insulation_mohm(400.0) - 0.4).abs() < 1e-12);
        assert_eq!(resistance_ok("0,5 MΩ", 400.0), Some(true));
        assert_eq!(resistance_ok("0.3", 400.0), Some(false));
        assert_eq!(resistance_ok("ok", 400.0), None);
    }

    #[test]
    fn unit_progress() {
        let rec = |r| Record {
            route: None,
            by: "J".into(),
            date: "2026-12-07".into(),
            reference: String::new(),
            result: r,
            value: String::new(),
            note: String::new(),
        };
        let v = vec![
            (&ITEMS[0], Some(rec(Outcome::Pass))),
            (&ITEMS[1], None),
            (&ITEMS[2], Some(rec(Outcome::Fail))),
        ];
        assert_eq!(unit_complete(&v), (2, 3, true));
    }
}
