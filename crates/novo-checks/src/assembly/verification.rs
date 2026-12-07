//! Design verification of the assembly (IEC 61439-1 clause 10): one item per
//! characteristic, each verified by test, comparison with a reference design
//! or assessment (calculation or design rules), and recorded.
//!
//! A [`Record`] is the person's statement: route, who, when, the reference
//! (test report, reference design, calculation sheet), the result and a note.
//! KoperCAD adds [`Evidence`] where it can compute something from the
//! drawing, and says so (`calculated`); evidence never replaces the record.

use super::Basis;
use crate::Severity;

/// How an item was verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Test,
    Comparison,
    Assessment,
}

impl Route {
    pub const ALL: [Route; 3] = [Route::Test, Route::Comparison, Route::Assessment];

    pub fn key(self) -> &'static str {
        match self {
            Route::Test => "test",
            Route::Comparison => "comparison",
            Route::Assessment => "assessment",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Route::Test => "Test",
            Route::Comparison => "Comparison with a reference design",
            Route::Assessment => "Assessment (calculation or rules)",
        }
    }

    pub fn parse(s: &str) -> Option<Route> {
        Route::ALL.into_iter().find(|r| r.key() == s.trim())
    }
}

/// The result a person recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    /// Not applicable to this assembly, with the reason in the note.
    NotApplicable,
}

impl Outcome {
    pub fn key(self) -> &'static str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Fail => "fail",
            Outcome::NotApplicable => "n/a",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Outcome::Pass => "Pass",
            Outcome::Fail => "Fail",
            Outcome::NotApplicable => "Not applicable",
        }
    }

    pub fn parse(s: &str) -> Option<Outcome> {
        [Outcome::Pass, Outcome::Fail, Outcome::NotApplicable]
            .into_iter()
            .find(|r| r.key() == s.trim())
    }
}

/// A person's record for one item (design verification) or one item of one
/// unit (routine verification).
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Design verification only.
    pub route: Option<Route>,
    pub by: String,
    pub date: String,
    /// Test report, reference design or calculation sheet.
    pub reference: String,
    pub result: Outcome,
    /// A measured value (routine verification: insulation resistance, test
    /// voltage), as typed.
    pub value: String,
    pub note: String,
}

fn clean(s: &str) -> String {
    s.replace(['|', '\n', '\r'], "/").trim().to_string()
}

impl Record {
    /// The stored text: `route|by|date|reference|result|value|note`.
    pub fn to_text(&self) -> String {
        [
            self.route.map_or("", Route::key),
            &clean(&self.by),
            &clean(&self.date),
            &clean(&self.reference),
            self.result.key(),
            &clean(&self.value),
            &clean(&self.note),
        ]
        .join("|")
    }

    pub fn from_text(text: &str) -> Option<Record> {
        let mut p = text.splitn(7, '|');
        let route = p.next()?;
        let by = p.next()?;
        let date = p.next()?;
        let reference = p.next()?;
        let result = Outcome::parse(p.next()?)?;
        let value = p.next().unwrap_or("");
        let note = p.next().unwrap_or("");
        Some(Record {
            route: Route::parse(route),
            by: by.into(),
            date: date.into(),
            reference: reference.into(),
            result,
            value: value.into(),
            note: note.into(),
        })
    }

    /// What a record of a passed item still lacks to count: who, when and
    /// (for a design item) the route and a reference.
    pub fn gaps(&self, design: bool) -> Vec<&'static str> {
        let mut g = Vec::new();
        if self.result == Outcome::NotApplicable {
            if self.note.trim().is_empty() {
                g.push("reason in the note");
            }
            return g;
        }
        if self.by.trim().is_empty() {
            g.push("name");
        }
        if self.date.trim().is_empty() {
            g.push("date");
        }
        if design {
            if self.route.is_none() {
                g.push("route");
            }
            if self.reference.trim().is_empty() {
                g.push("reference");
            }
        }
        g
    }
}

/// One verification item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    pub id: &'static str,
    /// Clause pointer into IEC 61439-1.
    pub clause: &'static str,
    pub title: &'static str,
    /// What the verification must show, in our words.
    pub asks: &'static str,
    /// Whether KoperCAD can compute evidence for it.
    pub evidence: bool,
}

