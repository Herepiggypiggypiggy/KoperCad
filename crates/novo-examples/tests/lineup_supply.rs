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

/// Every size of the planning ladder builds as a whole project: a switch of 2000 A or more once
/// failed on the wall entry for the trunking (hole above the limit). The largest size, 4000 A, is
/// reached with a diversity of 1.0 (about 39 drives of 37 kW and more; the wizard takes 0.1 to 1),
/// at the default 0.7 it would need 56, above the 48 feeders the generator takes in sections of three.
fn ladder_step(target_a: u32, drives: usize, diversity: f64) {
    // Drive feeders of 37 kW: about 1.26 A per kW at 0.7 diversity.
    let b = lineup_from_rows(
        &[FeederRow {
            starter: "drive".into(),
            ..row(drives, 37.0)
        }],
        &SupplyInput {
            diversity,
            ..supply()
        },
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
        ladder_step(target_a, drives, 0.7);
    }
}

/// The largest size (about 20 minutes in a debug build, so a test of its own that runs beside the others).
#[test]
fn the_4000_a_size_builds_as_a_whole_project() {
    ladder_step(4000, 44, 1.0);
}

/// The wire list and the wire production count the wires of the supply run in parallel: the shop
/// cuts three pieces of 150 mm2 per phase for a 630 A switch, not one.
#[test]
fn the_wire_list_and_the_production_show_the_parallel_count() {
    use novo_reports::Report;
    let (_, doc) = built(40);
    for out in [
        novo_reports::WireList.generate(doc.project()),
        novo_reports::WireCut.generate(doc.project()),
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
            .find(|l| l.contains("X0") && l.contains("Q0") && l.contains("150"))
            .unwrap_or_else(|| panic!("no X0 to Q0 line in {}: {csv}", out.report));
        assert!(
            line.contains("3 × 150") || line.contains(",3,"),
            "{}: {line}",
            out.report
        );
    }
}

/// The cut list says how many pieces: three of 150 mm2 per phase for a 630 A switch, with the total
/// counted that way.
#[test]
fn the_cut_list_counts_the_pieces_of_the_parallel_run() {
    use novo_reports::Report;
    let (_, doc) = built(40);
    let out = novo_reports::CutList::default().generate(doc.project());
    let csv = novo_reports::to_csv(
        &out,
        &novo_reports::CsvOptions {
            bom: false,
            ..Default::default()
        },
    );
    assert!(csv.contains("Qty"), "no Qty column in the cut list: {csv}");
    let line = csv
        .lines()
        .find(|l| l.contains("X0") && l.contains("Q0"))
        .unwrap_or_else(|| panic!("no X0 to Q0 wire in the cut list: {csv}"));
    assert!(line.contains(",3,"), "three pieces expected: {line}");
}

/// Busbar trunking is no wire to cut and no cable with cores: nothing in the cut list or the wire
/// production, and the cable list calls it what it is.
#[test]
fn trunking_is_no_wire_to_cut() {
    use novo_reports::Report;
    // 20 drives of 37 kW need the 1250 A switch, which is fed by trunking.
    let b = lineup_from_rows(
        &[FeederRow {
            starter: "drive".into(),
            ..row(20, 37.0)
        }],
        &supply(),
    )
    .unwrap();
    assert_eq!(b.lineup.incomer.rated_a, 1250, "{:?}", b.lineup.incomer);
    let spec = b.lineup.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    for out in [
        novo_reports::CutList::default().generate(doc.project()),
        novo_reports::WireCut.generate(doc.project()),
        novo_reports::WireList.generate(doc.project()),
    ] {
        let csv = novo_reports::to_csv(
            &out,
            &novo_reports::CsvOptions {
                bom: false,
                ..Default::default()
            },
        );
        assert!(
            !csv.lines().any(|l| l.contains("-W0")),
            "{}: trunking listed as wire: {csv}",
            out.report
        );
    }
    let cable = doc
        .project()
        .cables()
        .find(|c| c.tag.to_string().ends_with("-W0"))
        .unwrap();
    assert!(
        novo_cables::type_label(doc.project(), cable).starts_with("busbar trunking"),
        "{}",
        novo_cables::type_label(doc.project(), cable)
    );
}

/// The count is read the same way whether it is a float (a generator) or a whole number (typed in
/// the property sheet).
#[test]
fn the_parallel_count_reads_whole_numbers_and_floats() {
    use novo_core::{Properties, Value, parallel_count};
    let mut p = Properties::new();
    assert_eq!(parallel_count(&p), 1);
    p.insert("parallel".into(), Value::Int(4));
    assert_eq!(parallel_count(&p), 4);
    p.insert("parallel".into(), Value::Float(3.0));
    assert_eq!(parallel_count(&p), 3);
    p.insert("parallel".into(), Value::Int(0));
    assert_eq!(parallel_count(&p), 1);
    p.insert("parallel".into(), Value::Text("3".into()));
    assert_eq!(parallel_count(&p), 1);
}
