//! A run of cables in parallel (wire property `parallel`) is bought, cut, crimped and labelled once per
//! cable: every list that counts wires or wire ends must show three times the numbers when each wire
//! is three cables. One test takes the same project through every list.

use novo_core::{DeviceTag, Document, MountingPlate, Point, RailKind, Value, Wire};
use novo_reports::kitting::{KitSettings, kit_plan};
use novo_reports::{
    FerruleStandard, Labels, Report, TERMINATION_A_KEY, TERMINATION_B_KEY, bare_ends, crimp_list,
    ends_with_stated_processing, ends_without_ferrule, ferrule_counts, hookup_cut_mm,
    wire_cut_jobs, wire_it_plan, wire_pieces,
};
use novo_tests::motor_starter;

fn cabinet() -> Document {
    let mut doc = Document::default();
    let h = motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Cabinet", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 800.0,
                height: 600.0,
                margin: 10.0,
            }),
        )?;
        tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
        tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
        let duct = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
        tx.set_rail_size(duct, 700.0, 50.0, 60.0)?;
        Ok(())
    })
    .expect("layout");
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Sizes", |tx| {
        for id in wires {
            tx.update::<Wire>(id, |w| {
                w.cross_section_mm2 = Some(1.5);
                w.color = Some("BK".into());
            })?;
        }
        Ok(())
    })
    .expect("sizes");
    // One ring lug at one end, one bare end at another, so that the lug and bare counts are not zero.
    let jobs = wire_cut_jobs(doc.project());
    let (a, b) = (jobs[0].wires[0], jobs[1].wires[0]);
    doc.transact("Ends", |tx| {
        tx.set_property(a, TERMINATION_A_KEY, Some(Value::Text("ring M5".into())))?;
        tx.set_property(b, TERMINATION_B_KEY, Some(Value::Text("bare".into())))
    })
    .expect("ends");
    doc
}

/// Everything the lists count, for one project.
#[derive(Debug)]
struct Counts {
    wires: usize,
    hookup_mm: f64,
    ferrule_ends: usize,
    crimp_ends: usize,
    crimp_pieces: usize,
    bare: usize,
    stated: usize,
    unferruled: (usize, usize),
    cut_labels: usize,
    steps: usize,
    wire_it_cut_mm: f64,
    reel_wires: usize,
    reel_metres: f64,
}

fn counts(doc: &Document) -> Counts {
    let project = doc.project();
    let standard = FerruleStandard::of(project);
    let jobs = wire_cut_jobs(project);
    let crimp = crimp_list(&jobs, &standard);
    let labels = Labels.generate(project);
    let plan = kit_plan(project, &KitSettings::of(project));
    let wire_it = wire_it_plan(project);
    Counts {
        wires: wire_pieces(&jobs),
        hookup_mm: hookup_cut_mm(&jobs),
        ferrule_ends: ferrule_counts(&jobs, &standard)
            .iter()
            .map(|f| f.ends)
            .sum(),
        crimp_ends: crimp.iter().map(|c| c.ends).sum(),
        crimp_pieces: crimp.iter().map(|c| c.pieces).sum(),
        bare: bare_ends(&jobs),
        stated: ends_with_stated_processing(&jobs),
        unferruled: ends_without_ferrule(&jobs),
        cut_labels: labels.section("cuts").expect("cut labels").rows.len(),
        steps: wire_it.steps.iter().map(|s| s.pieces as usize).sum(),
        wire_it_cut_mm: wire_it.steps.iter().map(|s| s.cut_to_do_mm()).sum(),
        reel_wires: plan.reels.iter().map(|g| g.wires).sum(),
        reel_metres: plan.reels.iter().map(|g| g.metres).sum(),
    }
}

#[test]
fn three_cables_in_parallel_are_counted_three_times_in_every_list() {
    let mut doc = cabinet();
    let one = counts(&doc);
    assert!(one.wires > 5 && one.bare == 1 && one.stated == 1, "{one:?}");

    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Parallel", |tx| {
        for w in wires {
            tx.set_property(w, "parallel", Some(Value::Int(3)))?;
        }
        Ok(())
    })
    .expect("parallel");
    let three = counts(&doc);

    assert_eq!(three.wires, 3 * one.wires, "wires to cut");
    assert!(
        (three.hookup_mm - 3.0 * one.hookup_mm).abs() < 1e-6,
        "hookup wire to pull"
    );
    assert_eq!(three.ferrule_ends, 3 * one.ferrule_ends, "ferrule ends");
    assert_eq!(three.crimp_ends, 3 * one.crimp_ends, "crimp list ends");
    assert!(
        three.crimp_pieces >= 2 * one.crimp_pieces,
        "crimp list pieces: {} against {}",
        three.crimp_pieces,
        one.crimp_pieces
    );
    assert_eq!(three.bare, 3 * one.bare, "bare ends");
    assert_eq!(three.stated, 3 * one.stated, "ends with a stated lug");
    assert_eq!(
        three.unferruled.0,
        3 * one.unferruled.0,
        "ends with unknown size"
    );
    assert_eq!(
        three.unferruled.1,
        3 * one.unferruled.1,
        "ends left without ferrule"
    );
    assert_eq!(three.cut_labels, 3 * one.cut_labels, "cut piece labels");
    assert_eq!(three.steps, 3 * one.steps, "Wire-it steps");
    assert!(
        (three.wire_it_cut_mm - 3.0 * one.wire_it_cut_mm).abs() < 1e-6,
        "Wire-it wire to cut"
    );
    assert_eq!(
        three.reel_wires,
        3 * one.reel_wires,
        "wires cut from the reels"
    );
    assert!(
        (three.reel_metres - 3.0 * one.reel_metres).abs() < 1e-6,
        "metres from the reels"
    );
}

