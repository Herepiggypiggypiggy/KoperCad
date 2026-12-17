//! The IEC 61439 assembly documents: rating plate and documentation,
//! short-circuit rating against the prospective current, built-in device
//! ratings, the design verification record (clause 10) and the routine
//! verification record per unit (clause 11).
//!
//! **Not a declaration of conformity.** The sheet states what was computed
//! (an estimate from entered and planning values) and what a person recorded.
//! The disclaimer is part of every report.

use novo_checks::Severity;
use novo_checks::assembly::analysis::Analysis;
use novo_checks::assembly::plate::DOCUMENTS;
use novo_checks::assembly::routine::{self, Item as RoutineItem};
use novo_checks::assembly::verification::{Outcome, Record, Status};

use crate::table::{Cell, Column, ReportOutput, Section};

/// Id of the report in exports.
pub const REPORT_ID: &str = "assembly_61439";

/// Printed in the notes section of every report.
pub const DISCLAIMER: &str = "Not a declaration of conformity. 'Calculated' lines are KoperCAD estimates from the drawing and entered values; 'Recorded' lines are statements of the named person. Table values (peak factors, dielectric test voltages) are KoperCAD's own copy: check them against the licensed edition of IEC 61439-1 before signing.";

/// One unit's routine record.
pub struct UnitRoutine<'a> {
    pub unit: String,
    pub rows: Vec<(&'static RoutineItem, Option<Record>)>,
    /// Rated operational voltage and assembly current, for the rule that
    /// allows the resistance measurement.
    pub un_v: Option<f64>,
    pub ina_a: Option<f64>,
    pub project_name: &'a str,
}

fn sev(s: Severity) -> &'static str {
    match s {
        Severity::Error => "Fails",
        Severity::Warning => "Check",
        Severity::Info => "Note",
    }
}

fn who(r: &Record) -> String {
    format!("{} {}", r.by, r.date).trim().to_string()
}

fn routine_status(
    item: &RoutineItem,
    r: Option<&Record>,
    allowed: Option<bool>,
) -> (String, String) {
    let Some(r) = r else {
        return ("Open".into(), String::new());
    };
    let mut note = r.note.clone();
    let mut low = false;
    if let ("dielectric", false) = (item.id, r.value.trim().is_empty()) {
        match routine::resistance_ok(&r.value) {
            Some(true) if allowed == Some(false) => {
                low = true;
                note = format!(
                    "the resistance measurement is allowed only up to 630 A and 500 V: do the dielectric test. {note}"
                )
            }
            Some(true) => {}
            Some(false) => {
                low = true;
                note = format!(
                    "{} measured is below {} MΩ. {note}",
                    r.value,
                    routine::MIN_INSULATION_MOHM
                )
            }
            None => note = format!("value '{}' is not a number. {note}", r.value),
        }
    }
    let gaps = r.gaps(false);
    let status = match (r.result, gaps.is_empty()) {
        (Outcome::Fail, _) => "Failed".to_string(),
        (_, false) => format!("Incomplete: {}", gaps.join(", ")),
        (Outcome::NotApplicable, _) => "Not applicable".into(),
        (Outcome::Pass, _) if low => "Value below minimum".into(),
        (Outcome::Pass, _) => "Passed".into(),
    };
    (status, note.trim().to_string())
}

