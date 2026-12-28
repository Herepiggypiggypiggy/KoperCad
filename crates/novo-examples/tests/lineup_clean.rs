//! A generated lineup must raise no warnings of its own checks.

use novo_core::Document;
use novo_examples::lineup::{FeederRow, SupplyInput, lineup_from_rows};

fn row(name: &str, count: usize, kw: f64, starter: &str, spare: bool, section: &str) -> FeederRow {
    FeederRow {
        name: name.into(),
        count,
        power_kw: kw,
        starter: starter.into(),
        control: "local".into(),
        length_m: 30.0,
        heater: false,
        spare,
        section: section.into(),
    }
}

fn supply() -> SupplyInput {
    SupplyInput {
        id: "walk".into(),
        name: "Walk lineup".into(),
        plant: "=WLK".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    }
}

fn warnings(rows: &[FeederRow]) -> Vec<String> {
    let built = lineup_from_rows(rows, &supply()).unwrap();
    let spec = built.lineup.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    // As the app does: the sizing pass runs on every lineup it creates.
    novo_examples::calc_inputs::complete(&mut doc).unwrap();
    let project = doc.project();
    novo_reports::issues::open(project)
        .iter()
        .map(|f| {
            let place =
                f.at.iter()
                    .find_map(|a| match a {
                        novo_core::AnyId::Structure(id) => project
                            .structures()
                            .find(|s| s.id == *id)
                            .map(|s| s.tag.to_string()),
                        _ => None,
                    })
                    .unwrap_or_default();
            format!("{:?} {:?} {} {place}", f.severity, f.kind, f.message)
        })
        .collect()
}

/// The lineup of the product walk: 68 motors from 4 to 37 kW on every starter type, spare places
/// among them. A generated lineup must raise no warning of the project check (PW-A-005, 010, 011).
#[test]
fn a_generated_lineup_of_68_motors_has_no_warnings() {
    let rows = vec![
        row("Fan", 20, 4.0, "dol", false, ""),
        row("Pump", 12, 15.0, "drive", false, ""),
        row("Mill", 4, 37.0, "dol", false, ""),
        row("Crusher", 4, 30.0, "soft", false, ""),
        row("Mixer", 4, 11.0, "star-delta", false, ""),
        row("Hoist", 8, 11.0, "reversing", false, ""),
        row("Feeder", 16, 7.5, "drive", false, ""),
        row("Spare", 4, 11.0, "dol", true, ""),
    ];
    let loud: Vec<String> = warnings(&rows)
        .into_iter()
        .filter(|w| !w.starts_with("Info"))
        .collect();
    assert_eq!(loud, Vec::<String>::new());
}

/// A supply above the rating of the incoming switch is said at Create.
#[test]
fn an_incomer_under_the_supply_rating_is_said_at_create() {
    let mut s = supply();
    s.short_circuit_ka = 100.0;
    // 20 pumps of 11 kW: about 277 A, so the 400 A main switch, whose maker value is 13 kA.
    let big = vec![row("Pump", 20, 11.0, "dol", false, "")];
    let built_big = lineup_from_rows(&big, &s).unwrap();
    assert!(
        built_big
            .notes
            .iter()
            .any(|n| n.contains("does not withstand the supply")),
        "{:?}",
        built_big.notes
    );
}

/// A lineup with no section names gets the automatic names "Section 1", "Section 2"; the check
/// and the notes name them once, not "Section Section 1" (PW-B-234), and the busbar is one size.
#[test]
fn automatic_section_names_are_not_prefixed_twice() {
    let rows = vec![row("Pump", 14, 7.5, "dol", false, "")];
    let got = lineup_from_rows(&rows, &supply()).unwrap();
    let report = got.config.report(None);
    assert!(report.contains("Section 1:"), "{report}");
    assert!(!report.contains("Section Section"), "{report}");
    for note in &got.notes {
        assert!(!note.contains("Section Section"), "{note}");
    }
    assert!(
        novo_examples::lineup::BUSBAR_REFERENCES
            .iter()
            .all(|r| r.source.contains("250 A")),
        "the busbar reference names the size the sections are planned with"
    );
}

/// Star-delta feeders fit two to a power page (their power column is wider than a plain
/// feeder's), so 30 of them need 15 power pages, not 30 (PW-B-237); the lineup stays clean.
#[test]
fn star_delta_feeders_share_power_pages() {
    let rows = vec![row("Pump", 30, 11.0, "star-delta", false, "")];
    let built = lineup_from_rows(&rows, &supply()).unwrap();
    let spec = built.lineup.build_spec().unwrap();
    let power = spec
        .example
        .pages
        .iter()
        .filter(|p| p.title.contains(": power "))
        .count();
    let control = spec
        .example
        .pages
        .iter()
        .filter(|p| p.title.contains(": control "))
        .count();
    // Sections of 8 feeders: 4 sections (8, 8, 8, 6) → 4 + 4 + 4 + 3 power pages.
    assert_eq!(
        power,
        15,
        "{:?}",
        spec.example
            .pages
            .iter()
            .map(|p| &p.title)
            .collect::<Vec<_>>()
    );
    assert_eq!(control, 30);
    let loud: Vec<String> = warnings(&rows)
        .into_iter()
        .filter(|w| !w.starts_with("Info"))
        .collect();
    assert_eq!(loud, Vec::<String>::new());
}
