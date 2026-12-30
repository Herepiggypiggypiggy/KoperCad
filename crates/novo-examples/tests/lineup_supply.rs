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
    // The three cables are 36 m of 5G150 in total, not 12 m, and the list says so.
    assert_eq!(cable.length_m, Some(36.0));
    assert!(
        cable.description.contains("3 cables in parallel"),
        "{}",
        cable.description
    );
    // One cable's cross-section is on the cores; the count is in the length and the description.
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
