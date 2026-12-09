//! Everything the safety documentation sheets print, read from the project:
//! the hazard register with required levels, one row per safety function
//! with requirements, calculation result and validation status, and the
//! cross-checks between them.

use std::collections::BTreeSet;

use novo_core::Project;
use novo_safety::{Frequency, PerformanceLevel, Probability, Severity, required_pl};

use super::model::{Hazard, MachineLimits, Measure, SafetyDoc, Srs};
use super::validation::{State, Status, Test, evaluate, fingerprint};
use crate::safety::{SafetyFunction, functions, rate};

/// The required level of a risk graph choice written as three labels.
pub fn plr_of(s: &str, f: &str, p: &str) -> PerformanceLevel {
    required_pl(
        if s == "S1" {
            Severity::S1
        } else {
            Severity::S2
        },
        if f == "F2" {
            Frequency::F2
        } else {
            Frequency::F1
        },
        if p == "P2" {
            Probability::P2
        } else {
            Probability::P1
        },
    )
}

/// One hazard line with the levels worked out.
#[derive(Debug, Clone, PartialEq)]
pub struct HazardRow {
    pub hazard: Hazard,
    pub before: PerformanceLevel,
    pub after: Option<PerformanceLevel>,
}

/// One test line of a function.
#[derive(Debug, Clone, PartialEq)]
pub struct TestRow {
    pub test: Test,
    pub by: String,
    pub date: String,
    pub value: String,
    pub note: String,
    pub state: State,
}

/// One safety function across all the documents.
#[derive(Debug, Clone)]
pub struct FunctionDoc {
    pub function: SafetyFunction,
    pub srs: Srs,
    pub required: String,
    pub achieved: Option<String>,
    pub pfhd: Option<f64>,
    pub met: Option<bool>,
    pub tests: Vec<TestRow>,
    pub status: Status,
    /// Hazards that name this function.
    pub hazards: Vec<String>,
    pub fingerprint: String,
}

/// The pack.
#[derive(Debug, Clone)]
pub struct Pack {
    pub limits: MachineLimits,
    pub hazards: Vec<HazardRow>,
    pub functions: Vec<FunctionDoc>,
    /// Findings from the cross-checks, plain sentences.
    pub notes: Vec<String>,
}

impl Pack {
    /// Nothing entered and no functions: nothing to print.
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty() && self.hazards.is_empty()
    }

    /// One word for the project: red when a function misses its level or a
    /// test failed, yellow when something is open, green when all is done.
    pub fn overall(&self) -> &'static str {
        let red = self
            .functions
            .iter()
            .any(|f| f.met == Some(false) || f.status == Status::Failed);
        let done = !self.functions.is_empty()
            && self
                .functions
                .iter()
                .all(|f| f.met == Some(true) && f.status == Status::Validated)
            && self.notes.is_empty();
        if red {
            "Not met"
        } else if done {
            "Complete"
        } else {
            "Open"
        }
    }
}

/// Reads the pack from the project.
pub fn read_pack(project: &Project) -> Pack {
    build(&super::model::read(project), project, &functions(project))
}

