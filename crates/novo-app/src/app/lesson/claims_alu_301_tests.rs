//! What the Aluminium safety calculation lessons (ALU-301) say, checked against the safety engine
//! and the stored function of the example they start from. Each lesson is replayed from its own
//! solve on a fresh app and every step must tick; then the numbers the text quotes are read from
//! the rating the window shows. Test code only.

use novo_checks::safety::{functions, rate};

use crate::app::gate1_tests::Drive;

fn replayed(id: &str) -> Drive {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    let outcomes = d.replay_lesson(id);
    assert!(!outcomes.is_empty(), "{id}: the lesson did not start");
    for (step, outcome) in &outcomes {
        let seen = format!("{outcome:?}");
        assert!(seen == "Ticked" || seen == "Reading", "{id}/{step}: {seen}");
    }
    // Keep the temporary folder alive until the app is dropped.
    std::mem::forget(dir);
    d
}

#[test]
fn the_pl_calc_lesson_quotes_the_stop_function_and_its_numbers() {
    let d = replayed("alu301-pl-calc");
    let project = d.doc().project();
    let list = functions(project);
    let f = list
        .iter()
        .find(|f| f.name.contains("Motor stop"))
        .expect("the function the lesson names");
    // The numbers of the text: 21 120 operations a year, B10d 150 000, MTTFd 71 years.
    assert_eq!(f.nop(), 21_120.0);
    assert_eq!(f.avoidance, "P2", "step risk");
    let rating = rate(project, f);
    assert_eq!(rating.required.to_string(), "PL d", "S2 F1 P2 gives d");
    let sensor = &rating.blocks[0];
    let mttfd = sensor.result.as_ref().unwrap().mttfd_years;
    assert!((mttfd - 71.0).abs() < 0.1, "MTTFd {mttfd}");
    assert_eq!(sensor.result.as_ref().unwrap().pl.to_string(), "PL d");
    // The actuator is still category 1: PL c, and the function takes the lowest.
    let actuator = &rating.blocks[1];
    assert_eq!(actuator.result.as_ref().unwrap().pl.to_string(), "PL c");
    assert_eq!(rating.total.as_ref().unwrap().pl.to_string(), "PL c");
    assert_eq!(rating.met(), Some(false), "the closing step says NOT met");
    let b = &f.blocks[0];
    assert_eq!((b.category.as_str(), b.dc_percent, b.ccf), ("3", 90.0, 65));
}

#[test]
fn the_pl_calc_lesson_start_matches_what_the_first_steps_say() {
    // Before any step: category 1, DCavg 0 on the sensor, PL c on both blocks, and the risk graph
    // at P1 asks for c; P2 asks for d, so the starting function meets c and misses d.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    assert_eq!(
        (f.blocks[0].category.as_str(), f.blocks[0].dc_percent),
        ("1", 0.0)
    );
    assert_eq!(rate(project, &f).met(), Some(true), "met at P1");
    f.avoidance = "P2".into();
    let rating = rate(project, &f);
    assert_eq!(rating.met(), Some(false));
    assert_eq!(
        rating.blocks[0].result.as_ref().unwrap().pl.to_string(),
        "PL c"
    );
    // Category 3 with no diagnostics: the header shows PL below a.
    f.blocks[0].category = "3".into();
    let r = rate(project, &f).blocks[0].result.clone().unwrap();
    assert_eq!(r.pl.to_string(), "PL below a");
}

/// ISO 13849-1:2016 Table 6 (category, DCavg: low, medium, high MTTFd), copied from the reading
/// notes of the held norm. `None` is a cell the table does not have. The lessons may only quote a
/// level the table gives for their cell; where the engine and the table differ, the table governs
/// and the lesson leaves the cell out.
fn table_6(category: &str, dc_percent: f64, mttfd_years: f64) -> Option<&'static str> {
    let band = if mttfd_years >= 30.0 {
        2
    } else if mttfd_years >= 10.0 {
        1
    } else if mttfd_years >= 3.0 {
        0
    } else {
        return None;
    };
    let row: [Option<&'static str>; 3] = match (category, dc_percent) {
        ("1", dc) if dc < 60.0 => [None, None, Some("PL c")],
        ("2", dc) if (60.0..90.0).contains(&dc) => [Some("PL a"), Some("PL b"), Some("PL c")],
        ("2", dc) if (90.0..99.0).contains(&dc) => [Some("PL b"), Some("PL c"), Some("PL d")],
        ("3", dc) if (60.0..90.0).contains(&dc) => [Some("PL b"), Some("PL c"), Some("PL d")],
        ("3", dc) if (90.0..99.0).contains(&dc) => [Some("PL c"), Some("PL d"), Some("PL d")],
        _ => return None,
    };
    row[band]
}