#[test]
fn a_single_run_reads_the_property_like_the_shared_reader() {
    let mut doc = cabinet();
    let first = wire_cut_jobs(doc.project())[0].wires[0];
    let before = wire_pieces(&wire_cut_jobs(doc.project()));
    // A float written by a generator counts like a whole number; zero counts as one.
    doc.transact("Parallel", |tx| {
        tx.set_property(first, "parallel", Some(Value::Float(2.0)))
    })
    .expect("parallel");
    assert_eq!(wire_pieces(&wire_cut_jobs(doc.project())), before + 1);
    doc.transact("Parallel", |tx| {
        tx.set_property(first, "parallel", Some(Value::Int(0)))
    })
    .expect("parallel");
    assert_eq!(wire_pieces(&wire_cut_jobs(doc.project())), before);
}

/// The "Used mm²" of the duct in the Duct fill sheet, summed over its rows.
fn duct_used_mm2(doc: &Document) -> f64 {
    let out = novo_reports::WireCut.generate(doc.project());
    let fill = out
        .sections
        .iter()
        .find(|s| s.key == "ducts")
        .expect("sheet");
    fill.text_rows()
        .iter()
        .filter_map(|r| r.get(2)?.replace(',', "").trim().parse::<f64>().ok())
        .sum()
}

#[test]
fn cables_in_parallel_fill_the_duct_with_all_of_their_bodies() {
    let mut doc = cabinet();
    let one = duct_used_mm2(&doc);
    assert!(one > 0.0, "the fixture routes wires through the duct");
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Parallel", |tx| {
        for id in &wires {
            tx.set_property(*id, "parallel", Some(Value::Int(3)))?;
        }
        Ok(())
    })
    .expect("parallel");
    // Three bodies of the same wire: three times the area (the diameter grows by the root of three).
    let three = duct_used_mm2(&doc);
    assert!(
        (three / one - 3.0).abs() < 0.02,
        "{one} mm2 became {three} mm2"
    );
}

#[test]
fn a_trunking_flag_that_says_no_leaves_the_wire_in_the_lists() {
    let mut doc = cabinet();
    let first = wire_cut_jobs(doc.project())[0].wires[0];
    let before = wire_pieces(&wire_cut_jobs(doc.project()));
    doc.transact("Trunking", |tx| {
        tx.set_property(first, "trunking", Some(Value::Bool(false)))
    })
    .expect("flag");
    assert_eq!(wire_pieces(&wire_cut_jobs(doc.project())), before);
    doc.transact("Trunking", |tx| {
        tx.set_property(first, "trunking", Some(Value::Bool(true)))
    })
    .expect("flag");
    assert_eq!(wire_pieces(&wire_cut_jobs(doc.project())), before - 1);
}

fn set_all(doc: &mut Document, section: f64, parallel: i64) {
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Sections", |tx| {
        for id in wires {
            tx.update::<Wire>(id, |w| w.cross_section_mm2 = Some(section))?;
            tx.set_property(id, "parallel", Some(Value::Int(parallel)))?;
        }
        Ok(())
    })
    .expect("sections");
}

fn overfull(doc: &Document) -> bool {
    novo_checks::check(doc.project())
        .iter()
        .any(|p| p.kind == novo_checks::ProblemKind::OverfullDuct)
}

#[test]
fn cables_in_parallel_too_thick_for_a_duct_run_beside_it_and_do_not_fill_it() {
    // The duct is 50 x 60 mm with half of it allowed: 1500 mm2. Find the wire size whose wires fill it
    // between a third and all of it, so that one cable of each passes and three of each do not.
    let mut doc = cabinet();
    let sizes = [
        1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0, 95.0, 120.0, 150.0, 185.0, 240.0,
        300.0,
    ];
    let mut chosen = None;
    for section in sizes {
        set_all(&mut doc, section, 1);
        let used = duct_used_mm2(&doc);
        if used <= 1500.0 && used * 3.0 > 1500.0 * 1.05 {
            chosen = Some(section);
            break;
        }
    }
    let section = chosen.expect("a size fills the duct between a third and all of it");
    set_all(&mut doc, section, 1);
    assert!(!overfull(&doc), "one cable of each fits at {section} mm2");
    set_all(&mut doc, section, 3);
    // Three cables of 150 mm2 side by side are one wire of 26 mm: no wiring duct, so they run in
    // the cable compartment beside it and take no room in the duct.
    assert!(
        !overfull(&doc),
        "three cables of each at {section} mm2 run beside the duct"
    );
}
