//! The safety documentation pack as one report: document control, risk
//! assessment, safety requirements, calculation summary, validation plan
//! and records, and notes with the cross-check findings.
//!
//! **Calculation aid and record, not a certification or a declaration of
//! conformity.** The disclaimer is part of every report. All fixed words
//! are program text with Dutch entries, so the sheet prints in Dutch like
//! the IEC 61439 sheet; project data (tags, names, what a person typed)
//! prints as entered.

use novo_checks::safety_doc::pack::Pack;
use novo_checks::safety_doc::validation::{State, Status};

use crate::table::{Cell, Column, ReportOutput, Section};

/// Id of the report in exports.
pub const REPORT_ID: &str = "safety_doc";

/// Printed in the notes of every report.
pub const DISCLAIMER: &str = "Not a certification and not a declaration of conformity. Levels and PFHd are KoperCAD estimates (ISO 13849-1 simplified method, IEC 62061 closed-form); the risk assessment and the test records are statements of the named people. Confirm the figures that matter in SISTEMA or a licensed copy of the standards and have the machine assessed by a competent person.";

/// Standards the calculations follow, as a plain statement of what the
/// program assumes (editions are the ones its tables were written from).
pub const STANDARDS: &str = "ISO 13849-1 (simplified method, 2015 edition), IEC 62061 (2005 edition), IEC 60204-1, ISO 13850; risk graph of ISO 13849-1 annex A";

fn text(s: &str) -> Cell {
    if s.trim().is_empty() {
        Cell::Empty
    } else {
        Cell::Text(s.trim().to_owned())
    }
}

fn risk(s: &str, f: &str, p: &str) -> String {
    format!("{s} {f} {p}")
}

fn state_text(s: &State) -> String {
    match s {
        State::Incomplete(_) => "Incomplete: name, date or measured value missing".to_owned(),
        other => other.label().to_owned(),
    }
}

