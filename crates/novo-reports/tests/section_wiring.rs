//! Wires between two sections of one cabinet line-up go through the side walls and have a whole
//! length (`docs/design/section-wiring.md`).

use novo_core::{DeviceTag, Document, MountingPlate, Point, RailKind, StructureId};
use novo_reports::wire_cut_jobs;
use novo_routing::lineup;
use novo_tests::{MotorStarter, motor_starter};

fn plate(w: f64, h: f64) -> Option<MountingPlate> {
    Some(MountingPlate {
        width: w,
        height: h,
        margin: 10.0,
    })
}

/// Section +CAB (X1, F1, K1) and section +FLD (M1) as two bays; `middle` adds an empty bay between.
fn row(
    middle: bool,
) -> (
    Document,
    MotorStarter,
    StructureId,
    StructureId,
    Option<StructureId>,
) {
    let mut doc = Document::default();
    let h = motor_starter(&mut doc).expect("fixture builds");
    let (ids, _) = doc
        .transact("Sections", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
            tx.set_plate(cab, plate(800.0, 600.0))?;
            tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
            tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
            tx.place_device(h.x1, cab, Point::new(300.0, 400.0), false, None)?;
            let duct = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
            tx.set_rail_size(duct, 700.0, 50.0, 60.0)?;
            let fld = tx.add_structure(DeviceTag::parse("+FLD")?, "Field", true)?;
            tx.set_plate(fld, plate(400.0, 300.0))?;
            tx.place_device(h.m1, fld, Point::new(150.0, 100.0), false, None)?;
            let mid = if middle {
                let m = tx.add_structure(DeviceTag::parse("+MID")?, "Middle", true)?;
                tx.set_plate(m, plate(500.0, 300.0))?;
                Some(m)
            } else {
                None
            };
            lineup::set_place(tx, cab, Some(("Row", 0)), None)?;
            lineup::set_place(tx, fld, Some(("Row", 2)), Some(120.0))?;
            if let Some(m) = mid {
                lineup::set_place(tx, m, Some(("Row", 1)), None)?;
            }
            Ok((cab, fld, mid))
        })
        .expect("layout");
    (doc, h, ids.0, ids.1, ids.2)
}

/// The motor cable states no length, so the wire's own way decides.
fn no_run(doc: &mut Document, h: &MotorStarter) {
    let cable = doc
        .project()
        .cable_of_wire(h.motor_wires[0])
        .expect("cable");
    doc.transact("Cable run", |tx| {
        tx.update::<novo_core::Cable>(cable, |c| c.length_m = None)
    })
    .unwrap();
}

#[test]
fn a_wire_between_two_sections_has_a_whole_length() {
    let (doc, _h, cab, fld, _) = row(false);
    let routed = novo_routing::model::route_project(doc.project());
    assert!(!routed.cross_legs.is_empty(), "the motor wires cross");
    for (id, plates) in &routed.cross_legs {
        assert_eq!(plates, &[cab, fld]);
        assert!(!routed.unrouted.contains(id), "wire {id} is routed");
        let t = &routed.transits[id];
        assert_eq!(t.walls, 1);
        assert!(t.between.is_empty());
        let legs: f64 = [cab, fld]
            .iter()
            .map(|s| routed.cross_routes[&(*id, *s)].length_mm)
            .sum();
        let whole = routed.whole_length(*id).unwrap();
        assert!((whole - legs - t.length_mm).abs() < 1e-6);
        // Leaves by the side facing the other section, at the stated height.
        let near = &routed.cross_routes[&(*id, cab)];
        assert_eq!(near.points.last().map(|p| p.x), Some(800.0));
        let far = &routed.cross_routes[&(*id, fld)];
        assert_eq!(far.points.first().map(|p| (p.x, p.y)), Some((0.0, 120.0)));
    }
}

#[test]
fn the_wire_list_uses_the_whole_length_and_says_across_sections() {
    let (mut doc, h, _cab, _fld, _) = row(false);
    no_run(&mut doc, &h);
    let routed = novo_routing::model::route_project(doc.project());
    let jobs = wire_cut_jobs(doc.project());
    let job = jobs
        .iter()
        .find(|j| j.end_a.designation == "=A1+CAB-X1:1" && j.end_b.designation == "=A1+FLD-M1:U1")
        .expect("the X1 to M1 wire");
    assert_eq!(job.basis, "~ across sections (width assumed)");
    assert!(job.length_mm >= 30.0, "{}", job.length_mm);
    let whole = routed
        .transits
        .keys()
        .map(|id| routed.whole_length(*id).unwrap())
        .fold(f64::MAX, f64::min);
    assert!(
        job.length_mm >= whole.floor(),
        "{} vs {whole}",
        job.length_mm
    );
}