/// The items of clause 10, in order.
pub const ITEMS: &[Item] = &[
    Item {
        id: "materials",
        clause: "10.2",
        title: "Strength of materials and parts",
        asks: "Enclosure and parts withstand mechanical, thermal and corrosion stress of the stated conditions",
        evidence: false,
    },
    Item {
        id: "protection",
        clause: "10.3",
        title: "Degree of protection (IP)",
        asks: "The enclosure as built keeps its stated IP code",
        evidence: false,
    },
    Item {
        id: "clearances",
        clause: "10.4",
        title: "Clearances and creepage distances",
        asks: "Distances hold for Uimp, Ui and the pollution degree",
        evidence: false,
    },
    Item {
        id: "shock",
        clause: "10.5",
        title: "Protection against electric shock and protective circuit",
        asks: "Bonding of exposed parts and the short-circuit strength of the protective circuit",
        evidence: false,
    },
    Item {
        id: "devices",
        clause: "10.6",
        title: "Incorporation of switching devices and components",
        asks: "Built-in devices are fitted and rated as their makers require, including breaking capacity at their place",
        evidence: true,
    },
    Item {
        id: "circuits",
        clause: "10.7",
        title: "Internal electrical circuits and connections",
        asks: "Conductors and joints inside suit the current and the short-circuit stress",
        evidence: false,
    },
    Item {
        id: "terminals",
        clause: "10.8",
        title: "Terminals for external conductors",
        asks: "Terminals take the stated conductor sizes and carry the rated current",
        evidence: false,
    },
    Item {
        id: "dielectric",
        clause: "10.9",
        title: "Dielectric properties",
        asks: "Power-frequency and impulse withstand; Ui not below Un",
        evidence: true,
    },
    Item {
        id: "temperature",
        clause: "10.10",
        title: "Temperature rise",
        asks: "Rise at every part stays within the limits at the rated currents and diversity",
        evidence: true,
    },
    Item {
        id: "short_circuit",
        clause: "10.11",
        title: "Short-circuit withstand",
        asks: "Assembly and busbars withstand the prospective current of the supply",
        evidence: true,
    },
    Item {
        id: "emc",
        clause: "10.12",
        title: "Electromagnetic compatibility",
        asks: "Immunity and emission of the built-in electronics",
        evidence: false,
    },
    Item {
        id: "mechanical",
        clause: "10.13",
        title: "Mechanical operation",
        asks: "Handles, doors and withdrawable parts operate as intended",
        evidence: false,
    },
];

/// What KoperCAD computed for an item.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub severity: Severity,
    pub text: String,
}

impl Evidence {
    pub fn ok(text: impl Into<String>) -> Evidence {
        Evidence {
            severity: Severity::Info,
            text: text.into(),
        }
    }
    pub fn warn(text: impl Into<String>) -> Evidence {
        Evidence {
            severity: Severity::Warning,
            text: text.into(),
        }
    }
    pub fn fail(text: impl Into<String>) -> Evidence {
        Evidence {
            severity: Severity::Error,
            text: text.into(),
        }
    }
}

/// Where an item stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// A record says it failed, or the calculation shows it fails.
    Failed,
    /// Nothing recorded, nothing computed.
    Open,
    /// A record exists but lacks name, date, route or reference.
    Incomplete,
    /// KoperCAD's calculation shows no problem; no record yet.
    Calculated,
    /// Recorded as passed with the needed details.
    Recorded,
    NotApplicable,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Failed => "Failed",
            Status::Open => "Open",
            Status::Incomplete => "Incomplete",
            Status::Calculated => "Calculated",
            Status::Recorded => "Recorded",
            Status::NotApplicable => "Not applicable",
        }
    }

    pub fn basis(self) -> Option<Basis> {
        match self {
            Status::Calculated => Some(Basis::Calculated),
            Status::Recorded | Status::Failed | Status::Incomplete => Some(Basis::Recorded),
            _ => None,
        }
    }
}

/// One row of the design verification record.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub item: &'static Item,
    pub record: Option<Record>,
    pub evidence: Option<Evidence>,
    pub status: Status,
    /// What the record lacks.
    pub gaps: Vec<&'static str>,
}