/// The report. `project_name` and `overall` come from the caller; the
/// date is the assessment date entered, never the print date.
pub fn safety_doc_report(project_name: &str, pack: &Pack) -> ReportOutput {
    let mut sections = Vec::new();

    let mut cover = Section::new(
        "cover",
        "Document control",
        vec![
            Column::new("item", "Item", 30.0),
            Column::new("value", "Value", 70.0),
        ],
    );
    let l = &pack.limits;
    for (k, v) in [
        ("Project", project_name),
        ("Machine", l.machine.as_str()),
        ("Intended use", l.intended_use.as_str()),
        ("Foreseeable misuse", l.misuse.as_str()),
        ("Space limits", l.space.as_str()),
        ("Time limits", l.time.as_str()),
        ("Assessed by", l.by.as_str()),
        ("Date of assessment", l.date.as_str()),
        ("Standards followed", STANDARDS),
        ("Status of the pack", pack.overall()),
    ] {
        cover.push(vec![k.into(), text(v)], Vec::new());
    }
    sections.push(cover);

    let mut risks = Section::new(
        "risk",
        "Risk assessment",
        vec![
            Column::new("id", "No", 5.0),
            Column::new("task", "Task", 14.0),
            Column::new("hazard", "Hazard", 22.0),
            Column::new("before", "Risk before", 9.0),
            Column::new("plr", "Required before", 9.0),
            Column::new("kind", "Measure type", 14.0),
            Column::new("measure", "Measure", 20.0),
            Column::new("function", "Safety function", 14.0),
            Column::new("after", "Risk after", 9.0),
            Column::new("plr_after", "Required after", 9.0),
        ],
    );
    for h in &pack.hazards {
        let x = &h.hazard;
        risks.push(
            vec![
                text(&x.id),
                text(&x.task),
                text(&x.description),
                risk(&x.severity, &x.frequency, &x.avoidance).into(),
                h.before.to_string().into(),
                x.measure.label().into(),
                text(&x.measure_text),
                x.function.as_deref().map_or(Cell::Empty, text),
                x.after
                    .as_ref()
                    .map_or(Cell::Empty, |a| risk(&a[0], &a[1], &a[2]).into()),
                h.after.map_or(Cell::Empty, |p| p.to_string().into()),
            ],
            Vec::new(),
        );
    }
    sections.push(risks);

    let mut reqs = Section::new(
        "requirements",
        "Safety requirements",
        vec![
            Column::new("function", "Safety function", 14.0),
            Column::new("trigger", "Trigger", 14.0),
            Column::new("reaction", "Reaction", 14.0),
            Column::new("stop", "Stop category", 8.0),
            Column::new("response", "Response time (ms)", 9.0).right(),
            Column::new("modes", "Modes", 10.0),
            Column::new("priority", "Priority", 10.0),
            Column::new("fault", "Fault reaction", 14.0),
            Column::new("required", "Required", 8.0),
            Column::new("mission", "Mission time (years)", 8.0).right(),
            Column::new("interval", "Proof test interval (years)", 8.0).right(),
        ],
    );
    for f in &pack.functions {
        let s = &f.srs;
        reqs.push(
            vec![
                text(&f.function.name),
                text(&s.trigger),
                text(&s.reaction),
                f.function
                    .stop_category
                    .map_or(Cell::Empty, |c| Cell::Int(i64::from(c))),
                s.response_ms.map_or(Cell::Empty, Cell::Number),
                text(&s.modes),
                text(&s.priority),
                text(&s.fault_reaction),
                f.required.clone().into(),
                Cell::Number(s.mission()),
                s.test_interval_years.map_or(Cell::Empty, Cell::Number),
            ],
            Vec::new(),
        );
    }
    sections.push(reqs);

    let mut calc = Section::new(
        "calculation",
        "Calculation summary",
        vec![
            Column::new("function", "Safety function", 22.0),
            Column::new("route", "Route", 14.0),
            Column::new("required", "Required", 10.0),
            Column::new("achieved", "Achieved", 10.0),
            Column::new("pfhd", "PFHd (1/h)", 14.0).right(),
            Column::new("result", "Result", 12.0),
            Column::new("hazards", "Hazards", 14.0),
        ],
    );
    for f in &pack.functions {
        calc.push(
            vec![
                text(&f.function.name),
                if f.function.sil_route() {
                    "IEC 62061"
                } else {
                    "ISO 13849-1"
                }
                .into(),
                f.required.clone().into(),
                f.achieved.clone().into(),
                f.pfhd
                    .map_or(Cell::Empty, |v| Cell::Text(format!("{v:.2e}"))),
                match f.met {
                    Some(true) => "Met",
                    Some(false) => "NOT met",
                    None => "Not rated",
                }
                .into(),
                text(&f.hazards.join(", ")),
            ],
            Vec::new(),
        );
    }
    sections.push(calc);

    let mut val = Section::new(
        "validation",
        "Validation plan and records",
        vec![
            Column::new("function", "Safety function", 12.0),
            Column::new("test", "Test", 22.0),
            Column::new("detail", "Detail", 12.0),
            Column::new("expected", "Expected", 20.0),
            Column::new("result", "Result", 9.0),
            Column::new("by", "By", 7.0),
            Column::new("date", "Date", 8.0),
            Column::new("value", "Measured", 6.0),
            Column::new("note", "Note", 14.0),
        ],
    );
    for f in &pack.functions {
        for t in &f.tests {
            val.push(
                vec![
                    text(&f.function.name),
                    t.test.title.into(),
                    text(&t.test.detail),
                    t.test.expected.into(),
                    state_text(&t.state).into(),
                    text(&t.by),
                    text(&t.date),
                    text(&t.value),
                    text(&t.note),
                ],
                Vec::new(),
            );
        }
    }
    sections.push(val);

    let mut status = Section::new(
        "status",
        "Validation status",
        vec![
            Column::new("function", "Safety function", 30.0),
            Column::new("status", "Status", 20.0),
            Column::new("open", "Tests open", 10.0).right(),
            Column::new("failed", "Tests failed", 10.0).right(),
        ],
    );
    for f in &pack.functions {
        let n = |pred: fn(&State) -> bool| f.tests.iter().filter(|t| pred(&t.state)).count();
        status.push(
            vec![
                text(&f.function.name),
                match f.status {
                    Status::NotStarted => "Not started",
                    Status::InProgress => "In progress",
                    Status::Failed => "Failed",
                    Status::Validated => "Validated",
                }
                .into(),
                Cell::Int(n(|s| !s.done() && !matches!(s, State::Failed)) as i64),
                Cell::Int(n(|s| matches!(s, State::Failed)) as i64),
            ],
            Vec::new(),
        );
    }
    sections.push(status);

    let mut notes = Section::new(
        "notes",
        "Notes",
        vec![
            Column::new("about", "About", 20.0),
            Column::new("note", "Note", 80.0),
        ],
    );
    for n in &pack.notes {
        notes.push(vec!["Finding".into(), n.clone().into()], Vec::new());
    }
    notes.push(vec!["Disclaimer".into(), DISCLAIMER.into()], Vec::new());
    sections.push(notes);

    ReportOutput {
        report: REPORT_ID.into(),
        title: "Safety documentation".into(),
        revision: 0,
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_checks::safety::{SafetyFunction, encode};
    use novo_checks::safety_doc::model::{Hazard, SafetyDoc, TestRecord};
    use novo_checks::safety_doc::pack::build;
    use novo_checks::safety_doc::validation::{FIXED_TEXTS, fingerprint, tests_for};
    use novo_core::Document;

    fn pack_with_everything() -> Pack {
        let doc = Document::default();
        let mut f = SafetyFunction::new("Door");
        f.kind = "protective".into();
        f.stop_category = Some(1);
        f.blocks[0]
            .channel2
            .push(novo_checks::safety::PartRef::new("S1b"));
        let _ = encode(&[f.clone()]);
        let mut d = SafetyDoc::default();
        let mut h = Hazard::new("H1");
        h.function = Some("Door".into());
        d.hazards.push(h);
        let mut h2 = Hazard::new("H2");
        h2.function = Some("Gone".into());
        h2.measure = novo_checks::safety_doc::Measure::Safeguard;
        d.hazards.push(h2);
        let srs = d.srs_of("Door");
        d.records.entry("Door".into()).or_default().insert(
            "nominal".into(),
            TestRecord {
                by: "J".into(),
                date: "2026-12-09".into(),
                result: "pass".into(),
                value: String::new(),
                note: String::new(),
                fingerprint: fingerprint(&f, &srs),
            },
        );
        build(&d, doc.project(), &[f])
    }

    #[test]
    fn the_sheet_has_its_sections_and_the_disclaimer() {
        let r = safety_doc_report("t", &pack_with_everything());
        let keys: Vec<_> = r.sections.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "cover",
                "risk",
                "requirements",
                "calculation",
                "validation",
                "status",
                "notes"
            ]
        );
        assert_eq!(r.section("risk").unwrap().rows.len(), 2);
        let notes = r.section("notes").unwrap().text_rows();
        assert!(notes.iter().any(|n| n[1].contains("Not a certification")));
        assert!(
            notes
                .iter()
                .any(|n| n[1].contains("\"Gone\" does not exist")),
            "{notes:?}"
        );
        let val = r.section("validation").unwrap().text_rows();
        assert!(val.iter().any(|v| v[4] == "Passed"), "{val:?}");
    }

    #[test]
    fn every_fixed_text_of_the_sheet_has_a_dutch_entry() {
        use crate::i18n::{ProjectTable, Translator, missing, strings_of_output};
        let tr = Translator::new("nl", &ProjectTable::default());
        let r = safety_doc_report("t", &pack_with_everything());
        assert_eq!(missing(&tr, &strings_of_output(&r)), Vec::<String>::new());
        for t in FIXED_TEXTS {
            assert!(crate::i18n::FIXED_CELL_TEXTS.contains(t), "{t}");
            assert!(tr.lookup(t).is_some(), "{t}");
        }
    }

    #[test]
    fn generated_tests_use_only_the_listed_texts() {
        let mut f = SafetyFunction::new("A");
        f.stop_category = Some(1);
        f.blocks[0]
            .channel2
            .push(novo_checks::safety::PartRef::new("x"));
        let srs = novo_checks::safety_doc::Srs {
            modes: "auto".into(),
            ..Default::default()
        };
        for restart in [false, true] {
            f.restart_on_reset = restart;
            for t in tests_for(&f, &srs) {
                assert!(FIXED_TEXTS.contains(&t.title), "{}", t.title);
                assert!(FIXED_TEXTS.contains(&t.expected), "{}", t.expected);
            }
        }
    }
}
