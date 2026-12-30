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

/// The order number of the block of each terminal named `name` on the strips of a lineup built
/// from `rows`: the terminal's own part, else its strip's part for the kind.
fn blocks_of(rows: &[FeederRow], name: &str) -> Vec<Option<String>> {
    let built = lineup_from_rows(rows, &supply()).unwrap();
    let spec = built.lineup.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let mut out = Vec::new();
    for strip in project.devices().filter(|d| d.tag.letter_code() == "X") {
        for t in project.terminals_of_strip(strip.id) {
            if t.name != name {
                continue;
            }
            let part = t.part.or_else(|| {
                let key = novo_terminals::strip_part_key(t.kind);
                match strip.properties.get(&key) {
                    Some(novo_core::Value::Int(i)) => Some(novo_core::PartId(*i as _)),
                    _ => None,
                }
            });
            out.push(
                part.and_then(|p| project.part(p))
                    .map(|p| p.order_number.clone()),
            );
        }
    }
    out
}

/// Every terminal of a generated lineup holds its cable and its current: a 15 kW feeder (32 A
/// breaker, 10 mm2 or more) is not on the UT 2,5 the small feeders use, and a 400 A incomer with
/// a 120 mm2 cable has no block at all (no block of the catalogue holds it).
#[test]
fn lineup_terminals_fit_their_cable_and_current() {
    // 2.2 kW stays on the standard block.
    let small = blocks_of(&[row("Fan", 1, 2.2, "dol", false, "")], "1U");
    assert!(
        small.iter().all(|o| o.as_deref() == Some("3044076")),
        "{small:?}"
    );
    // 15 kW takes a larger one.
    let big = blocks_of(&[row("Mixer", 1, 15.0, "dol", false, "")], "1U");
    assert!(
        big.iter()
            .all(|o| o.is_some() && o.as_deref() != Some("3044076")),
        "{big:?}"
    );
    // 30 motors need the 400 A incomer: no block holds its 120 mm2 cable.
    let rows: Vec<FeederRow> = (0..30)
        .map(|i| row(&format!("M{i}"), 1, 11.0, "dol", false, ""))
        .collect();
    let supply = blocks_of(&rows, "L1");
    assert!(supply.iter().any(|o| o.is_none()), "{supply:?}");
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

/// The incoming-supply problem is marked on the main switch (-Q0), not on the 6 A control supply
/// breaker (-Q10), in a lineup of sections and in a one-enclosure lineup (PW-B-279).
#[test]
fn the_incoming_problem_is_marked_on_the_main_switch() {
    use novo_core::Value;
    for rows in [
        vec![row("Pump", 24, 7.5, "dol", false, "")],
        vec![row("Fan", 3, 2.2, "dol", false, "")],
    ] {
        let built = lineup_from_rows(&rows, &supply()).unwrap();
        let tag = built
            .config
            .incoming_pairs()
            .into_iter()
            .find_map(|(k, v)| match (k.as_str(), v) {
                ("incoming.device", Value::Text(t)) => Some(t),
                _ => None,
            })
            .unwrap();
        let spec = built.lineup.build_spec().unwrap();
        let device = spec
            .devices
            .devices
            .iter()
            .find(|d| d.tag.ends_with(&format!("-{tag}")))
            .unwrap_or_else(|| panic!("no device -{tag}"));
        assert!(
            device.description.starts_with("Main switch"),
            "-{tag} is {}",
            device.description
        );
    }
}
