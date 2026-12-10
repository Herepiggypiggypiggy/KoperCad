//! The safety documentation pack as one report: document control, risk
//! assessment, safety requirements, calculation summary, validation plan
//! and records, and notes with the cross-check findings.
//!
//! **Calculation aid and record, not a certification or a declaration of
//! conformity.** The disclaimer is part of every report. All fixed words
//! are program text with Dutch entries, so the sheet prints in Dutch like
//! the IEC 61439 sheet; project data (tags, names, what a person typed)
//! prints as entered.

use novo_checks::risk::MeasureKind;
use novo_checks::safety_doc::pack::Pack;
use novo_checks::validation::Outcome;

use crate::table::{Cell, Column, ReportOutput, Section};

/// Id of the report in exports.
pub const REPORT_ID: &str = "safety_doc";

/// Printed in the notes of every report.
pub const DISCLAIMER: &str = "Not a certification and not a declaration of conformity. Levels and PFHd are KoperCAD estimates (ISO 13849-1 simplified method, IEC 62061 closed-form); anything recorded by a person is that person's statement. Confirm the figures that matter in SISTEMA or a licensed copy of the standards and have the machine assessed by a competent person.";

/// Standards the calculations follow, as a plain statement of what the
/// program assumes (editions are the ones its tables were written from).
pub const STANDARDS: &str = "ISO 13849-1 (simplified method), IEC 62061, IEC 60204-1, ISO 13850; risk graph of ISO 13849-1 annex A; editions to be confirmed in the licensed copy";

fn text(s: &str) -> Cell {
    if s.trim().is_empty() {
        Cell::Empty
    } else {
        Cell::Text(s.trim().to_owned())
    }
}

fn joined(items: &[String]) -> Cell {
    text(&items.join(", "))
}

fn measures(h: &novo_checks::risk::Hazard, kind: MeasureKind) -> Cell {
    let v: Vec<String> = h
        .measures
        .iter()
        .filter(|m| m.kind == kind)
        .map(|m| m.text.trim().to_owned())
        .collect();
    text(&v.join("; "))
}

fn level(spec: &novo_checks::safety_spec::Spec) -> String {
    match (spec.pl(), spec.required_sil) {
        (Some(pl), _) => pl.to_string(),
        (None, Some(n)) => format!("SIL {n}"),
        _ => String::new(),
    }
}

