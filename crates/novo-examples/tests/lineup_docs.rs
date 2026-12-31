//! The lineup documents read the feeders of a generated lineup back out of the project.

use novo_core::{Document, Project};
use novo_reports::lineup_docs::{self, Starter};

/// The answers the app keeps in the project after Create lineup.
fn keep(doc: &mut Document, config: &novo_examples::lineup::LineupConfig) {
    doc.transact("keep", |tx| {
        for (k, v) in config.to_pairs() {
            novo_checks::standards::set_info_property(
                tx,
                &format!("mcc.config.{k}"),
                Some(v.into()),
            )?;
        }
        Ok(())
    })
    .unwrap();
}

fn built(spec: novo_examples::spec::Spec) -> Document {
    let mut doc = Document::new(Project::default());
    novo_examples::build::build_spec(&mut doc, &spec).expect("builds");
    doc
}

#[test]
fn the_hall_documents_list_every_feeder_once() {
    let doc = built(novo_examples::lineup::hall().build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    assert_eq!(f.len(), 21);
    assert_eq!(f.iter().filter(|f| f.starter == Starter::Drive).count(), 10);
    assert_eq!(f[0].name, "Conveyor 1");
    assert_eq!(f[0].motor_kw, Some(2.2));
    assert_eq!(f[0].setting, "3.5-5 A");
    assert_eq!(f[0].cable_m, Some(30.0));
    // The extraction fans state what their breakers are set to.
    let setting = |name: &str| {
        let feeder = f.iter().find(|f| f.name == name);
        feeder.map(|f| f.setting.clone()).unwrap_or_default()
    };
    assert_eq!(setting("Extraction fan 1"), "7-10 A, set 8.5 A");
    let docs = lineup_docs::lineup_documents(doc.project());
    assert_eq!(docs.len(), 5);
    assert_eq!(docs[0].sections[0].rows.len(), 21);
    let total = docs[1].sections[0].rows.last().unwrap();
    assert_eq!(total.cells[2], novo_reports::Cell::Int(21));
}

#[test]
fn the_process_site_documents_split_by_section_and_find_star_delta() {
    let doc = built(novo_examples::lineup::process_site().build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    assert_eq!(f.len(), 51);
    assert_eq!(
        f.iter().filter(|f| f.starter == Starter::StarDelta).count(),
        3
    );
    let docs = lineup_docs::lineup_documents(doc.project());
    // Seven feeder sections of eight and the compressor section, plus the total row.
    assert!(docs[1].sections[0].rows.len() >= 9);
}

#[test]
fn a_project_without_feeders_has_no_documents() {
    assert!(lineup_docs::lineup_documents(&Project::default()).is_empty());
}

fn row(
    name: &str,
    count: usize,
    kw: f64,
    starter: &str,
    section: &str,
) -> novo_examples::lineup::FeederRow {
    novo_examples::lineup::FeederRow {
        name: name.into(),
        count,
        power_kw: kw,
        starter: starter.into(),
        control: "local".into(),
        length_m: 30.0,
        heater: false,
        spare: false,
        section: section.into(),
    }
}

#[test]
fn the_exported_schedule_reads_back_as_the_rows_it_came_from() {
    let rows = vec![
        row("Pump", 3, 2.2, "drive", "Pumps"),
        row("Fan", 2, 4.0, "dol", "Fans"),
    ];
    let supply = novo_examples::lineup::SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let made = novo_examples::lineup::lineup_from_rows(&rows, &supply).unwrap();
    let mut doc = built(made.lineup.build_spec().unwrap());
    keep(&mut doc, &made.config);
    let f = lineup_docs::feeders(doc.project());
    let sheet = lineup_docs::feeder_schedule(&f);
    let bytes = novo_reports::xlsx_bytes(&[&sheet]).unwrap();
    let table = lineup_docs::read_table(&bytes).unwrap();
    let back = novo_examples::lineup::feeder_rows_from_table(&table).unwrap();
    // Everything the user typed comes back, section titles included.
    assert_eq!(back, rows);
}

#[test]
fn a_csv_table_reads_and_a_bad_one_is_refused_in_words() {
    let csv = "Section;Feeder;Starter;Motor kW;Cable m\nA;Belt 1;Direct on line;4;20\nA;Belt 2;Direct on line;4;20\n";
    let table = lineup_docs::read_table(csv.as_bytes()).unwrap();
    let rows = novo_examples::lineup::feeder_rows_from_table(&table).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].name.as_str(), rows[0].count), ("Belt", 2));
    let bad = lineup_docs::read_table(b"Feeder;Starter;Motor kW\nX;Warp drive;1\n").unwrap();
    let err = novo_examples::lineup::feeder_rows_from_table(&bad).unwrap_err();
    assert!(err.0.contains("unknown starter"), "{}", err.0);
}

