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
    for (k, v) in [
        ("Project", project_name),
        ("Standards followed", STANDARDS),
        ("Status of the pack", pack.overall()),
    ] {
        cover.push(vec![k.into(), text(v)], Vec::new());
    }
    sections.push(cover);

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
        assert_eq!(keys, ["cover", "calculation", "notes"]);
        assert_eq!(r.section("calculation").unwrap().rows.len(), 1);
        let notes = r.section("notes").unwrap().text_rows();
        assert!(notes.iter().any(|n| n[1].contains("Not a certification")));
        assert!(notes.iter().any(|n| n[1] == "Door: not rated yet"));
    }

    #[test]
    fn every_fixed_text_of_the_sheet_has_a_dutch_entry() {
        use crate::i18n::{ProjectTable, Translator, missing, strings_of_output};
        let tr = Translator::new("nl", &ProjectTable::default());
        let r = safety_doc_report("t", &pack());
        assert_eq!(missing(&tr, &strings_of_output(&r)), Vec::<String>::new());
    }
}