/// The report. The date printed is the one entered, never the print date.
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
    for (k, v) in [
        ("Project", project_name),
        ("Intended use and misuse", pack.risk.use_limits.as_str()),
        ("Space limits", pack.risk.space_limits.as_str()),
        ("Time limits", pack.risk.time_limits.as_str()),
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
            Column::new("id", "No.", 6.0),
            Column::new("hazard", "Hazard", 15.0),
            Column::new("phase", "Life phase", 9.0),
            Column::new("task", "Task", 9.0),
            Column::new("before", "Risk before", 8.0),
            Column::new("design", "Safe design", 13.0),
            Column::new("safeguard", "Safeguard", 13.0),
            Column::new("information", "Information", 11.0),
            Column::new("function", "Safety function", 9.0),
            Column::new("after", "Risk after", 8.0),
        ],
    );
    for r in &pack.hazards {
        let h = &r.hazard;
        risks.push(
            vec![
                text(&h.id),
                text(&h.title),
                text(&h.phase),
                text(&h.task),
                r.before.label().into(),
                measures(h, MeasureKind::Design),
                measures(h, MeasureKind::Safeguard),
                measures(h, MeasureKind::Information),
                h.function.as_deref().map_or(Cell::Empty, text),
                r.after.label().into(),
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
            Column::new("hazard", "Hazard", 15.0),
            Column::new("trigger", "Trigger", 14.0),
            Column::new("inputs", "Inputs", 10.0),
            Column::new("outputs", "Outputs", 10.0),
            Column::new("reaction", "Reaction", 16.0),
            Column::new("fault", "Fault reaction", 14.0),
            Column::new("priority", "Priority", 8.0),
        ],
    );
    let mut limits = Section::new(
        "requirement_limits",
        "Safety requirements, levels and times",
        vec![
            Column::new("function", "Safety function", 20.0),
            Column::new("required", "Required", 8.0),
            Column::new("stop", "Stop category", 8.0),
            Column::new("response", "Response time (ms)", 9.0).right(),
            Column::new("stop_time", "Stop time (s)", 9.0).right(),
            Column::new("reset", "Reset", 8.0),
            Column::new("modes", "Modes", 14.0),
            Column::new("interval", "Proof test interval (months)", 12.0).right(),
            Column::new("mission", "Mission time (years)", 12.0).right(),
        ],
    );
    for f in &pack.functions {
        let Some(s) = &f.spec else {
            continue;
        };
        reqs.push(
            vec![
                text(&f.function.name),
                text(&s.hazard),
                text(&s.trigger),
                joined(&s.inputs),
                joined(&s.outputs),
                text(&s.reaction),
                text(&s.fault_reaction),
                text(&s.priority),
            ],
            Vec::new(),
        );
        limits.push(
            vec![
                text(&f.function.name),
                text(&level(s)),
                s.stop_category
                    .map_or(Cell::Empty, |c| Cell::Int(i64::from(c))),
                s.response_ms.map_or(Cell::Empty, Cell::Number),
                s.stop_time_s.map_or(Cell::Empty, Cell::Number),
                match s.reset.as_str() {
                    "manual" => "Manual",
                    "auto" => "Automatic",
                    _ => "",
                }
                .into(),
                joined(&s.modes),
                s.test_interval_months.map_or(Cell::Empty, Cell::Number),
                s.mission_years.map_or(Cell::Empty, Cell::Number),
            ],
            Vec::new(),
        );
    }
    sections.push(reqs);
    sections.push(limits);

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
            ],
            Vec::new(),
        );
    }
    sections.push(calc);

    let mut val = Section::new(
        "validation",
        "Validation plan and records",
        vec![
            Column::new("function", "Safety function", 11.0),
            Column::new("kind", "Test", 8.0),
            Column::new("title", "Detail", 17.0),
            Column::new("expected", "Expected", 32.0),
            Column::new("result", "Result", 9.0),
            Column::new("by", "By", 7.0),
            Column::new("date", "Date", 8.0),
            Column::new("value", "Measured", 7.0),
            Column::new("note", "Note", 10.0),
        ],
    );
    for f in &pack.functions {
        for t in &f.tests {
            let r = t.record.as_ref();
            let done = r.is_some_and(|r| r.outcome != Outcome::Pending);
            val.push(
                vec![
                    text(&f.function.name),
                    t.case.kind.label().into(),
                    text(&t.case.title),
                    text(&t.case.expected),
                    t.status.label().into(),
                    r.filter(|_| done).map_or(Cell::Empty, |r| text(&r.by)),
                    r.filter(|_| done).map_or(Cell::Empty, |r| text(&r.date)),
                    r.filter(|_| done)
                        .map_or(Cell::Empty, |r| text(&r.measured)),
                    r.filter(|_| done).map_or(Cell::Empty, |r| text(&r.note)),
                ],
                Vec::new(),
            );
        }
    }
    sections.push(val);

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
    for n in &pack.spec_findings {
        notes.push(vec!["Specification".into(), n.clone().into()], Vec::new());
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
    use novo_checks::safety::SafetyFunction;
    use novo_checks::safety_doc::pack::build;
    use novo_core::Document;

    fn pack() -> Pack {
        let doc = Document::default();
        build(doc.project(), &[SafetyFunction::new("Door")])
    }

    #[test]
    fn the_sheet_has_its_sections_and_the_disclaimer() {
        let r = safety_doc_report("t", &pack());
        let keys: Vec<_> = r.sections.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "cover",
                "risk",
                "requirements",
                "requirement_limits",
                "calculation",
                "validation",
                "notes"
            ]
        );
        assert_eq!(r.section("calculation").unwrap().rows.len(), 1);
        let notes = r.section("notes").unwrap().text_rows();
        assert!(notes.iter().any(|n| n[1].contains("Not a certification")));
        assert!(notes.iter().any(|n| n[1] == "Door: not rated yet"));
        assert!(r.section("validation").unwrap().rows.len() > 2);
    }

    #[test]
    fn every_fixed_text_of_the_sheet_has_a_dutch_entry() {
        use crate::i18n::{ProjectTable, Translator, missing, strings_of_output};
        let tr = Translator::new("nl", &ProjectTable::default());
        let r = safety_doc_report("t", &pack());
        assert_eq!(missing(&tr, &strings_of_output(&r)), Vec::<String>::new());
    }

    #[test]
    fn the_generated_test_texts_and_modes_print_in_dutch() {
        use crate::i18n::{ProjectTable, Translator, translate_output};
        let doc = Document::default();
        let mut f = SafetyFunction::new("Gate");
        f.stop_category = Some(1);
        f.stop_delay_s = Some(1.5);
        f.reset = "manual".into();
        f.spec = Some(novo_checks::safety_spec::Spec {
            modes: vec!["automatic".into(), "setup".into()],
            ..Default::default()
        });
        let pack = build(doc.project(), &[f]);
        let tr = Translator::new("nl", &ProjectTable::default());
        let out = translate_output(&safety_doc_report("t", &pack), &tr);
        let val = out.section("validation").unwrap().text_rows();
        for row in &val {
            // Detail and expected columns.
            for text in [&row[2], &row[3]] {
                assert!(
                    !text.starts_with("The ")
                        && !text.starts_with("Operate")
                        && !text.starts_with("Release")
                        && !text.starts_with("Measure"),
                    "untranslated: {text}"
                );
            }
        }
        assert!(
            val[0][3].contains("gecontroleerd tot stilstand"),
            "{:?}",
            val[0]
        );
        assert!(val[0][3].contains("1,5 s"), "{:?}", val[0]);
        let limits = out.section("requirement_limits").unwrap().text_rows();
        assert!(
            limits[0].iter().any(|c| c == "automatisch, instellen"),
            "{limits:?}"
        );
    }

    #[test]
    fn the_fault_test_texts_fill_their_patterns() {
        use crate::i18n::{ProjectTable, Translator};
        let tr = Translator::new("nl", &ProjectTable::default());
        for (en, nl) in [
            (
                "Contact 13 of -S1 stuck closed",
                "Contact 13 van -S1 blijft gesloten",
            ),
            ("Conductor open at -S1", "Draad onderbroken bij -S1"),
            (
                "-S1 line shorted to +24V",
                "Lijn van -S1 kortgesloten met +24V",
            ),
            (
                "Actuator -K1: coil stays on",
                "Actuator -K1: spoel blijft bekrachtigd",
            ),
            (
                "Operate -S1, -S2 while the machine runs",
                "Bedien -S1, -S2 terwijl de machine draait",
            ),
            (
                "Operate the trigger of the function while the machine runs",
                "Bedien de aanleiding van de functie terwijl de machine draait",
            ),
            ("Control supply +24V lost", "Stuurspanning +24V uitgevallen"),
            (
                "The function trips: the machine reaches its safe state (de-energise to trip).",
                "De functie schakelt uit: de machine bereikt de veilige toestand (spanningsloos uitschakelen).",
            ),
        ] {
            assert_eq!(tr.tr(en), nl);
        }
    }

    #[test]
    fn the_spec_findings_print_in_dutch() {
        use crate::i18n::{ProjectTable, Translator, translate_output};
        let tr = Translator::new("nl", &ProjectTable::default());
        for (en, nl) in [
            (
                "Gate: the hazard is not written",
                "Gate: het gevaar is niet beschreven",
            ),
            (
                "Gate: the design achieves PL below a but the spec requires PL d",
                "Gate: het ontwerp haalt PL onder a maar de specificatie eist PL d",
            ),
            (
                "Gate: the stop delay 2.5 s is longer than the 1.5 s allowed to standstill",
                "Gate: de stopvertraging 2,5 s is langer dan de 1,5 s die tot stilstand is toegestaan",
            ),
            (
                "Gate: the spec says manual reset, the function is set to auto",
                "Gate: de specificatie zegt handmatige reset, de functie staat op automatisch",
            ),
            (
                "Gate: output -K1 is in the spec but not in a actuator block of the function",
                "Gate: uitgang -K1 staat in de specificatie maar niet in een actorblok van de functie",
            ),
            (
                "Gate: -S1 is bound in a sensor block but not listed as input in the spec",
                "Gate: -S1 is gebonden in een sensorblok maar niet als ingang in de specificatie vermeld",
            ),
        ] {
            let mut sec = Section::new("n", "Notes", vec![Column::new("a", "About", 10.0)]);
            sec.push(vec![Cell::Text(en.into())], Vec::new());
            let out = ReportOutput {
                report: "t".into(),
                title: "Safety documentation".into(),
                revision: 0,
                sections: vec![sec],
            };
            let got = translate_output(&out, &tr);
            assert_eq!(got.sections[0].text_rows()[0][0], nl);
        }
        // An empty spec: every finding the program writes has a Dutch text.
        let doc = Document::default();
        let mut f = SafetyFunction::new("Gate");
        f.spec = Some(Default::default());
        let pack = build(doc.project(), &[f]);
        assert!(pack.spec_findings.len() >= 8);
        let out = translate_output(&safety_doc_report("t", &pack), &tr);
        for row in out.section("notes").unwrap().text_rows() {
            if row[0] == "Specificatie" {
                assert!(row[1].starts_with("Gate: "), "{row:?}");
                for w in ["is not", "no ", "the "] {
                    assert!(!row[1].contains(w), "untranslated: {row:?}");
                }
            }
        }
    }
}
