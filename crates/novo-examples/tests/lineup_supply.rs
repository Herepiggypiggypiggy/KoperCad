//! The supply of a lineup above a 400 A main switch: the real number of cables in parallel, or
//! busbar trunking where parallel cables make no sense (PW review RR-4129-1).

use novo_core::Document;
use novo_examples::lineup::{FeederRow, SupplyInput, lineup_from_rows};

fn row(count: usize, kw: f64) -> FeederRow {
    FeederRow {
        name: "Pump".into(),
        count,
        power_kw: kw,
        starter: "dol".into(),
        control: "local".into(),
        length_m: 30.0,
        heater: false,
        spare: false,
        section: String::new(),
    }
}

fn supply() -> SupplyInput {
    SupplyInput {
        id: "par".into(),
        name: "Parallel supply".into(),
        plant: "=PAR".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    }
}

fn built(count: usize) -> (novo_examples::lineup::FromRows, Document) {
    let b = lineup_from_rows(&[row(count, 7.5)], &supply()).unwrap();
    let spec = b.lineup.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    (b, doc)
}

#[test]
fn a_630_a_supply_carries_three_cables_in_the_cable_list_and_the_bill() {
    // 24 x 7.5 kW needs the 400 A switch; 40 of them need the 630 A one.
    let (b, doc) = built(40);
    assert_eq!(b.lineup.incomer.rated_a, 630, "{:?}", b.lineup.incomer);
    assert_eq!(b.lineup.incomer.parallel(), 3);
    let cable = doc
        .project()
        .cables()
        .find(|c| c.tag.to_string().ends_with("-W0"))
        .expect("the supply cable");
    // The run is 12 m; the three cables are on the cable (`parallel`), on the phase wires (the
    // calculations divide the impedance by it) and the bill carries 36 m.
    assert_eq!(
        cable.properties.get("parallel"),
        Some(&novo_core::Value::Float(3.0))
    );
    let wires = doc
        .project()
        .wires()
        .filter(|w| w.properties.contains_key("parallel"))
        .count();
    assert_eq!(
        wires, 9,
        "three phases before X0, from X0 to Q0 and behind Q0"
    );
    use novo_reports::Report;
    // Both cable reports say three cables, not one of 36 m.
    for out in [
        novo_reports::CableSchedule.generate(doc.project()),
        novo_reports::CableDiagram.generate(doc.project()),
    ] {
        let csv = novo_reports::to_csv(
            &out,
            &novo_reports::CsvOptions {
                bom: false,
                ..Default::default()
            },
        );
        let line = csv
            .lines()
            .find(|l| l.contains("-W0"))
            .unwrap_or_else(|| panic!("no supply cable in {}: {csv}", out.report));
        assert!(
            line.contains("3 × CABLE-5G150") || line.contains("3 × "),
            "{}: {line}",
            out.report
        );
        assert!(
            line.contains("12"),
            "{}: the run is 12 m: {line}",
            out.report
        );
    }
    let out = novo_reports::BillOfMaterials.generate(doc.project());
    let csv = novo_reports::to_csv(
        &out,
        &novo_reports::CsvOptions {
            bom: false,
            ..Default::default()
        },
    );
    let line = csv
        .lines()
        .find(|l| l.contains("CABLE-5G150"))
        .unwrap_or_else(|| panic!("no 5G150 line in the bill: {csv}"));
    assert!(line.contains("36"), "the bill carries 36 m: {line}");
    assert_eq!(cable.length_m, Some(12.0));
    // The three cables pass the wall in one opening that holds the circle around them: 2.155 times one
    // cable (54.6 mm for the 5G150), so at least 117.7 mm, not the 105 mm of the square-root rule.
    let tag = cable.tag.to_string();
    let hole = doc
        .project()
        .structures()
        .flat_map(|s| novo_routing::entry::entries(doc.project(), s.id).0)
        .find(|e| e.cables.contains(&tag))
        .map(|e| e.size.hole_mm())
        .expect("the supply cable has an entry");
    assert!(
        hole >= 117.7,
        "the bundle needs 117.7 mm, the hole is {hole}"
    );
    assert!(
        cable.description.contains("3 cables in parallel"),
        "{}",
        cable.description
    );
    // One cable's cross-section is on the cores; the count is in the `parallel` property and the description.
    assert!(
        cable
            .cores
            .iter()
            .all(|c| c.cross_section_mm2 == Some(150.0)),
        "{:?}",
        cable.cores
    );
    assert!(
        b.notes.iter().any(|n| n.contains("3 cables 5G150")),
        "{:?}",
        b.notes
    );
}