/// The report.
pub fn assembly_report(a: &Analysis, units: &[UnitRoutine<'_>]) -> ReportOutput {
    let mut sections = Vec::new();

    let mut plate = Section::new(
        "plate",
        "Rating plate and technical data",
        vec![
            Column::new("what", "Item", 40.0),
            Column::new("value", "Value", 30.0),
            Column::new("clause", "Clause", 10.0),
            Column::new("src", "Source", 20.0),
        ],
    );
    for l in &a.plate.lines {
        plate.push(
            vec![
                l.label.into(),
                l.value.clone().into(),
                l.clause.into(),
                if l.from_default { "default" } else { "entered" }.into(),
            ],
            Vec::new(),
        );
    }
    for m in &a.plate.missing {
        plate.push(
            vec![
                (*m).into(),
                "MISSING".into(),
                "6.1".into(),
                "not entered".into(),
            ],
            Vec::new(),
        );
    }
    for p in &a.ratings_problems {
        plate.push(
            vec!["Problem".into(), p.clone().into(), Cell::Empty, Cell::Empty],
            Vec::new(),
        );
    }
    sections.push(plate);

    let mut docs = Section::new(
        "documents",
        "Documentation (clause 6.2)",
        vec![
            Column::new("doc", "Document", 50.0),
            Column::new("from", "Made by KoperCAD", 50.0),
        ],
    );
    for d in DOCUMENTS {
        docs.push(
            vec![d.title.into(), d.from.unwrap_or("no: supply it").into()],
            Vec::new(),
        );
    }
    sections.push(docs);

    let sc = &a.short_circuit;
    let mut s = Section::new(
        "short_circuit",
        "Short-circuit rating (10.11), calculated",
        vec![
            Column::new("what", "Item", 40.0),
            Column::new("value", "Value", 60.0),
        ],
    );
    let kv = |s: &mut Section, k: &str, v: String| s.push(vec![k.into(), v.into()], Vec::new());
    kv(
        &mut s,
        "Prospective current at the incoming terminals",
        sc.ik_ka
            .map_or("not entered".into(), |k| format!("{k} kA rms")),
    );
    if let (Some(n), Some(p)) = (sc.peak_factor, sc.peak_ka) {
        kv(
            &mut s,
            "Peak factor n and peak current",
            format!("{n}, {p:.1} kA"),
        );
    }
    kv(
        &mut s,
        "Covered by",
        match sc.covered_by {
            Some(novo_checks::assembly::short_circuit::Rated::Icw { ka, t_s }) => {
                format!("Icw {ka} kA for {t_s} s")
            }
            Some(novo_checks::assembly::short_circuit::Rated::Icc { ka }) => format!("Icc {ka} kA"),
            None => "no rating covers it".into(),
        },
    );
    if let Some(w) = &sc.exempt_why {
        kv(&mut s, "No verification needed because", w.clone());
    }
    for (sv, m) in &sc.findings {
        kv(&mut s, sev(*sv), m.clone());
    }
    sections.push(s);

    let mut dev = Section::new(
        "devices",
        "Built-in protective devices (10.6), calculated",
        vec![
            Column::new("tag", "Device", 13.0),
            Column::new("in", "In (A)", 6.0).right(),
            Column::new("icu", "Icu (kA)", 8.0).right(),
            Column::new("ics", "Ics (kA)", 8.0).right(),
            Column::new("ik", "Ik (kA)", 8.0).right(),
            Column::new("ik_min", "Ik min (kA)", 8.0).right(),
            Column::new("ik_earth", "Ik earth (kA)", 8.0).right(),
            Column::new("clear", "Earth fault clears (s)", 8.0).right(),
            Column::new("result", "Result", 8.0),
            Column::new("note", "Note", 25.0),
        ],
    );
    for r in &a.devices {
        let fs: Vec<_> = a
            .breaker_findings
            .iter()
            .filter(|f| f.tag == r.tag)
            .collect();
        let worst = fs.iter().map(|f| f.severity).min();
        dev.push(
            vec![
                r.tag.clone().into(),
                Cell::Number(r.rated_a),
                r.icu_ka.into(),
                r.ics_ka.into(),
                r.ik_ka.into(),
                r.ik_min_ka.into(),
                r.ik_earth_min_ka.into(),
                r.clear_s.filter(|t| t.is_finite()).into(),
                worst.map_or("OK", sev).into(),
                fs.iter()
                    .map(|f| f.message.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
                    .into(),
            ],
            Vec::new(),
        );
    }
    sections.push(dev);

    let mut ver = Section::new(
        "design",
        "Design verification (clause 10)",
        vec![
            Column::new("clause", "Clause", 7.0),
            Column::new("item", "Item", 28.0),
            Column::new("status", "Status", 14.0),
            Column::new("route", "Route", 10.0),
            Column::new("by", "By, date", 15.0),
            Column::new("ref", "Reference", 12.0),
            Column::new("note", "Calculated / note", 34.0),
        ],
    );
    for r in &a.design {
        let rec = r.record.as_ref();
        let mut note = r
            .evidence
            .as_ref()
            .map(|e| e.text.clone())
            .unwrap_or_default();
        if let Some(rc) = rec.filter(|rc| !rc.note.is_empty()) {
            note = format!("{note} {}", rc.note).trim().to_string();
        }
        if !r.gaps.is_empty() {
            note = format!("lacks {}. {note}", r.gaps.join(", "));
        }
        ver.push(
            vec![
                r.item.clause.into(),
                r.item.title.into(),
                r.status.label().into(),
                rec.and_then(|x| x.route).map_or("", |x| x.key()).into(),
                rec.map(who).into(),
                rec.map(|x| x.reference.clone()).into(),
                note.into(),
            ],
            Vec::new(),
        );
    }
    sections.push(ver);

    for u in units {
        let mut s = Section::new(
            &format!("routine_{}", u.unit),
            &format!("Routine verification (clause 11), unit {}", u.unit),
            vec![
                Column::new("clause", "Clause", 8.0),
                Column::new("item", "Item", 34.0),
                Column::new("status", "Status", 16.0),
                Column::new("value", "Value", 10.0),
                Column::new("by", "By, date", 14.0),
                Column::new("note", "Note", 18.0),
            ],
        );
        for (item, r) in &u.rows {
            let (status, note) = routine_status(
                item,
                r.as_ref(),
                routine::resistance_alternative_allowed(u.ina_a, u.un_v),
            );
            s.push(
                vec![
                    item.clause.into(),
                    item.title.into(),
                    status.into(),
                    r.as_ref().map(|r| r.value.clone()).into(),
                    r.as_ref().map(who).into(),
                    note.into(),
                ],
                Vec::new(),
            );
        }
        sections.push(s);
    }

    let mut notes = Section::new(
        "notes",
        "Notes",
        vec![
            Column::new("about", "About", 20.0),
            Column::new("note", "Note", 80.0),
        ],
    );
    notes.push(vec!["Summary".into(), summary(a).into()], Vec::new());
    notes.push(
        vec![
            "10.11 also needs no verification".into(),
            novo_checks::assembly::short_circuit::OTHER_EXEMPTIONS.into(),
        ],
        Vec::new(),
    );
    notes.push(vec!["Disclaimer".into(), DISCLAIMER.into()], Vec::new());
    sections.push(notes);

    ReportOutput {
        report: REPORT_ID.into(),
        title: "IEC 61439 assembly documents".into(),
        revision: 0,
        sections,
    }
}

fn summary(a: &Analysis) -> String {
    let n = |s: Status| a.design.iter().filter(|r| r.status == s).count();
    format!(
        "Design verification: {} recorded, {} not applicable, {} calculated only, {} open or incomplete, {} failed.",
        n(Status::Recorded),
        n(Status::NotApplicable),
        n(Status::Calculated),
        n(Status::Open) + n(Status::Incomplete),
        n(Status::Failed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_checks::assembly::analysis::analyse;
    use novo_checks::assembly::store::routine_key;
    use novo_core::{Document, Value};

    #[test]
    fn the_sheet_has_every_section_and_the_disclaimer() {
        let mut doc = Document::default();
        doc.transact("info", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert("assembly.maker".into(), Value::Text("KoperVonk".into()));
                i.properties
                    .insert("assembly.un".into(), Value::Text("400".into()));
                i.properties.insert(
                    routine_key("7", "dielectric"),
                    Value::Text("|J|2026-12-07||pass|0.2 MΩ|".into()),
                );
            })
        })
        .unwrap();
        let p = doc.project();
        let a = analyse(p, None);
        let units = vec![UnitRoutine {
            unit: "7".into(),
            rows: novo_checks::assembly::analysis::routine_rows(p, "7"),
            un_v: a.ratings.number("un"),
            ina_a: None,
            project_name: "t",
        }];
        let r = assembly_report(&a, &units);
        let keys: Vec<_> = r.sections.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "plate",
                "documents",
                "short_circuit",
                "devices",
                "design",
                "routine_7",
                "notes"
            ]
        );
        assert_eq!(r.section("design").unwrap().rows.len(), 11);
        // 0.2 MΩ is below the 1 MΩ minimum: the sheet says so.
        let routine = r.section("routine_7").unwrap().text_rows();
        let row = routine
            .iter()
            .find(|r| r[1].contains("Dielectric"))
            .unwrap();
        assert_eq!(row[2], "Value below minimum");
        assert!(row[5].contains("below 1 MΩ"), "{row:?}");
        let notes = r.section("notes").unwrap().text_rows();
        assert!(notes.iter().any(|n| n[1].contains("Not a declaration")));
        let plate = r.section("plate").unwrap().text_rows();
        assert!(
            plate
                .iter()
                .any(|p| p[0].contains("Serial") && p[1] == "MISSING")
        );
        assert!(plate.iter().any(|p| p[1] == "400 V" && p[3] == "entered"));
    }
}
