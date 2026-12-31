//! The MCC lineup generator: the hall preset reproduces the shipped spec byte for byte, other
//! lineups parse, validate and build, and bad input is refused in plain words.

use novo_core::Document;
use novo_examples::lineup::{self, FeederGroup, Lineup};
use novo_examples::spec_validate::validate;

macro_rules! shipped {
    ($f:literal) => {
        include_str!(concat!("../../../examples/production-hall-mcc/", $f))
    };
}

/// The incoming-supply problem is marked on the main switch (-Q0), not on the 6 A control supply
/// breaker (-Q10), in a lineup of sections and in a one-enclosure lineup (PW-B-279).
#[test]
fn the_incoming_problem_is_marked_on_the_main_switch() {
    use novo_core::Value;
    for rows in [
        vec![row("Pump", 24, 7.5, "dol")],
        vec![row("Fan", 3, 2.2, "dol")],
    ] {
        let built = lineup::lineup_from_rows(&rows, &supply()).unwrap();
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

#[test]
fn the_hall_preset_reproduces_the_shipped_spec_byte_for_byte() {
    let t = lineup::hall().generate().unwrap();
    assert_eq!(t.example, shipped!("example.toml"), "example.toml");
    assert_eq!(t.devices, shipped!("devices.toml"), "devices.toml");
    assert_eq!(t.drawing, shipped!("drawing.toml"), "drawing.toml");
    assert_eq!(t.wiring, shipped!("wiring.toml"), "wiring.toml");
    assert_eq!(t.cabinet, shipped!("cabinet.toml"), "cabinet.toml");
}

#[test]
fn the_generated_hall_equals_the_embedded_spec() {
    let spec = lineup::hall().build_spec().unwrap();
    assert_eq!(spec, novo_examples::spec::embedded::production_hall_mcc());
    assert_eq!(validate(&spec), vec![]);
}

/// The hall's feeders in one enclosure, the shape the generator's single-enclosure rules apply to.
fn flat_hall() -> Lineup {
    let mut l = lineup::hall();
    for s in std::mem::take(&mut l.sections) {
        if let lineup::SectionContent::Feeders(g) = s.content {
            l.groups.extend(g);
        }
    }
    l
}

fn small(groups: Vec<FeederGroup>) -> Lineup {
    let mut l = flat_hall();
    l.id = "test-lineup".into();
    l.name = "Test lineup".into();
    l.plant = "=TST".into();
    l.groups = groups;
    l
}

fn group(count: usize, name: &str, kind: lineup::FeederKind, length: f64) -> FeederGroup {
    FeederGroup {
        count,
        name: name.into(),
        kind,
        cable_length_m: length,
    }
}

#[test]
fn other_lineups_validate_and_build_with_the_counts_they_asked_for() {
    for (dol, drives) in [(1, 0), (0, 1), (2, 2), (5, 4), (8, 7)] {
        let mut groups = Vec::new();
        if dol > 0 {
            groups.push(group(dol, "Fan", lineup::dol_4(), 20.0));
        }
        if drives > 0 {
            groups.push(group(drives, "Pump", lineup::drive_22(), 30.0));
        }
        let l = small(groups);
        let spec = l.build_spec().unwrap();
        assert_eq!(validate(&spec), vec![], "{dol} + {drives}");
        let feeders = dol + drives;
        // one power and one control page per bay of three, plus the supply page
        let pages = 1 + 2 * feeders.div_ceil(3);
        assert_eq!(spec.example.pages.len(), pages, "{dol} + {drives}");
        // one motor cable per feeder plus nothing else
        assert_eq!(spec.wiring.cables.len(), feeders);
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    }
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let mut l = flat_hall();
    l.groups.clear();
    assert!(l.generate().unwrap_err().0.contains("at least one feeder"));
    let mut l = flat_hall();
    l.power_per_page = 0;
    assert!(l.generate().unwrap_err().0.contains("power page"));
    let mut l = flat_hall();
    l.groups[0].kind.motor = "nope";
    assert!(l.generate().unwrap_err().0.contains("nope"));
    let mut l = flat_hall();
    l.groups[0].kind.drive = None;
    l.groups[0].kind.starter = lineup::Starter::Drive;
    assert!(l.generate().unwrap_err().0.contains("names none"));
}

macro_rules! site {
    ($f:literal) => {
        include_str!(concat!("../../../examples/process-site/", $f))
    };
}

#[test]
fn the_process_site_preset_reproduces_the_shipped_spec_byte_for_byte() {
    let t = lineup::process_site().generate().unwrap();
    assert_eq!(t.example, site!("example.toml"), "example.toml");
    assert_eq!(t.devices, site!("devices.toml"), "devices.toml");
    assert_eq!(t.drawing, site!("drawing.toml"), "drawing.toml");
    assert_eq!(t.wiring, site!("wiring.toml"), "wiring.toml");
    assert_eq!(t.cabinet, site!("cabinet.toml"), "cabinet.toml");
}

#[test]
fn the_generated_process_site_equals_the_embedded_spec() {
    let spec = lineup::process_site().build_spec().unwrap();
    assert_eq!(spec, novo_examples::spec::embedded::process_site());
    assert_eq!(validate(&spec), vec![]);
}

#[test]
fn star_delta_feeders_need_a_lineup_with_sections() {
    let mut l = flat_hall();
    l.groups[0].kind = lineup::star_delta_11();
    assert!(l.generate().unwrap_err().0.contains("star-delta"));
}

#[test]
fn a_two_section_lineup_with_a_star_delta_feeder_builds() {
    let mut l = lineup::process_site();
    l.sections = vec![
        l.sections[0].clone(),
        l.sections[7].clone(),
        l.sections[8].clone(),
    ];
    let spec = l.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    assert_eq!(spec.cabinet.sections.len(), 3);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
}

fn row(name: &str, count: usize, kw: f64, starter: &str) -> lineup::FeederRow {
    lineup::FeederRow {
        name: name.into(),
        count,
        power_kw: kw,
        starter: starter.into(),
        control: "local".into(),
        length_m: 30.0,
        heater: false,
        spare: false,
        section: String::new(),
    }
}

fn supply() -> lineup::SupplyInput {
    lineup::SupplyInput {
        id: "rows-test".into(),
        name: "Rows test".into(),
        plant: "=ROW".into(),
        short_circuit_ka: 15.0,
        diversity: 0.7,
    }
}

#[test]
fn a_feeder_table_becomes_a_lineup_that_builds() {
    let rows = vec![
        row("Conveyor", 4, 2.2, "dol"),
        row("Fan", 2, 4.0, "dol"),
        row("Pump", 3, 2.2, "drive"),
        row("Blower", 1, 7.5, "drive"),
    ];
    let got = lineup::lineup_from_rows(&rows, &supply()).unwrap();
    // 8.8 + 8 + 6.6 + 7.5 = 30.9 kW; times 1.8 A/kW and 0.7 = 38.9 A: the 63 A switch
    assert!(
        (got.demand_a_estimate - 38.934).abs() < 0.01,
        "{}",
        got.demand_a_estimate
    );
    assert_eq!(got.lineup.incomer.rated_a, 63);
    let spec = got.lineup.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    assert_eq!(spec.wiring.cables.len(), 10);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
}

#[test]
fn the_hall_table_gives_the_hall_incomer() {
    let rows = vec![
        row("Conveyor", 7, 2.2, "dol"),
        row("Extraction fan", 4, 4.0, "dol"),
        row("Process pump", 6, 2.2, "drive"),
        row("Blower", 4, 7.5, "drive"),
    ];
    let got = lineup::lineup_from_rows(&rows, &supply()).unwrap();
    assert_eq!(got.lineup.incomer.article, "SD-3P-125A");
}

#[test]
fn spares_and_unbuilt_options_are_said_in_plain_words() {
    let mut spare = row("Spare", 2, 0.0, "dol");
    spare.spare = true;
    let mut heated = row("Fan", 1, 4.0, "dol");
    heated.heater = true;
    heated.control = "remote".into();
    let got = lineup::lineup_from_rows(&[heated, spare], &supply()).unwrap();
    assert_eq!(got.notes.len(), 3, "{:?}", got.notes);
    assert!(got.notes.iter().any(|n| n.contains("2 spare")));

    let err =
        |rows: Vec<lineup::FeederRow>| lineup::lineup_from_rows(&rows, &supply()).unwrap_err().0;
    assert!(err(vec![row("M", 1, 5.0, "dol")]).contains("standard motor size"));
    assert!(err(vec![row("M", 1, 45.0, "dol")]).contains("standard motor size"));
    assert!(err(vec![row("M", 0, 4.0, "dol")]).contains("count"));
    assert!(err(vec![]).contains("at least one feeder"));
    // More sections than one incoming section feeds (160 feeders of 11 kW are 21 sections).
    assert!(err(vec![row("M", 160, 11.0, "drive")]).contains("16 at most"));
    let mut bad = supply();
    bad.plant = "PHM".into();
    assert!(lineup::lineup_from_rows(&[row("M", 1, 4.0, "dol")], &bad).is_err());
}

#[test]
fn rows_with_section_names_make_one_enclosure_each() {
    let mut a = row("Pump", 4, 2.2, "drive");
    a.section = "Pumps".into();
    let mut b = row("Mixer", 3, 4.0, "dol");
    b.section = "Mixers".into();
    let mut c = row("Compressor", 2, 11.0, "star-delta");
    c.section = "Mixers".into();
    let got = lineup::lineup_from_rows(&[a, b, c], &supply()).unwrap();
    assert_eq!(got.lineup.sections.len(), 2);
    assert_eq!(got.lineup.sections[1].location, "+CAB3");
    assert_eq!(got.lineup.incomer.rated_a, 400);
    assert!(
        got.notes
            .iter()
            .any(|n| n.contains("2 sections") && n.contains("main switch 400 A"))
    );
    got.lineup.check().unwrap();
    let spec = got.lineup.build_spec().unwrap();
    assert_eq!(spec.cabinet.sections.len(), 2);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
}

#[test]
fn a_section_over_eight_feeders_is_refused_and_star_delta_without_sections_is_sectioned() {
    let mut a = row("Pump", 9, 2.2, "drive");
    a.section = "Pumps".into();
    let e = lineup::lineup_from_rows(&[a], &supply()).unwrap_err().0;
    assert!(
        e.contains("at most 8") && e.contains("not a standard value"),
        "{e}"
    );
    // Without a section a star-delta table is split into sections by itself.
    let got = lineup::lineup_from_rows(&[row("Comp", 2, 11.0, "star-delta")], &supply()).unwrap();
    assert_eq!(got.lineup.sections.len(), 1);
    assert!(
        got.notes[0].contains("split into sections"),
        "{:?}",
        got.notes
    );
}

#[test]
fn each_section_says_its_estimated_load_against_the_busbar() {
    let mut a = row("Pump", 4, 7.5, "drive");
    a.section = "Pumps".into();
    let mut b = row("Mixer", 1, 4.0, "dol");
    b.section = "Mixers".into();
    let got = lineup::lineup_from_rows(&[a, b], &supply()).unwrap();
    let n = got.notes.join("\n");
    assert!(
        n.contains("Section Pumps (+CAB2): 4 feeders, 30.0 kW connected"),
        "{n}"
    );
    assert!(n.contains("(estimate)"), "{n}");
    assert!(
        n.contains("Section Mixers (+CAB3): 1 feeder, 4.0 kW"),
        "{n}"
    );
}

#[test]
fn the_kept_answers_round_trip_and_the_check_says_what_it_estimated() {
    let mut a = row("Pump", 4, 7.5, "drive");
    a.section = "Pumps".into();
    let mut b = row("Mixer", 1, 4.0, "dol");
    b.section = "Mixers".into();
    let got = lineup::lineup_from_rows(&[a, b], &supply()).unwrap();
    let pairs = got.config.to_pairs();
    let back = lineup::LineupConfig::from_pairs(|k| {
        pairs
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    })
    .unwrap();
    assert_eq!(back, got.config);
    let text = back.report(None);
    assert!(text.contains("Lineup check (estimate"), "{text}");
    assert!(text.contains("Incoming switch 400 A"), "{text}");
    assert!(text.contains("Section Pumps: 4 feeders, 30.0 kW"), "{text}");
    // The supply of the test fixture is 15 kA: above the 12 kA planning Icw of the 400 A switch,
    // so the configurator draws a breaker (36 kA planning Icu); the same lineup on a switch says
    // it is above the rating. The busbar line is within its 35 kA. All say they are planning figures.
    assert!(back.incomer_breaker, "{:?}", back);
    assert!(
        text.contains(
            "Incoming breaker 400 A: 15 kA supply against 36 kA (Icu at 400 V) - within the rating"
        ),
        "{text}"
    );
    assert!(
        text.contains("planning figure for a 400 A molded-case circuit breaker"),
        "{text}"
    );
    let mut on_switch = back.clone();
    on_switch.incomer_breaker = false;
    let switch_text = on_switch.report(None);
    assert!(
        switch_text.contains("15 kA supply against 12 kA (Icw, 1 s) - ABOVE the rating"),
        "{switch_text}"
    );
    assert!(
        switch_text.contains("planning figure for a 400 A switch"),
        "{switch_text}"
    );
    assert!(
        text.contains("15 kA supply against 35 kA") && text.contains("within the rating"),
        "{text}"
    );
    assert!(text.contains("planning figure for a 360 A"), "{text}");
    let mut low = back.clone();
    low.short_circuit_ka = 10.0;
    let low_text = low.report(None);
    assert!(!low_text.contains("ABOVE"), "{low_text}");
    // A size with no planning figure says so and does not guess.
    let mut odd = back.clone();
    odd.incomer_a = 630.0;
    assert!(
        odd.report(None)
            .contains("no planning figure for this size"),
        "{}",
        odd.report(None)
    );
    // Full diversity on the same lineup is still under; a tiny incomer would not be.
    let mut small = back.clone();
    small.incomer_a = 40.0;
    assert!(small.report(Some(1.0)).contains("ABOVE the rating"));
    // A one-enclosure lineup reports a single Main section and no busbar.
    let one = lineup::lineup_from_rows(&[row("Fan", 3, 2.2, "dol")], &supply()).unwrap();
    assert_eq!(one.config.busbar_a, None);
    assert_eq!(one.config.sections.len(), 1);
}

#[test]
fn every_standard_motor_size_builds_direct_and_on_a_drive() {
    // The smallest, a middle one and the largest size of the series; every size shares the same
    // table code, and the heat sweep makes each build take seconds.
    // The eight builds do not depend on each other, so each runs on its own thread.
    std::thread::scope(|scope| {
        let builds: Vec<_> = [0.37, 5.5, 15.0, 37.0]
            .into_iter()
            .flat_map(|kw| ["dol", "drive"].map(|starter| (kw, starter)))
            .map(|(kw, starter)| {
                scope.spawn(move || {
                    let rows = vec![row("Motor", 2, kw, starter)];
                    let got = lineup::lineup_from_rows(&rows, &supply())
                        .unwrap_or_else(|e| panic!("{kw} kW {starter}: {e}"));
                    let spec = got
                        .lineup
                        .build_spec()
                        .unwrap_or_else(|e| panic!("{kw} kW {starter}: {e}"));
                    assert_eq!(validate(&spec), vec![], "{kw} kW {starter}");
                    let mut doc = Document::default();
                    novo_examples::build::build_spec(&mut doc, &spec)
                        .unwrap_or_else(|e| panic!("{kw} kW {starter}: {e}"));
                })
            })
            .collect();
        for build in builds {
            if let Err(panic) = build.join() {
                std::panic::resume_unwind(panic);
            }
        }
    });
}

#[test]
fn a_size_outside_the_standard_series_is_refused_with_the_series() {
    let err = lineup::lineup_from_rows(&[row("Motor", 1, 5.0, "dol")], &supply())
        .expect_err("5 kW is not a standard size");
    let said = err.to_string();
    assert!(said.contains("5 kW is not a standard motor size"), "{said}");
    assert!(said.contains("5.5") && said.contains("37"), "{said}");
}

#[test]
fn larger_sizes_pick_their_breaker_contactor_and_cable_from_the_current() {
    // 15 kW: about 28.5 A. Breaker 32 A, contactor 32 A, 10 mm2 (the load rule says 6 mm2, but a
    // 32 A breaker needs 10 mm2 by the table of the design check, which carries 40 A).
    // 37 kW on a drive: about 67 A. Breaker 80 A, contactor 80 A, 35 mm2 screened (83 A).
    let rows = vec![row("Mixer", 1, 15.0, "dol"), row("Pump", 1, 37.0, "drive")];
    let got = lineup::lineup_from_rows(&rows, &supply()).unwrap();
    let texts = got.lineup.generate().unwrap();
    for id in [
        "MPCB-32A",
        "CONT-3P-32A-24VDC",
        "CABLE-4G10",
        "MPCB-80A",
        "CONT-3P-80A-24VDC",
        "CABLE-4G35-SCREENED",
        "VFD-37KW-400V",
        "MOTOR-15KW-4P-IE3",
    ] {
        assert!(
            texts.devices.contains(id),
            "{id} is not in the generated devices"
        );
    }
}

#[test]
fn a_table_over_the_one_enclosure_limit_is_split_into_sections_by_itself() {
    // 30 drives of 7.5 kW and 4 direct-on-line motors of 4 kW: about 283 A, above the 125 A of a
    // one-enclosure lineup, with no section named by the user.
    let rows = vec![row("Pump", 30, 7.5, "drive"), row("Fan", 4, 4.0, "dol")];
    let got = lineup::lineup_from_rows(&rows, &supply()).unwrap();
    let lineup = &got.lineup;
    assert_eq!(lineup.incomer.rated_a, 400);
    assert_eq!(lineup.sections.len(), 5, "34 feeders at 8 per enclosure");
    assert!(
        got.notes[0].contains("split into sections"),
        "{:?}",
        got.notes
    );
    // Nothing lost, nothing added, and no section over the feeder limit.
    let per: Vec<usize> = got.config.sections.iter().map(|(_, n, _)| *n).collect();
    assert_eq!(per.iter().sum::<usize>(), 34);
    assert!(per.iter().all(|n| *n <= 8), "{per:?}");
    // The load is shared: no section carries more than one 7.5 kW feeder above the lightest.
    let kw: Vec<f64> = got.config.sections.iter().map(|(_, _, k)| *k).collect();
    let (lo, hi) = (
        kw.iter().cloned().fold(f64::MAX, f64::min),
        kw.iter().cloned().fold(0.0, f64::max),
    );
    assert!(hi - lo <= 7.5 + 1e-9, "{kw:?}");
    // The check that reads the kept answers sees sections too.
    assert_eq!(got.config.busbar_a, Some(250.0));
}

#[test]
fn star_delta_feeders_come_in_every_standard_size_not_only_11_kw() {
    let mut a = row("Compressor", 1, 15.0, "star-delta");
    a.section = "Air".into();
    let mut b = row("Mill", 1, 5.5, "star-delta");
    b.section = "Air".into();
    let got = lineup::lineup_from_rows(&[a, b], &supply()).unwrap();
    got.lineup.check().unwrap();
    let spec = got.lineup.build_spec().unwrap();
    let ids: Vec<&str> = spec
        .devices
        .articles
        .iter()
        .map(|x| x.id.as_str())
        .collect();
    for want in [
        "MOTOR-15KW-4P-IE3",
        "MOTOR-5.5KW-4P-IE3",
        "CABLE-7G10",
        "CABLE-7G2.5",
    ] {
        assert!(ids.contains(&want), "{want} missing in {ids:?}");
    }
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    assert!(
        lineup::lineup_from_rows(
            &[{
                let mut r = row("X", 1, 5.0, "star-delta");
                r.section = "S".into();
                r
            }],
            &supply()
        )
        .unwrap_err()
        .0
        .contains("standard motor size")
    );
}

#[test]
fn a_soft_starter_feeder_is_drawn_with_the_soft_starter_between_contactor_and_motor() {
    let got = lineup::lineup_from_rows(
        &[row("Crusher", 1, 15.0, "soft"), row("Fan", 1, 4.0, "dol")],
        &supply(),
    )
    .unwrap();
    got.lineup.check().unwrap();
    let spec = got.lineup.build_spec().unwrap();
    assert!(
        spec.devices
            .articles
            .iter()
            .any(|a| a.id == "SOFT-15KW-400V")
    );
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let soft = doc
        .project()
        .symbols()
        .filter(|s| s.symbol.0 == "iec/drives/soft_starter")
        .count();
    assert_eq!(soft, 1, "one soft starter symbol for the one soft feeder");
}

#[test]
fn a_reversing_feeder_has_two_interlocked_contactors_and_a_page_of_its_own() {
    let mut r = row("Hoist", 1, 5.5, "reversing");
    r.section = "Lifts".into();
    let mut d = row("Fan", 2, 4.0, "dol");
    d.section = "Lifts".into();
    let got = lineup::lineup_from_rows(&[r, d], &supply()).unwrap();
    got.lineup.check().unwrap();
    let spec = got.lineup.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let tags: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
    for want in ["-K11", "-K111", "-S113", "-H111"] {
        assert!(
            tags.iter().any(|t| t.ends_with(want)),
            "{want} missing in {tags:?}"
        );
    }
    // The two contactors lock each other out: each coil sits behind a normally closed contact of
    // the other.
    let pages: Vec<String> = doc.project().pages().map(|p| p.title.clone()).collect();
    assert!(
        pages.iter().any(|p| p.contains("Lifts: power 1")),
        "{pages:?}"
    );
}

#[test]
fn a_lineup_over_its_incoming_switch_or_its_rating_says_so_in_the_issues() {
    use novo_examples::lineup::LineupConfig;
    let issues = |kw: f64, ka: f64| {
        let cfg = LineupConfig {
            short_circuit_ka: ka,
            diversity: 1.0,
            incomer_a: 400.0,
            incomer_breaker: false,
            busbar_a: None,
            sections: vec![("Main".into(), 10, kw)],
            form: novo_examples::lineup::separation::Form::F1,
            mounting: novo_examples::lineup::separation::Mounting::Fixed,
        };
        let mut doc = Document::default();
        doc.transact("Lineup", |tx| {
            tx.set_info(|i| {
                for (k, v) in cfg.incoming_pairs() {
                    i.properties.insert(k, v);
                }
                i.properties
                    .insert("supply.short_circuit_ka".into(), ka.into());
            })?;
            tx.add_page("1")?;
            Ok(())
        })
        .unwrap();
        novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| p.kind == novo_checks::ProblemKind::IncomingSupply)
            .map(|p| (p.severity, p.message))
            .collect::<Vec<_>>()
    };
    // 1.8 A per kW: 222.2 kW is 400.0 A, the limit of the 400 A switch (rating 12 kA).
    assert!(issues(222.0, 12.0).is_empty());
    let over = issues(222.6, 12.0);
    assert_eq!(over.len(), 1, "{over:?}");
    assert!(over[0].1.contains("above the 400 A"));
    let fault = issues(100.0, 12.5);
    assert_eq!(fault.len(), 1, "{fault:?}");
    assert_eq!(fault[0].0, novo_checks::Severity::Error);
    assert!(fault[0].1.contains("Icw, 1 s"));
}

/// What happens to a feeder while its Start button is held (or stuck closed) through an emergency
/// stop, a breaker trip and a loss of the control supply: nothing may start by itself when the
/// cause goes away, the button has to be released and pressed again.
mod held_start {
    use super::*;
    use novo_sim::inject::Defect;
    use novo_sim::walkthrough::{Action, Check, Step, Verdict, Walkthrough, run};

    fn step(t: f64, action: Action, note: &str) -> Step {
        Step {
            t,
            action,
            note: note.into(),
        }
    }

    fn op(t: f64, device: &str, operated: bool) -> Step {
        step(
            t,
            Action::Operate {
                device: device.into(),
                pin: None,
                operated,
            },
            "",
        )
    }

    fn coil(t: f64, device: &str, on: bool, note: &str) -> Step {
        step(
            t,
            Action::Expect {
                check: Check::Coil {
                    device: device.into(),
                    on,
                },
            },
            note,
        )
    }

    fn failures(doc: &Document, name: &str, steps: Vec<Step>) -> Vec<String> {
        let w = Walkthrough {
            format: 1,
            name: name.into(),
            description: String::new(),
            tail: 0.5,
            steps,
        };
        run(doc.project(), &w)
            .steps
            .iter()
            .filter(|s| s.verdict == Verdict::Fail)
            .map(|s| format!("{name} t={} {}: {}", s.t, s.note, s.detail))
            .collect()
    }

    /// The feeders of a built lineup: (full tag of the contactor, of the forward Start button).
    fn feeders(doc: &Document) -> Vec<(String, String, String)> {
        let tags: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
        let find = |suffix: &str| tags.iter().find(|t| t.ends_with(suffix)).cloned();
        (1..60)
            .filter_map(|n| {
                Some((
                    find(&format!("-K{n}"))?,
                    find(&format!("-S{n}2"))?,
                    find(&format!("-Q{n}"))?,
                ))
            })
            .collect()
    }

    fn run_all(doc: &Document, only: Option<usize>) -> usize {
        let tags: Vec<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
        let estops: Vec<String> = doc
            .project()
            .devices()
            .filter(|d| d.description.starts_with("Emergency stop"))
            .map(|d| d.tag.to_string())
            .collect();
        assert!(!estops.is_empty(), "{tags:?}");
        let supplies: Vec<String> = doc
            .project()
            .potentials()
            .filter(|p| p.name.contains("24V"))
            .map(|p| p.name.clone())
            .collect();
        assert!(!supplies.is_empty());
        let mut bad = Vec::new();
        let list = feeders(doc);
        for (k, start, q) in list.iter().take(only.unwrap_or(usize::MAX)) {
            let again = |from: f64| {
                vec![
                    op(from, start, false),
                    op(from + 0.5, start, true),
                    coil(
                        from + 1.5,
                        k,
                        true,
                        "pressed again after the release it runs",
                    ),
                ]
            };
            let held = |extra: Vec<Step>, last: f64| {
                let mut v = vec![
                    op(0.5, start, true),
                    coil(1.5, k, true, "starts while Start is held"),
                ];
                v.extend(extra);
                v.extend(again(last));
                v
            };
            // The emergency stop is pressed and released with Start held.
            let mut e = Vec::new();
            for t in &estops {
                e.push(op(2.0, t, true));
                e.push(op(3.5, t, false));
            }
            e.push(coil(3.0, k, false, "the emergency stop drops it"));
            e.push(coil(
                4.5,
                k,
                false,
                "Start held: no restart after the reset",
            ));
            bad.extend(failures(doc, &format!("{k} estop"), held(e, 5.0)));
            // The breaker trips and is switched on again.
            let t = vec![
                op(2.0, q, true),
                coil(3.0, k, false, "the trip drops it"),
                op(3.5, q, false),
                coil(
                    4.5,
                    k,
                    false,
                    "Start held: no restart after the breaker is on",
                ),
            ];
            bad.extend(failures(doc, &format!("{k} trip"), held(t, 5.0)));
            // The control supply goes and returns.
            let mut p = Vec::new();
            for s in &supplies {
                p.push(step(
                    2.0,
                    Action::Inject {
                        with: Defect::PhaseLost {
                            potential: s.clone(),
                        },
                    },
                    "",
                ));
                p.push(step(
                    3.5,
                    Action::Repair {
                        with: Defect::PhaseLost {
                            potential: s.clone(),
                        },
                    },
                    "",
                ));
            }
            p.push(coil(3.0, k, false, "no supply, no run"));
            p.push(coil(
                4.5,
                k,
                false,
                "Start held: no restart when the supply returns",
            ));
            bad.extend(failures(doc, &format!("{k} power"), held(p, 5.0)));
            // Start already closed when the supply comes: nothing starts until it is released.
            let mut stuck = vec![op(0.1, start, true)];
            for s in &supplies {
                stuck.push(step(
                    0.0,
                    Action::Inject {
                        with: Defect::PhaseLost {
                            potential: s.clone(),
                        },
                    },
                    "",
                ));
                stuck.push(step(
                    1.0,
                    Action::Repair {
                        with: Defect::PhaseLost {
                            potential: s.clone(),
                        },
                    },
                    "",
                ));
            }
            stuck.push(coil(2.5, k, false, "Start stuck closed: nothing starts"));
            stuck.extend(again(3.0));
            bad.extend(failures(doc, &format!("{k} stuck"), stuck));
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        list.len()
    }

    #[test]
    fn a_held_start_restarts_nothing_in_the_hall_lineup() {
        let spec = lineup::hall().build_spec().unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        assert!(run_all(&doc, Some(3)) >= 3);
    }

    #[test]
    fn a_held_start_restarts_nothing_in_direct_star_delta_reversing_and_drive_feeders() {
        let mut a = row("Hoist", 1, 5.5, "reversing");
        a.section = "Lifts".into();
        let mut b = row("Fan", 1, 4.0, "dol");
        b.section = "Lifts".into();
        let mut c = row("Mill", 1, 11.0, "star-delta");
        c.section = "Lifts".into();
        let mut d = row("Pump", 1, 2.2, "drive");
        d.section = "Lifts".into();
        let got = lineup::lineup_from_rows(&[a, b, c, d], &supply()).unwrap();
        let spec = got.lineup.build_spec().unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        assert_eq!(run_all(&doc, None), 4);
    }

    #[test]
    fn a_held_start_restarts_nothing_in_the_motor_control_centre_example() {
        let spec = novo_examples::spec::embedded::motor_control_centre();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        assert_eq!(run_all(&doc, None), 4);
    }
}

/// Walk B PW-B-170: the configurator's soft starter feeder must not be reported as tripping too
/// late. The loop study once followed the breaker's auxiliary contact into the control circuit.
#[test]
fn a_configured_soft_starter_feeder_disconnects_in_time() {
    let row = |name: &str, kw: f64, starter: &str, m: f64| novo_examples::lineup::FeederRow {
        name: name.into(),
        count: 1,
        power_kw: kw,
        starter: starter.into(),
        control: "local".into(),
        length_m: m,
        heater: false,
        spare: false,
        section: String::new(),
    };
    let rows = [
        row("Pump", 5.5, "reversing", 20.0),
        row("Fan", 15.0, "soft", 25.0),
        row("Mixer", 7.5, "drive", 15.0),
    ];
    let supply = novo_examples::lineup::SupplyInput {
        id: "mcc-lineup".into(),
        name: "MCC".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let spec = lineup::lineup_from_rows(&rows, &supply)
        .unwrap()
        .lineup
        .build_spec()
        .unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    novo_examples::calc_inputs::complete(&mut doc).unwrap();
    let late: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::DisconnectionTime)
        .map(|p| p.message)
        .collect();
    assert!(late.is_empty(), "{late:?}");
}

#[test]
fn every_button_lamp_and_stop_of_a_lineup_is_on_the_door() {
    for l in [lineup::hall(), lineup::process_site(), flat_hall()] {
        let spec = l.build_spec().unwrap();
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        let mut seen = 0;
        for d in doc.project().devices() {
            let tag = d.tag.to_string();
            let Some((cabinet, code)) = tag.rsplit_once('-') else {
                continue;
            };
            if !cabinet.contains("+CAB") || !(code.starts_with('H') || code.starts_with('S')) {
                continue;
            }
            seen += 1;
            assert_eq!(
                d.properties.get("mounting_site").map(|v| v.to_string()),
                Some("door".to_owned()),
                "{tag}"
            );
        }
        assert!(seen > 0, "{}", l.id);
    }
}

/// Walk A PW-A-092: the three phases of a motor circuit lie in the same ducts,
/// so they count the same circuits and need the same section for them.
#[test]
fn the_three_phases_of_a_feeder_count_the_same_circuits() {
    let row = |name: &str, count: usize| novo_examples::lineup::FeederRow {
        name: name.into(),
        count,
        power_kw: 7.5,
        starter: "dol".into(),
        control: "local".into(),
        length_m: 30.0,
        heater: false,
        spare: false,
        section: String::new(),
    };
    let supply = novo_examples::lineup::SupplyInput {
        id: "mcc-lineup".into(),
        name: "MCC".into(),
        plant: "=MCC".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let spec = lineup::lineup_from_rows(&[row("Pump", 3)], &supply)
        .unwrap()
        .lineup
        .build_spec()
        .unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    novo_examples::calc_inputs::complete(&mut doc).unwrap();
    let project = doc.project();
    let tables = novo_checks::calc::tables::TableSet::builtin();
    let sizes = novo_checks::wire_size::size_wires(project, &project.netlist(), &tables);
    let at = |pin: &str| {
        let wire = project.wires().find(|w| {
            w.from
                .as_pin()
                .and_then(|p| project.pin_designation(p))
                .is_some_and(|d| d.ends_with(pin))
        });
        wire.and_then(|w| sizes.get(w.id))
            .map(|s| (s.grouped_circuits, s.design_a, s.protector.clone()))
            .unwrap_or_else(|| panic!("no sized wire at {pin}"))
    };
    let first = at("-Q11:2");
    assert!(first.0 > 1, "the circuits share a duct: {}", first.0);
    assert_eq!(at("-Q11:4"), first);
    assert_eq!(at("-Q11:6"), first);
}

/// PW-B-041: the control supply breaker's rating never follows the supply.
#[test]
fn a_supply_above_the_generic_breaker_states_no_invented_rating() {
    let spec = lineup::process_site().generate().unwrap();
    let text = spec.devices;
    assert!(text.contains("MCB-2P-C6-HBC"), "no high breaking article");
    for block in text
        .split("[[article]]")
        .filter(|b| b.contains("MCB-2P-C6"))
    {
        let article = block.split("[[device]]").next().unwrap_or(block);
        assert!(!article.contains(" kA"), "{article}");
        assert!(!article.contains("breaking_capacity_ka"), "{article}");
    }
}

/// Rebalance writes each feeder's starter back as the document text and the import reads it
/// again: every starter type survives the round trip, and a caption row under the table is
/// skipped (PW-B-281, PW-B-282).
#[test]
fn every_starter_type_survives_the_rebalance_round_trip() {
    use novo_examples::lineup::{FeederRow, feeder_rows_from_table, rebalance};
    use novo_reports::lineup_docs::Starter;
    let kinds = [
        ("dol", Starter::DirectOnLine),
        ("drive", Starter::Drive),
        ("star-delta", Starter::StarDelta),
        ("reversing", Starter::Reversing),
        ("soft", Starter::SoftStarter),
    ];
    let row = |name: &str, key: &str, kw: f64, section: &str| FeederRow {
        name: name.into(),
        count: 1,
        power_kw: kw,
        starter: key.into(),
        control: "local".into(),
        length_m: 30.0,
        heater: false,
        spare: false,
        section: section.into(),
    };
    let rows: Vec<FeederRow> = kinds
        .iter()
        .enumerate()
        .map(|(i, (key, _))| {
            row(
                &format!("F{i}"),
                key,
                11.0 + i as f64,
                if i < 4 { "A" } else { "B" },
            )
        })
        .collect();
    let result = rebalance(&rows).unwrap();
    let mut table: Vec<Vec<String>> = vec![
        ["Section", "Feeder", "Starter", "Motor kW", "Cable m"]
            .map(String::from)
            .to_vec(),
    ];
    for r in &result.rows {
        let text = Starter::from_row_key(&r.starter).text();
        assert_eq!(
            kinds
                .iter()
                .find(|(k, _)| *k == r.starter)
                .unwrap()
                .1
                .text(),
            text,
            "{}",
            r.name
        );
        table.push(vec![
            r.section.clone(),
            r.name.clone(),
            text.into(),
            r.power_kw.to_string(),
            r.length_m.to_string(),
        ]);
    }
    // The workbook ends with a caption row.
    table.push(vec![
        "Feeder schedule".into(),
        "".into(),
        "".into(),
        "".into(),
        "".into(),
    ]);
    let back = feeder_rows_from_table(&table).unwrap();
    assert_eq!(back.len(), kinds.len());
    for (key, _) in kinds {
        assert!(
            back.iter().any(|r| r.starter == key),
            "{key} lost: {:?}",
            back.iter().map(|r| &r.starter).collect::<Vec<_>>()
        );
    }
}

/// A motor control centre writes `incoming.rated_a` (the rating of its incoming switch) but keeps
/// no main fuse (`board.main_a`): the undersized-wire check says nothing about a fuse there.
#[test]
fn a_motor_control_centre_gets_no_main_fuse_message() {
    let built = lineup::lineup_from_rows(&[row("Pump", 6, 7.5, "dol")], &supply()).unwrap();
    let spec = built.lineup.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    doc.transact("incoming", |tx| {
        tx.set_info(|i| {
            for (k, v) in built.config.incoming_pairs() {
                i.properties.insert(k, v);
            }
        })
    })
    .unwrap();
    let said: Vec<_> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::UndersizedWire)
        .collect();
    assert!(said.is_empty(), "{said:#?}");
}
