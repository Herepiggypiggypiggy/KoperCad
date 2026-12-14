//! Everything the safety documentation sheets print, read from the
//! project through the lanes that own the data: the safety functions with
//! their rating and requirements specification ([`crate::safety`],
//! [`crate::safety_spec`]), the risk assessment ([`crate::risk`]) and the
//! validation plan and records ([`crate::validation`]). The pack owns no
//! data of its own.

use novo_core::Project;
use novo_safety::RiskLevel;

use crate::risk::{self, Finding as RiskFinding, Hazard, RiskAssessment};
use crate::safety::{SafetyFunction, functions, rate};
use crate::safety_spec::Spec;
use crate::validation::{self, Progress, Record, Status, TestCase};

/// One hazard of the register with its levels and open points.
#[derive(Debug, Clone)]
pub struct HazardRow {
    pub hazard: Hazard,
    pub before: RiskLevel,
    pub after: RiskLevel,
    pub findings: Vec<RiskFinding>,
}

/// One validation test with its record and where it stands now.
#[derive(Debug, Clone)]
pub struct TestRow {
    pub case: TestCase,
    pub record: Option<Record>,
    pub status: Status,
}

/// One safety function as the pack prints it.
#[derive(Debug, Clone)]
pub struct FunctionDoc {
    pub function: SafetyFunction,
    pub spec: Option<Spec>,
    pub required: String,
    pub achieved: Option<String>,
    pub pfhd: Option<f64>,
    pub met: Option<bool>,
    pub tests: Vec<TestRow>,
    pub progress: Progress,
}

/// The pack.
#[derive(Debug, Clone)]
pub struct Pack {
    pub risk: RiskAssessment,
    pub hazards: Vec<HazardRow>,
    pub functions: Vec<FunctionDoc>,
    /// Findings of the specification against the design, one sentence
    /// each, with the function name in front. Not translated.
    pub spec_findings: Vec<String>,
    /// Findings of the pack itself, plain sentences (translated patterns).
    pub notes: Vec<String>,
}

impl Pack {
    /// Nothing to print.
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty() && self.hazards.is_empty()
    }

    /// One word for the project: "Not met" when a function misses its
    /// level or a test failed, "Complete" when every function is rated and
    /// met, validated, and nothing is open, else "Open".
    pub fn overall(&self) -> &'static str {
        if self
            .functions
            .iter()
            .any(|f| f.met == Some(false) || f.progress.failed > 0)
        {
            "Not met"
        } else if !self.functions.is_empty()
            && self
                .functions
                .iter()
                .all(|f| f.met == Some(true) && f.progress.complete())
            && self.notes.is_empty()
            && self.spec_findings.is_empty()
        {
            "Complete"
        } else {
            "Open"
        }
    }
}

/// Reads the pack from the project.
pub fn read_pack(project: &Project) -> Pack {
    build(project, &functions(project))
}

/// Builds the pack from functions.
pub fn build(project: &Project, list: &[SafetyFunction]) -> Pack {
    let risk = risk::assessment(project);
    let mut notes = Vec::new();
    let hazards: Vec<HazardRow> = risk
        .hazards
        .iter()
        .map(|h| {
            let findings = h.status(list);
            for f in &findings {
                notes.push(format!("{}: {}", h.id, f.text()));
            }
            HazardRow {
                before: h.before_level(),
                after: h.after_level(),
                findings,
                hazard: h.clone(),
            }
        })
        .collect();
    let mut spec_findings = Vec::new();
    let docs = list
        .iter()
        .map(|f| {
            let rating = rate(project, f);
            if rating.met().is_none() {
                notes.push(format!("{}: not rated yet", f.name));
            }
            if let Some(found) = crate::safety_spec::findings(project, f, &rating) {
                spec_findings.extend(found.into_iter().map(|x| format!("{}: {}", f.name, x.text)));
            }
            let validation = validation::validation_of(project, &f.name);
            let plan = validation::plan(project, f);
            let progress = validation::progress(&plan, &validation, f);
            if !progress.complete() {
                notes.push(format!("{}: validation is not complete", f.name));
            }
            let tests = plan
                .into_iter()
                .map(|case| {
                    let record = validation.records.iter().find(|r| r.id == case.id).cloned();
                    let status = validation::status(record.as_ref(), f);
                    TestRow {
                        case,
                        record,
                        status,
                    }
                })
                .collect();
            FunctionDoc {
                spec: f.spec.clone(),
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
                function: f.clone(),
                tests,
                progress,
            }
        })
        .collect();
    Pack {
        risk,
        hazards,
        functions: docs,
        spec_findings,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Document;

    #[test]
    fn an_unrated_function_is_named_and_the_pack_stays_open() {
        let doc = Document::default();
        let p = build(doc.project(), &[SafetyFunction::new("Door")]);
        assert!(p.notes.contains(&"Door: not rated yet".to_owned()));
        assert!(
            p.notes
                .contains(&"Door: validation is not complete".to_owned())
        );
        assert_eq!(p.overall(), "Open");
        assert!(!p.is_empty());
        assert!(build(doc.project(), &[]).is_empty());
    }

    #[test]
    fn a_hazard_without_a_measure_is_a_note_and_the_register_is_read() {
        use novo_core::Value;
        let mut doc = Document::default();
        let mut a = RiskAssessment::default();
        let h = Hazard::new("H1", "Crushing at the door");
        a.hazards.push(h);
        doc.transact("risk", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert(risk::RISK_KEY.into(), risk::encode(&a).unwrap());
                let _ = Value::Bool(true);
            })
        })
        .unwrap();
        let p = read_pack(doc.project());
        assert_eq!(p.hazards.len(), 1);
        assert!(
            p.notes.iter().any(|n| n.starts_with("H1: ")),
            "{:?}",
            p.notes
        );
        assert!(!p.is_empty());
    }
}