#[test]
fn every_level_the_pl_calc_lesson_quotes_is_the_one_table_6_gives() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    // The cells the text names: category 1 with high MTTFd (PL c, both blocks at the start) and
    // category 3 with DCavg 90 and high MTTFd (PL d, the Sensor at the end).
    for (category, dc, ccf) in [("1", 0.0, 0), ("3", 90.0, 65)] {
        f.blocks[0].category = category.into();
        f.blocks[0].dc_percent = dc;
        f.blocks[0].ccf = ccf;
        let shown = rate(project, &f).blocks[0].result.clone().unwrap();
        let wanted = table_6(category, dc, shown.mttfd_years)
            .unwrap_or_else(|| panic!("Table 6 has no cell for category {category} DCavg {dc}"));
        assert_eq!(
            shown.pl.to_string(),
            wanted,
            "category {category}, DCavg {dc}"
        );
    }
    // The cell the text calls "below a": category 3 with no diagnostics has no column in Table 6
    // (category 3 needs DCavg of at least low), so the lesson says what the program shows and
    // quotes the norm only for the requirement.
    assert_eq!(table_6("3", 0.0, 71.0), None);
}

#[test]
fn the_parts_data_lesson_quotes_the_wear_out_and_test_lines() {
    let d = replayed("alu301-parts-data");
    let project = d.doc().project();
    let f = functions(project).remove(0);
    assert_eq!(f.cycle_s, 1200.0);
    assert_eq!(f.nop(), 10_560.0, "half of 21 120");
    let rating = rate(project, &f);
    let sensor = &rating.blocks[0];
    assert!(
        sensor.wear_out[0].contains("wear-out 14.2 y"),
        "{:?}",
        sensor.wear_out
    );
    let actuator = &rating.blocks[1];
    assert!(
        actuator.wear_out[0].contains("wear-out 123 y, replace at 20 y"),
        "{:?}",
        actuator.wear_out
    );
    assert_eq!(f.blocks[1].category, "2");
    assert_eq!(
        actuator.result.as_ref().unwrap().pl.to_string(),
        "PL below a",
        "category 2 with no diagnostics: the header the text mentions"
    );
    assert_eq!(
        crate::app::safety::test_text(actuator).as_deref(),
        Some("test channel: test at least every 12.0 s (100 times the demand rate, estimate)")
    );
}

#[test]
fn the_parts_data_lesson_start_reads_seven_point_one_years() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let f = functions(project).remove(0);
    assert_eq!((f.days, f.hours, f.cycle_s), (220.0, 16.0, 600.0));
    let rating = rate(project, &f);
    assert!(rating.blocks[0].wear_out[0].contains("wear-out 7.1 y"));
}

#[test]
fn the_sil_route_lesson_quotes_the_claim_limits_and_levels() {
    let d = replayed("alu301-sil-route");
    let project = d.doc().project();
    let f = functions(project).remove(0);
    assert_eq!(f.route, "sil");
    let rating = rate(project, &f);
    assert_eq!(
        rating.required_sil.to_string(),
        "SIL 2",
        "PL d relates to SIL 2"
    );
    // The sensor at the end: SIL 3, from beta 2 % at a score of 65 and SFF 95 % at DCavg 90.
    let sensor = rating.sil_blocks[0].as_ref().unwrap();
    assert_eq!(sensor.sil.to_string(), "SIL 3");
    assert_eq!(sensor.beta, 0.02);
    // The actuator is one channel with no diagnostics: no claim, so the function claims none.
    assert_eq!(
        rating.sil_blocks[1].as_ref().unwrap().sil.to_string(),
        "below SIL 1"
    );
    assert_eq!(rating.sil_total.as_ref().unwrap().sil.number(), 0);
    assert_eq!(rating.met(), Some(false));
}