#[test]
fn a_one_enclosure_lineup_comes_back_as_one_enclosure() {
    let rows = vec![
        row("Belt", 2, 4.0, "dol", ""),
        row("Pump", 2, 2.2, "drive", ""),
    ];
    let supply = novo_examples::lineup::SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let made = novo_examples::lineup::lineup_from_rows(&rows, &supply).unwrap();
    let doc = built(made.lineup.build_spec().unwrap());
    let sheet = lineup_docs::feeder_schedule(&lineup_docs::feeders(doc.project()));
    let table = lineup_docs::read_table(&novo_reports::xlsx_bytes(&[&sheet]).unwrap()).unwrap();
    assert_eq!(
        novo_examples::lineup::feeder_rows_from_table(&table).unwrap(),
        rows
    );
}

#[test]
fn the_documents_include_test_records_and_the_busbar_schedule() {
    let rows = vec![
        row("Pump", 3, 2.2, "drive", "Pumps"),
        row("Fan", 2, 4.0, "dol", "Fans"),
    ];
    let supply = novo_examples::lineup::SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let made = novo_examples::lineup::lineup_from_rows(&rows, &supply).unwrap();
    let mut doc = built(made.lineup.build_spec().unwrap());
    // Without kept answers there is no busbar schedule.
    assert_eq!(novo_examples::lineup::documents(doc.project()).len(), 5);
    keep(&mut doc, &made.config);
    let docs = novo_examples::lineup::documents(doc.project());
    assert_eq!(docs.len(), 6);
    let records = &docs[4].sections[0];
    let items = novo_checks::assembly::routine::ITEMS.len();
    assert_eq!(records.rows.len(), 2 * items, "every section is a unit");
    assert!(
        records.rows.iter().all(|r| r.cells[5].is_empty()),
        "nothing recorded yet"
    );
    let bus = &docs[5].sections[0];
    assert_eq!(bus.rows.len(), 2);
    assert_eq!(bus.text_rows()[0][0], "Pumps");
}

#[test]
fn rebalancing_evens_out_the_sections_and_never_makes_them_worse() {
    use novo_examples::lineup::rebalance;
    // All the big motors in one section.
    let rows = vec![
        row("Mill", 4, 7.5, "drive", "A"),
        row("Pump", 4, 2.2, "drive", "B"),
    ];
    let r = rebalance(&rows).unwrap();
    assert_eq!(r.before[0].kw, 30.0);
    assert_eq!(r.before[1].kw, 8.8);
    let spread = |l: &[novo_examples::lineup::SectionLoad]| {
        l.iter().map(|s| s.kw).fold(0.0, f64::max) - l.iter().map(|s| s.kw).fold(f64::MAX, f64::min)
    };
    assert!(spread(&r.after) < spread(&r.before));
    assert_eq!(r.rows.len(), 8, "every feeder keeps its place in the list");
    assert!(r.after.iter().all(|s| s.feeders <= 8));
    // Already balanced: nothing gets worse.
    let again = rebalance(&r.rows).unwrap();
    assert!(
        again.after.iter().map(|s| s.kw).fold(0.0, f64::max)
            <= r.after.iter().map(|s| s.kw).fold(0.0, f64::max) + 1e-9
    );
    // One enclosure: refused in words.
    let one = vec![row("Fan", 2, 4.0, "dol", "")];
    assert!(rebalance(&one).unwrap_err().0.contains("one enclosure"));
}