/// Status from a record and the computed evidence. A failing calculation is
/// `Failed` even when a person recorded a pass: the record needs a second
/// look, and the row says so.
pub fn status(record: Option<&Record>, evidence: Option<&Evidence>) -> (Status, Vec<&'static str>) {
    let calc_fail = evidence.is_some_and(|e| e.severity == Severity::Error);
    match record {
        Some(r) if r.result == Outcome::Fail => (Status::Failed, Vec::new()),
        Some(r) if r.result == Outcome::NotApplicable => {
            let g = r.gaps(true);
            if g.is_empty() {
                (Status::NotApplicable, g)
            } else {
                (Status::Incomplete, g)
            }
        }
        Some(r) => {
            let g = r.gaps(true);
            if calc_fail {
                (Status::Failed, g)
            } else if g.is_empty() {
                (Status::Recorded, g)
            } else {
                (Status::Incomplete, g)
            }
        }
        None if calc_fail => (Status::Failed, Vec::new()),
        None if evidence.is_some_and(|e| e.severity == Severity::Info) => {
            (Status::Calculated, Vec::new())
        }
        None => (Status::Open, Vec::new()),
    }
}

/// The record with the evidence for each item.
pub fn rows(
    records: &dyn Fn(&str) -> Option<Record>,
    evidence: &dyn Fn(&str) -> Option<Evidence>,
) -> Vec<Row> {
    ITEMS
        .iter()
        .map(|item| {
            let record = records(item.id);
            let ev = evidence(item.id);
            let (status, gaps) = status(record.as_ref(), ev.as_ref());
            Row {
                item,
                record,
                evidence: ev,
                status,
                gaps,
            }
        })
        .collect()
}

/// The state of the whole record, in words that do not claim compliance.
pub fn summary(rows: &[Row]) -> String {
    let n = |s: Status| rows.iter().filter(|r| r.status == s).count();
    let done = n(Status::Recorded) + n(Status::NotApplicable);
    if n(Status::Failed) > 0 {
        format!(
            "{} of {} items failed; {} recorded or not applicable",
            n(Status::Failed),
            rows.len(),
            done
        )
    } else if done == rows.len() {
        format!(
            "all {} items recorded (the statement is the recorder's)",
            rows.len()
        )
    } else {
        format!(
            "{} of {} items recorded or not applicable, {} calculated only, {} open or incomplete",
            done,
            rows.len(),
            n(Status::Calculated),
            n(Status::Open) + n(Status::Incomplete)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(result: Outcome) -> Record {
        Record {
            route: Some(Route::Test),
            by: "A. Tester".into(),
            date: "2026-12-07".into(),
            reference: "T-12".into(),
            result,
            value: String::new(),
            note: String::new(),
        }
    }

    #[test]
    fn text_round_trip_and_pipe_safe() {
        let mut r = rec(Outcome::Pass);
        r.note = "a|b\nc".into();
        let back = Record::from_text(&r.to_text()).unwrap();
        assert_eq!(back.note, "a/b/c");
        assert_eq!(back.route, Some(Route::Test));
        assert_eq!(back.result, Outcome::Pass);
        assert!(Record::from_text("garbage").is_none());
    }

    #[test]
    fn statuses() {
        assert_eq!(status(None, None).0, Status::Open);
        assert_eq!(status(None, Some(&Evidence::ok("x"))).0, Status::Calculated);
        assert_eq!(status(None, Some(&Evidence::fail("x"))).0, Status::Failed);
        assert_eq!(status(Some(&rec(Outcome::Pass)), None).0, Status::Recorded);
        assert_eq!(status(Some(&rec(Outcome::Fail)), None).0, Status::Failed);
        let mut r = rec(Outcome::Pass);
        r.reference.clear();
        let (s, g) = status(Some(&r), None);
        assert_eq!(s, Status::Incomplete);
        assert_eq!(g, vec!["reference"]);
        // A pass record does not outvote a failing calculation.
        assert_eq!(
            status(Some(&rec(Outcome::Pass)), Some(&Evidence::fail("x"))).0,
            Status::Failed
        );
        let mut na = rec(Outcome::NotApplicable);
        assert_eq!(status(Some(&na), None).0, Status::Incomplete);
        na.note = "no outdoor use".into();
        assert_eq!(status(Some(&na), None).0, Status::NotApplicable);
    }

    #[test]
    fn items_are_the_twelve_of_clause_10() {
        assert_eq!(ITEMS.len(), 12);
        let ids: std::collections::BTreeSet<_> = ITEMS.iter().map(|i| i.id).collect();
        assert_eq!(ids.len(), 12);
    }

    #[test]
    fn summary_never_claims_compliance() {
        let all = rows(&|_| Some(rec(Outcome::Pass)), &|_| None);
        let s = summary(&all);
        assert!(s.contains("recorder's") && !s.to_lowercase().contains("complies"));
        let none = rows(&|_| None, &|_| None);
        assert!(summary(&none).contains("0 of 12"));
    }
}