/// The steps between start and end, one block at a time: IEC 62061 table 5 caps two channels with
/// no diagnostics at SIL 1, DCavg 90 lifts the cap and the level to SIL 2, beta 2 % gives SIL 3.
#[test]
fn the_sil_route_lesson_start_claims_no_sil() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    f.route = "sil".into();
    f.avoidance = "P2".into();
    let total = |f: &novo_checks::safety::SafetyFunction| rate(project, f).sil_total.unwrap();
    assert_eq!(total(&f).sil.number(), 0, "the start claims no SIL");
    let sensor =
        |f: &novo_checks::safety::SafetyFunction| rate(project, f).sil_blocks[0].clone().unwrap();
    f.blocks[0].category = "3".into();
    assert_eq!(sensor(&f).sil.to_string(), "SIL 1", "table 5 caps it");
    f.blocks[0].dc_percent = 90.0;
    assert_eq!(sensor(&f).sil.to_string(), "SIL 2");
    assert_eq!(sensor(&f).beta, 0.1, "score 0 is below 35");
    f.blocks[0].ccf = 65;
    assert_eq!(sensor(&f).sil.to_string(), "SIL 3");
}

/// Both blocks at two channels with diagnostics: the PL route reads PL d on both blocks (Table 6:
/// category 3, DCavg medium, MTTFd high) and meets the function; the SIL route reads SIL 3 on both
/// and meets it. The lesson's closing words say PL d and SIL 3 are no conversion of each other.
#[test]
fn the_two_routes_lesson_reads_pl_d_and_sil_3_from_the_same_blocks() {
    let d = replayed("alu301-two-routes");
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    assert_eq!(f.route, "sil", "the lesson ends on the SIL route");
    let sil = rate(project, &f);
    assert_eq!(sil.met(), Some(true));
    for block in &sil.sil_blocks {
        assert_eq!(block.as_ref().unwrap().sil.to_string(), "SIL 3");
    }
    f.route = "pl".into();
    let pl = rate(project, &f);
    assert_eq!(pl.met(), Some(true));
    assert!(
        (1.0e-7..1.1e-7).contains(&pl.total.as_ref().unwrap().pfhd),
        "the text says the PFHd is about 1.0e-7, in the PL d band (1e-7 up to 1e-6)"
    );
    for (block, source) in pl.blocks.iter().zip(&f.blocks) {
        let shown = block.result.as_ref().unwrap();
        assert_eq!(shown.pl.to_string(), "PL d");
        assert_eq!(
            Some(shown.pl.to_string().as_str()),
            table_6(&source.category, source.dc_percent, shown.mttfd_years),
            "{} against Table 6",
            source.name
        );
    }
}

/// The words the estimate lesson quotes are the ones the window and the engine carry, and the SFF
/// the SIL note mentions is the program's own assumption (50 % plus half the diagnostic coverage).
#[test]
fn the_estimate_lesson_quotes_the_notes_the_window_shows() {
    // The orange warning at the top (ISO 13849-1 route) and the small label above the result line.
    let banner = novo_safety::DISCLAIMER;
    assert!(banner.contains("Calculation aid only, not a certification"));
    assert!(banner.contains("PFHd for categories 2 to 4 is a closed-form estimate"));
    assert!(banner.contains("ISO 13849-1 Table K.1, except where the inputs are a Table K.1 row held here (47 or 100 years, DCavg 60, 90 or 99 percent)"));
    assert!(
        crate::app::model_labels::Model::Pfhd
            .label()
            .contains("model, not exact")
    );
    let note = novo_safety::SIL_DISCLAIMER;
    assert!(note.contains("Calculation aid only, not a certification"));
    assert!(note.contains("closed-form formulas and tables"));
    assert!(note.contains("licensed IEC 62061"));
    assert!(note.contains("not SISTEMA"));
    // SFF = 50 % + 50 % x DCavg: DCavg 90 gives 95 %, which the SIL lesson also shows.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    f.route = "sil".into();
    f.blocks[0].category = "3".into();
    f.blocks[0].dc_percent = 90.0;
    let sensor = rate(project, &f).sil_blocks[0].clone().unwrap();
    assert_eq!(sensor.sff_percent, 95.0);
    // The copy carries the required level and the block numbers.
    let text = crate::app::safety::rating_text(&rate(project, &f));
    assert!(text.contains("required"), "{text}");
    assert!(text.contains("PFH"), "{text}");
    assert!(text.contains("SFF 95 %"), "the sensor at DCavg 90: {text}");
    assert!(
        text.contains("SFF 50 %"),
        "the actuator with no diagnostics: {text}"
    );
}