#[test]
fn unit_data_sheets_give_each_unit_its_facts_with_their_basis() {
    let doc = built(novo_examples::lineup::hall().build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    let sheet = lineup_docs::unit_data_sheets(&f);
    let rows = &sheet.sections[0].rows;
    let first = f[0].breaker_tag.clone();
    let mine: Vec<Vec<String>> = rows
        .iter()
        .map(|r| r.cells.iter().map(ToString::to_string).collect::<Vec<_>>())
        .filter(|c| c[0] == first)
        .collect();
    let item = |name: &str| {
        mine.iter()
            .find(|c| c[2] == name)
            .unwrap_or_else(|| panic!("{name} in {mine:?}"))
    };
    assert_eq!(item("Motor power")[3], "2.2");
    assert_eq!(item("Motor power")[5], "part");
    assert_eq!(item("Setting range")[3], "3.5-5 A");
    assert_eq!(item("Cable length")[3], "30");
    // The module size is our planning step and says so.
    assert_eq!(
        item("Module size if the unit is withdrawable")[3],
        "Quarter module"
    );
    assert_eq!(
        item("Module size if the unit is withdrawable")[5],
        "estimate"
    );
    // A blank fact is left out rather than guessed.
    assert!(mine.iter().all(|c| !c[3].is_empty()));
    assert_eq!(lineup_docs::module_for_kw(7.5), "Quarter module");
    assert_eq!(lineup_docs::module_for_kw(7.6), "Half module");
    assert_eq!(lineup_docs::module_for_kw(200.1), "Triple module");
}

#[test]
fn the_summed_power_loss_of_a_unit_is_printed_to_a_tenth_of_a_watt() {
    // A reversing feeder sums three parts (3.0 + 1.98 + 1.98 W): not 6.960000000000001.
    let rows = vec![row("Gate", 1, 2.2, "reversing", "Gates")];
    let supply = novo_examples::lineup::SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let made = novo_examples::lineup::lineup_from_rows(&rows, &supply).unwrap();
    let doc = built(made.lineup.build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    let sheet = lineup_docs::unit_data_sheets(&f);
    let losses: Vec<String> = sheet.sections[0]
        .rows
        .iter()
        .map(|r| r.cells.iter().map(ToString::to_string).collect::<Vec<_>>())
        .filter(|c| c[2] == "Power loss of the parts that state one")
        .map(|c| c[3].clone())
        .collect();
    assert!(!losses.is_empty());
    for l in &losses {
        let x: f64 = l.parse().unwrap();
        assert_eq!(l, &format!("{}", (x * 10.0).round() / 10.0), "{l}");
        assert!(l.len() <= 6, "{l}");
    }
}

#[test]
fn above_a_hundred_feeders_a_main_contactor_is_not_taken_for_a_second_one() {
    // Feeder 11 is direct on line: its contactor is K11. Feeders 111 and 112 have their own motor
    // protection, so K111 and K112 are their main contactors, not a star-delta pair of feeder 11.
    use novo_core::DeviceTag;
    let mut doc = Document::new(Project::default());
    doc.transact("devices", |tx| {
        for n in [11, 111, 112] {
            tx.add_device(
                DeviceTag::parse(&format!("=MCC-Q{n}")).unwrap(),
                format!("Pump {n} motor protection"),
            )?;
            tx.add_device(
                DeviceTag::parse(&format!("=MCC-K{n}")).unwrap(),
                "Contactor",
            )?;
        }
        Ok(())
    })
    .unwrap();
    let f = lineup_docs::feeders(doc.project());
    assert_eq!(f.len(), 3);
    assert!(
        f.iter().all(|f| f.starter == Starter::DirectOnLine),
        "{:?}",
        f.iter().map(|f| (&f.name, f.starter)).collect::<Vec<_>>()
    );
}

#[test]
fn a_built_lineup_gets_a_tour_with_a_stop_per_section() {
    let rows = vec![
        row("Pump", 3, 2.2, "drive", "Pumps"),
        row("Fan", 2, 4.0, "dol", "Fans"),
    ];
    let supply = novo_examples::lineup::SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let made = novo_examples::lineup::lineup_from_rows(&rows, &supply).unwrap();
    let doc = built(made.lineup.build_spec().unwrap());
    let stops = novo_examples::lineup::tour::plan_for_project(
        doc.project(),
        35f32.to_radians(),
        16.0 / 9.0,
    )
    .expect("a lineup of several sections");
    let sections = novo_scene3d::build::model::sections(doc.project()).len();
    assert!(sections >= 3, "incomer and two feeder sections");
    assert_eq!(stops.len(), sections + 1);
    assert!(stops[1..].iter().all(|s| s.open_door.is_some()));
    // One enclosure has no lineup to tour: two small rows without section names make one.
    let small = vec![
        row("Pump", 1, 2.2, "drive", ""),
        row("Fan", 1, 4.0, "dol", ""),
    ];
    let made = novo_examples::lineup::lineup_from_rows(&small, &supply).unwrap();
    let one = built(made.lineup.build_spec().unwrap());
    assert_eq!(novo_scene3d::build::model::sections(one.project()).len(), 1);
    assert!(novo_examples::lineup::tour::plan_for_project(one.project(), 0.6, 1.5).is_none());
}

#[test]
fn the_hall_feeders_give_the_fault_check_its_cables() {
    use novo_examples::lineup::fault::setting_max_a;
    let doc = built(novo_examples::lineup::hall().build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    // Every motor cable states its section on its cores, even when the article is a catalogue
    // order number.
    assert!(
        f.iter()
            .all(|f| f.cable_mm2.is_some() && f.cable_m.is_some()),
        "{:?}",
        f.iter()
            .map(|f| (&f.cable_article, f.cable_mm2))
            .collect::<Vec<_>>()
    );
    // The cable is sized to the feeder's current by the lineup plan (4 mm2 for the first feeder).
    assert_eq!(f[0].cable_mm2, Some(4.0));
    assert_eq!(setting_max_a(&f[0].setting), Some(5.0));
}

#[test]
fn the_form_of_separation_is_kept_with_the_answers_and_reported() {
    use novo_examples::lineup::LineupConfig;
    use novo_examples::lineup::separation::{Form, Mounting};
    let rows = vec![row("Pump", 3, 2.2, "drive", "Pumps")];
    let supply = novo_examples::lineup::SupplyInput {
        id: "t".into(),
        name: "T".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let mut made = novo_examples::lineup::lineup_from_rows(&rows, &supply).unwrap();
    // The default says nothing about separation.
    assert_eq!(made.config.form, Form::F1);
    assert!(!made.config.report(None).contains("Form of separation"));
    made.config.form = Form::F2b;
    made.config.mounting = Mounting::Withdrawable;
    let pairs = made.config.to_pairs();
    let back = LineupConfig::from_pairs(|k| {
        pairs
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    })
    .unwrap();
    assert_eq!(back.form, Form::F2b);
    assert_eq!(back.mounting, Mounting::Withdrawable);
    let report = back.report(None);
    assert!(report.contains("Form of separation 2b"), "{report}");
    // Form 2 does not separate the units from each other: working with the section live is flagged.
    assert!(report.contains("Attention"), "{report}");
    // Answers kept before the form existed read as the plain default.
    let old = LineupConfig::from_pairs(|k| {
        pairs
            .iter()
            .filter(|(key, _)| key != "form" && key != "mounting")
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    })
    .unwrap();
    assert_eq!(old.form, Form::F1);
}