#[test]
fn a_supply_that_would_need_many_cables_is_busbar_trunking() {
    // 90 x 7.5 kW: about 850 A, the 1250 A switch; five cables are not a sensible supply.
    let (b, doc) = built(90);
    assert_eq!(b.lineup.incomer.rated_a, 1250, "{:?}", b.lineup.incomer);
    assert_eq!(b.lineup.incomer.cable, "BUSDUCT-1250A");
    assert_eq!(b.lineup.incomer.parallel(), 1);
    let cable = doc
        .project()
        .cables()
        .find(|c| c.tag.to_string().ends_with("-W0"))
        .expect("the supply run");
    assert_eq!(cable.length_m, Some(12.0));
    assert!(
        cable.description.contains("busbar trunking"),
        "{}",
        cable.description
    );
    // No cores to size, no gland to fit.
    assert!(cable.cores.iter().all(|c| c.cross_section_mm2.is_none()));
    // The wall gets a plain hole for the run, so the entry check has nothing to say.
    let mut doc = doc;
    novo_examples::calc_inputs::complete(&mut doc).unwrap();
    let issues = novo_reports::issues::open(doc.project());
    assert!(
        issues
            .iter()
            .all(|f| !format!("{f:?}").contains("CableEntry")),
        "{issues:?}"
    );
    assert!(
        b.notes.iter().any(|n| n.contains("busbar trunking 1250 A")),
        "{:?}",
        b.notes
    );
}

#[test]
fn a_400_a_supply_stays_one_cable() {
    let (b, doc) = built(24);
    assert_eq!(b.lineup.incomer.rated_a, 400);
    assert_eq!(b.lineup.incomer.parallel(), 1);
    let cable = doc
        .project()
        .cables()
        .find(|c| c.tag.to_string().ends_with("-W0"))
        .unwrap();
    assert_eq!(cable.length_m, Some(12.0));
}

/// Every reachable size of the planning ladder (4000 A needs 56 drives of 37 kW, above the 48 feeders
/// the generator takes) builds as a whole project: a switch of 2000 A or more once
/// failed on the wall entry for the trunking (hole above the limit).
#[test]
fn the_ladder_builds_as_whole_projects_with_a_clean_supply() {
    for (target_a, drives) in [
        (630_u32, 10_usize),
        (800, 12),
        (1000, 16),
        (1250, 20),
        (1600, 26),
        (2000, 32),
        (2500, 40),
        (3200, 48),
    ] {
        // Drive feeders of 37 kW: about 1.26 A per kW at 0.7 diversity.
        let b = lineup_from_rows(
            &[FeederRow {
                starter: "drive".into(),
                ..row(drives, 37.0)
            }],
            &supply(),
        )
        .unwrap_or_else(|e| panic!("{target_a} A: {e:?}"));
        assert!(
            b.lineup.incomer.rated_a == target_a,
            "{target_a}: {:?}",
            b.lineup.incomer
        );
        let spec = b.lineup.build_spec().unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec)
            .unwrap_or_else(|e| panic!("{} A does not build: {e:?}", b.lineup.incomer.rated_a));
        novo_examples::calc_inputs::complete(&mut doc).unwrap();
        let issues = novo_reports::issues::open(doc.project());
        assert!(
            issues
                .iter()
                .all(|f| !format!("{f:?}").contains("CableEntry")),
            "{} A: {issues:?}",
            b.lineup.incomer.rated_a
        );
    }
}
