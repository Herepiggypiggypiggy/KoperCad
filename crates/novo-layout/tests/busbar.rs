//! Busbars are obstacles for Place all, the sizing and the fit report.
use novo_core::{Command, DeviceTag, MountingPlate, Project, RailKind, StructureId, Value};
use novo_layout::autoplan::plan;
use novo_layout::fit::{candidates, report_of};
use novo_layout::model::{apply_plan, load, set_plate};
use novo_layout::rules::RuleSet;
use novo_layout::sizing::{EnclosureCatalog, SizingRequest};
use novo_layout::{BUSBAR_KEEPOUT_MM, busbar_hits};

fn project(bar: bool) -> (Project, StructureId) {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            for n in 1..=9 {
                let d = tx.add_device(DeviceTag::parse(&format!("=A1+CAB1-K{n}")).unwrap(), "")?;
                tx.assign_part(d, part)?;
            }
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 500.0,
                    height: 500.0,
                    margin: 10.0,
                },
            )?;
            if bar {
                // A level bar across the middle of the plate, 30 mm wide.
                tx.execute(Command::AddRail {
                    structure: cab,
                    x: 10.0,
                    y: 250.0,
                    length: 480.0,
                    kind: RailKind::Busbar,
                    vertical: false,
                    width: 30.0,
                    height: 10.0,
                })?;
            }
            Ok(cab)
        })
        .unwrap();
    (p, cab)
}

#[test]
fn a_busbar_is_loaded_with_its_keep_out() {
    let (p, cab) = project(true);
    let l = load(&p, cab).unwrap();
    assert_eq!(l.busbars.len(), 1);
    assert_eq!(l.busbars[0].keep_out, BUSBAR_KEEPOUT_MM);
    assert!(l.rails.is_empty() && l.ducts.is_empty());
}

#[test]
fn place_all_keeps_every_device_out_of_the_bar_and_its_keep_out() {
    let (mut p, cab) = project(true);
    let layout = load(&p, cab).unwrap();
    let (pl, _) = plan(&p, cab, &layout, &RuleSet::default());
    assert!(pl.unplaced.is_empty());
    p.transact("place", |tx| apply_plan(tx, cab, &pl)).unwrap();
    let placed = load(&p, cab).unwrap();
    assert_eq!(placed.placements.len(), 9);
    assert!(busbar_hits(&placed.busbars, &placed.placements).is_empty());
    let r = report_of(&placed);
    assert_eq!((r.busbars, r.busbar_hits, r.defects()), (1, 0, 0));
    assert!(r.occupied > r.device_fill, "the bar counts as occupied");
    assert!(placed.report().busbar_hits.is_empty());
}

#[test]
fn a_device_over_the_keep_out_is_a_hit_and_a_defect() {
    let (mut p, cab) = project(true);
    let layout = load(&p, cab).unwrap();
    let (pl, _) = plan(&p, cab, &layout, &RuleSet::default());
    p.transact("place", |tx| apply_plan(tx, cab, &pl)).unwrap();
    let mut l = load(&p, cab).unwrap();
    // Move one device onto the bar.
    l.placements[0].x = 100.0;
    l.placements[0].y = 230.0;
    let r = report_of(&l);
    assert_eq!(r.busbar_hits, 1);
    assert!(r.defects() >= 1);
    assert!(!l.report().is_clean());
    // Just outside the keep-out is fine.
    let bar = l.busbars[0].footprint();
    l.placements[0].y = bar.bottom() + BUSBAR_KEEPOUT_MM;
    assert!(busbar_hits(&l.busbars, &l.placements[..1]).is_empty());
}

#[test]
fn sizing_counts_the_bar_and_rejects_a_plate_that_cannot_hold_it() {
    let (p, cab) = project(true);
    let (bare, bare_cab) = project(false);
    let mut catalog = EnclosureCatalog::new();
    catalog.add_starter();
    let req = SizingRequest::default();
    let tpl = novo_layout::enclosure::Enclosure {
        width: 600.0,
        height: 600.0,
        depth: 250.0,
        plate_setback: 0.0,
        door: None,
        front_clearance: None,
        hinge_side_clearance: None,
    };
    let with = candidates(&p, cab, &catalog, &req, &RuleSet::default(), &tpl);
    let without = candidates(&bare, bare_cab, &catalog, &req, &RuleSet::default(), &tpl);
    assert!(!without.is_empty());
    // The bar is 480 mm long: no plate narrower than that (plus margins) is a candidate, and
    // the first one is never smaller than without the bar.
    for c in &with {
        assert!(c.size.plate_usable().0 >= 480.0, "{}", c.size.name);
        let l = {
            let mut q = p.clone();
            let cc = c.clone();
            q.transact("a", |tx| novo_layout::fit::apply(tx, cab, &cc, &tpl))
                .unwrap();
            load(&q, cab).unwrap()
        };
        assert_eq!(report_of(&l).busbar_hits, 0);
    }
    assert!(with.len() <= without.len());
    if let (Some(a), Some(b)) = (with.first(), without.first()) {
        assert!(a.size.plate_area() >= b.size.plate_area());
    }
}