/// Builds the pack from a record and functions.
pub fn build(doc: &SafetyDoc, project: &Project, list: &[SafetyFunction]) -> Pack {
    let hazards: Vec<HazardRow> = doc
        .hazards
        .iter()
        .map(|h| HazardRow {
            before: plr_of(&h.severity, &h.frequency, &h.avoidance),
            after: h.after.as_ref().map(|a| plr_of(&a[0], &a[1], &a[2])),
            hazard: h.clone(),
        })
        .collect();
    let mut notes = Vec::new();
    let names: BTreeSet<&str> = list.iter().map(|f| f.name.as_str()).collect();
    let mut linked: BTreeSet<&str> = BTreeSet::new();
    for h in &hazards {
        let id = &h.hazard.id;
        match (&h.hazard.measure, h.hazard.function.as_deref()) {
            (Measure::Safeguard, None) => notes.push(format!(
                "{id}: a safeguard is chosen but no safety function is named"
            )),
            (_, Some(name)) if !names.contains(name) => notes.push(format!(
                "{id}: the safety function \"{name}\" does not exist"
            )),
            (_, Some(name)) => {
                linked.insert(name);
                if let Some(f) = list.iter().find(|f| f.name == name)
                    && f.required() < h.before
                {
                    notes.push(format!(
                        "{id}: the hazard needs {} but \"{name}\" is set up for {}",
                        h.before,
                        f.required()
                    ));
                }
            }
            _ => {}
        }
        if h.hazard.description.trim().is_empty() {
            notes.push(format!("{id}: no description"));
        }
        if h.after.is_none() {
            notes.push(format!("{id}: the risk after the measure is not assessed"));
        }
    }
    let mut docs = Vec::new();
    for f in list {
        let rating = rate(project, f);
        let srs = doc.srs_of(&f.name);
        let (rows, status) = evaluate(doc, f);
        let fp = fingerprint(f, &srs);
        let tests = rows
            .into_iter()
            .map(|(test, r, state)| TestRow {
                test,
                by: r.as_ref().map(|r| r.by.clone()).unwrap_or_default(),
                date: r.as_ref().map(|r| r.date.clone()).unwrap_or_default(),
                value: r.as_ref().map(|r| r.value.clone()).unwrap_or_default(),
                note: r.as_ref().map(|r| r.note.clone()).unwrap_or_default(),
                state,
            })
            .collect();
        for gap in srs.gaps() {
            notes.push(format!("{}: the requirements lack the {gap}", f.name));
        }
        if !list.is_empty() && !hazards.is_empty() && !linked.contains(f.name.as_str()) {
            notes.push(format!(
                "{}: no hazard in the register names this function",
                f.name
            ));
        }
        if rating.met().is_none() {
            notes.push(format!("{}: not rated yet", f.name));
        }
        docs.push(FunctionDoc {
            required: if rating.sil_route {
                rating.required_sil.to_string()
            } else {
                rating.required.to_string()
            },
            achieved: if rating.sil_route {
                rating.sil_total.as_ref().map(|t| t.sil.to_string())
            } else {
                rating.total.as_ref().map(|t| t.pl.to_string())
            },
            pfhd: if rating.sil_route {
                rating.sil_total.as_ref().map(|t| t.pfh)
            } else {
                rating.total.as_ref().map(|t| t.pfhd)
            },
            met: rating.met(),
            hazards: hazards
                .iter()
                .filter(|h| h.hazard.function.as_deref() == Some(f.name.as_str()))
                .map(|h| h.hazard.id.clone())
                .collect(),
            function: f.clone(),
            srs,
            tests,
            status,
            fingerprint: fp,
        });
    }
    Pack {
        limits: doc.limits.clone(),
        hazards,
        functions: docs,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety_doc::model::TestRecord;
    use crate::safety_doc::validation::{fingerprint, state_of, tests_for};
    use novo_core::Document;

    fn rec(by: &str, result: &str, value: &str, note: &str, fp: &str) -> TestRecord {
        TestRecord {
            by: by.into(),
            date: "2026-12-09".into(),
            result: result.into(),
            value: value.into(),
            note: note.into(),
            fingerprint: fp.into(),
        }
    }

    #[test]
    fn an_estop_gets_the_whole_test_list_and_a_door_with_modes_one_more() {
        let mut f = SafetyFunction::new("Stop");
        f.stop_category = Some(0);
        let ids: Vec<String> = tests_for(&f, &Srs::default())
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(
            ids,
            [
                "nominal",
                "response",
                "stop",
                "reset",
                "powerloss",
                "fault.1",
                "fault.2",
                "fault.3"
            ]
        );
        let srs = Srs {
            modes: "auto, setup".into(),
            ..Srs::default()
        };
        assert_eq!(tests_for(&f, &srs).last().unwrap().id, "modes");
    }

    #[test]
    fn records_are_judged_by_who_when_value_and_staleness() {
        let f = SafetyFunction::new("Stop");
        let srs = Srs {
            response_ms: Some(200.0),
            ..Srs::default()
        };
        let fp = fingerprint(&f, &srs);
        let ts = tests_for(&f, &srs);
        let response = ts.iter().find(|t| t.id == "response").unwrap();
        let nominal = &ts[0];
        assert_eq!(state_of(nominal, None, &fp, &srs), State::Open);
        assert_eq!(
            state_of(nominal, Some(&rec("J", "pass", "", "", &fp)), &fp, &srs),
            State::Passed
        );
        assert!(matches!(
            state_of(nominal, Some(&rec("", "pass", "", "", &fp)), &fp, &srs),
            State::Incomplete(_)
        ));
        // A pass recorded for another version of the function is stale.
        assert!(matches!(
            state_of(nominal, Some(&rec("J", "pass", "", "", "old")), &fp, &srs),
            State::Stale(_)
        ));
        // The measured value must be there and within the budget.
        assert!(matches!(
            state_of(response, Some(&rec("J", "pass", "", "", &fp)), &fp, &srs),
            State::Incomplete(_)
        ));
        assert_eq!(
            state_of(response, Some(&rec("J", "pass", "250", "", &fp)), &fp, &srs),
            State::Failed
        );
        assert_eq!(
            state_of(
                response,
                Some(&rec("J", "pass", "120,5", "", &fp)),
                &fp,
                &srs
            ),
            State::Passed
        );
        // Not applicable needs a reason.
        assert!(matches!(
            state_of(nominal, Some(&rec("J", "n/a", "", "", &fp)), &fp, &srs),
            State::Incomplete(_)
        ));
        assert_eq!(
            state_of(
                nominal,
                Some(&rec("J", "n/a", "", "no mode", &fp)),
                &fp,
                &srs
            ),
            State::NotApplicable
        );
    }

    #[test]
    fn a_function_is_validated_only_when_every_test_is_done() {
        let f = SafetyFunction::new("Stop");
        let mut doc = SafetyDoc::default();
        assert_eq!(
            super::super::validation::evaluate(&doc, &f).1,
            Status::NotStarted
        );
        let srs = doc.srs_of("Stop");
        let fp = fingerprint(&f, &srs);
        let ids: Vec<_> = tests_for(&f, &srs).into_iter().map(|t| t.id).collect();
        let m = doc.records.entry("Stop".into()).or_default();
        m.insert(ids[0].clone(), rec("J", "pass", "", "", &fp));
        assert_eq!(
            super::super::validation::evaluate(&doc, &f).1,
            Status::InProgress
        );
        for t in tests_for(&f, &srs) {
            let v = if t.measured { "10" } else { "" };
            doc.records
                .entry("Stop".into())
                .or_default()
                .insert(t.id.clone(), rec("J", "pass", v, "", &fp));
        }
        assert_eq!(
            super::super::validation::evaluate(&doc, &f).1,
            Status::Validated
        );
        // Changing the function afterwards makes every record stale.
        let mut g = f.clone();
        g.days = 100.0;
        let (rows, status) = super::super::validation::evaluate(&doc, &g);
        assert_eq!(status, Status::InProgress);
        assert!(rows.iter().all(|(_, _, s)| matches!(s, State::Stale(_))));
    }

    #[test]
    fn the_cross_checks_name_what_does_not_add_up() {
        let doc0 = Document::default();
        let mut f = SafetyFunction::new("Door");
        f.severity = "S1".into();
        f.frequency = "F1".into();
        f.avoidance = "P1".into(); // PL a
        let mut d = SafetyDoc::default();
        let mut h = Hazard::new("H1");
        h.description = "crush".into();
        h.severity = "S2".into();
        h.frequency = "F2".into();
        h.avoidance = "P2".into(); // PL e
        h.function = Some("Door".into());
        d.hazards.push(h);
        let mut h2 = Hazard::new("H2");
        h2.description = "x".into();
        h2.function = None;
        d.hazards.push(h2);
        let p = build(&d, doc0.project(), &[f, SafetyFunction::new("Unused")]);
        let all = p.notes.join("\n");
        assert!(
            all.contains("H1: the hazard needs PL e but \"Door\" is set up for PL a"),
            "{all}"
        );
        assert!(
            all.contains("H2: a safeguard is chosen but no safety function is named"),
            "{all}"
        );
        assert!(
            all.contains("Unused: no hazard in the register names this function"),
            "{all}"
        );
        assert!(
            all.contains("Door: the requirements lack the trigger"),
            "{all}"
        );
        assert_eq!(p.hazards[0].before, novo_safety::PerformanceLevel::E);
        assert_eq!(p.overall(), "Open");
    }

    #[test]
    fn a_renamed_function_keeps_its_requirements_records_and_links() {
        let mut d = SafetyDoc::default();
        d.srs.insert(
            "A".into(),
            Srs {
                trigger: "t".into(),
                ..Srs::default()
            },
        );
        d.records
            .entry("A".into())
            .or_default()
            .insert("nominal".into(), rec("J", "pass", "", "", ""));
        let mut h = Hazard::new("H1");
        h.function = Some("A".into());
        d.hazards.push(h);
        d.rename_function("A", "B");
        assert_eq!(d.srs_of("B").trigger, "t");
        assert!(d.records.contains_key("B") && !d.records.contains_key("A"));
        assert_eq!(d.hazards[0].function.as_deref(), Some("B"));
        // And the record survives encode and read.
        let doc = Document::default();
        let _ = doc;
        let v = crate::safety_doc::encode(&d).unwrap();
        let novo_core::Value::Text(t) = v else {
            panic!()
        };
        assert_eq!(serde_json::from_str::<SafetyDoc>(&t).unwrap(), d);
        assert!(crate::safety_doc::encode(&SafetyDoc::default()).is_none());
    }
}