#[test]
fn the_estimate_lesson_replays() {
    replayed("alu301-estimate-honesty");
}

/// The text of the PL lesson says the Sensor header still reads PL below a after the DCavg step
/// (category 3, DCavg 90, common-cause score still 0), and PL d once the score is 65.
#[test]
fn the_pl_calc_sensor_header_after_the_dc_step_is_still_below_a() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    novo_examples::gallery::build_example(d.app.backend.document_mut().unwrap()).unwrap();
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    f.blocks[0].category = "3".into();
    f.blocks[0].dc_percent = 90.0;
    let header = |f: &novo_checks::safety::SafetyFunction| {
        rate(project, f).blocks[0]
            .result
            .as_ref()
            .unwrap()
            .pl
            .to_string()
    };
    assert_eq!(header(&f), "PL below a");
    f.blocks[0].ccf = 65;
    assert_eq!(header(&f), "PL d");
}

/// The cells the first lesson left out: category 2 with a low DCavg, and category 3 with a DCavg
/// of 99 percent, for which Table 6 has no column. The lesson quotes the table for the first and
/// says, for the second, that the table has no such column and the program shows what the medium
/// column gives. The replay ends on the Sensor at category 3, DCavg 99, CCF 65.
#[test]
fn the_table_edges_lesson_quotes_only_what_table_6_gives_and_names_the_missing_column() {
    // The rows the first step quotes, read from the table copy above.
    let row = |c: &str, dc: f64| [5.0, 15.0, 50.0].map(|y| table_6(c, dc, y).unwrap());
    assert_eq!(row("2", 60.0), ["PL a", "PL b", "PL c"]);
    assert_eq!(row("3", 60.0), ["PL b", "PL c", "PL d"]);
    assert_eq!(row("3", 90.0), ["PL c", "PL d", "PL d"]);
    let d = replayed("alu301-table-edges");
    let project = d.doc().project();
    let mut f = functions(project).remove(0);
    let b = &f.blocks[0];
    assert_eq!((b.category.as_str(), b.dc_percent, b.ccf), ("3", 99.0, 65));
    let level = |f: &novo_checks::safety::SafetyFunction| {
        let shown = rate(project, f).blocks[0].result.clone().unwrap();
        (shown.pl.to_string(), shown.mttfd_years)
    };
    // Category 3, DCavg low: PL d at a high MTTFd, as Table 6 says.
    f.blocks[0].dc_percent = 60.0;
    let (pl, years) = level(&f);
    assert_eq!(Some(pl.as_str()), table_6("3", 60.0, years));
    assert_eq!(pl, "PL d");
    // Category 2, DCavg low: PL c at a high MTTFd, one below category 3 (the engine used to say d).
    f.blocks[0].category = "2".into();
    let (pl, years) = level(&f);
    assert_eq!(Some(pl.as_str()), table_6("2", 60.0, years));
    assert_eq!(pl, "PL c");
    // Category 3, DCavg 99: no column in Table 6; the program shows the level of the medium column
    // and never a better one.
    f.blocks[0].category = "3".into();
    f.blocks[0].dc_percent = 99.0;
    let (pl, years) = level(&f);
    assert_eq!(
        table_6("3", 99.0, years),
        None,
        "Table 6 has no such column"
    );
    assert_eq!(Some(pl.as_str()), table_6("3", 90.0, years));
    assert_eq!(pl, "PL d", "not PL e: that needs category 4");
}