#[test]
fn a_section_between_adds_its_full_width() {
    let (mut doc, h, _cab, _fld, mid) = row(true);
    no_run(&mut doc, &h);
    let (plain, ..) = row(false);
    let mid = mid.unwrap();
    let routed = novo_routing::model::route_project(doc.project());
    let flat = novo_routing::model::route_project(plain.project());
    let (id, t) = routed.transits.iter().next().unwrap();
    assert_eq!(t.between, vec![mid]);
    assert_eq!(t.walls, 2);
    assert!(
        t.estimate,
        "no enclosure is chosen, so the widths are assumed"
    );
    let flat_t = &flat.transits[id];
    // The middle bay: its plate 500 mm plus the assumed 50 mm each side, and one more wall.
    assert!((t.length_mm - flat_t.length_mm - 600.0 - lineup::PASSAGE_MM).abs() < 1e-6);
    let job = wire_cut_jobs(doc.project())
        .into_iter()
        .find(|j| j.end_b.designation == "=A1+FLD-M1:U1")
        .unwrap();
    assert_eq!(job.basis, "~ across sections (width assumed)");
}

#[test]
fn sections_in_different_rows_stay_unrouted() {
    let (mut doc, _h, _cab, fld, _) = row(false);
    doc.transact("Other row", |tx| {
        lineup::set_place(tx, fld, Some(("Other", 0)), None)
    })
    .unwrap();
    let routed = novo_routing::model::route_project(doc.project());
    assert!(routed.transits.is_empty());
    assert!(routed.cross_legs.is_empty(), "no entry points either");
}

#[test]
fn a_full_wall_is_a_finding() {
    let (mut doc, _h, cab, _fld, _) = row(false);
    doc.transact("Small opening", |tx| {
        tx.set_property(
            cab,
            lineup::PASSAGE_AREA,
            Some(novo_core::Value::Float(10.0)),
        )
    })
    .unwrap();
    let problems = novo_checks::check(doc.project());
    assert!(
        problems
            .iter()
            .any(|p| p.message.contains("The wall between +CAB and +FLD")),
        "{:?}",
        problems.iter().map(|p| &p.message).collect::<Vec<_>>()
    );
}

fn busbar(doc: &mut Document, s: StructureId, amps: f64) {
    doc.transact("Busbar", |tx| {
        let id = tx.add_rail(s, 20.0, 20.0, 300.0, RailKind::Busbar)?;
        tx.update::<novo_core::Rail>(id, |r| {
            r.properties
                .insert("busbar.current_a".into(), novo_core::Value::Float(amps));
        })
    })
    .unwrap();
}

fn busbar_findings(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::SectionBusbar)
        .map(|p| p.message)
        .collect()
}

#[test]
fn a_busbar_that_skips_a_section_is_a_gap() {
    let (mut doc, _h, cab, fld, mid) = row(true);
    assert!(busbar_findings(&doc).is_empty(), "no bar, no finding");
    busbar(&mut doc, cab, 400.0);
    assert!(
        busbar_findings(&doc).is_empty(),
        "a bar in one section only"
    );
    busbar(&mut doc, fld, 400.0);
    let found = busbar_findings(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("+MID") && found[0].contains("not continuous"));
    busbar(&mut doc, mid.unwrap(), 400.0);
    assert!(busbar_findings(&doc).is_empty());
}

#[test]
fn neighbours_with_different_currents_say_which_limits_the_run() {
    let (mut doc, _h, cab, fld, mid) = row(true);
    busbar(&mut doc, cab, 630.0);
    busbar(&mut doc, mid.unwrap(), 400.0);
    busbar(&mut doc, fld, 400.0);
    let found = busbar_findings(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("limited to 400 A"), "{}", found[0]);
}

#[test]
fn the_busbar_run_adds_bars_and_the_ways_between_them() {
    let (mut doc, _h, cab, fld, mid) = row(true);
    let mid = mid.unwrap();
    assert!(novo_routing::lineup::bar_runs(doc.project()).is_empty());
    busbar(&mut doc, cab, 630.0);
    busbar(&mut doc, mid, 400.0);
    busbar(&mut doc, fld, 630.0);
    let runs = novo_routing::lineup::bar_runs(doc.project());
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert_eq!(run.sections.len(), 3);
    assert_eq!(run.links.len(), 2);
    assert_eq!(run.limit_a, Some(400.0));
    let want: f64 = 3.0 * 300.0 + run.links.iter().map(|t| t.length_mm).sum::<f64>();
    assert!(
        (run.length_mm - want).abs() < 1e-6,
        "{} vs {want}",
        run.length_mm
    );
    assert!(run.links.iter().all(|t| t.walls == 1));
    assert!(novo_routing::lineup::bar_run_of(doc.project(), mid).is_some());
}
