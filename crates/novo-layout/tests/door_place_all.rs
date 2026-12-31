//! A device on the door has its coordinates on the door: it takes no room on the plate.
use novo_core::{DeviceTag, MountingPlate, Project, StructureId, Value};
use novo_layout::autoplan::plan;
use novo_layout::enclosure::{Door, Enclosure, Hinge};
use novo_layout::model::{apply_plan, load, set_enclosure, set_plate};
use novo_layout::rules::RuleSet;
use novo_layout::surfaces::SURFACE_PROPERTY;

/// A plate with room for two 100 x 100 parts, and a door.
fn project() -> (Project, StructureId) {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(100.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(100.0)))?;
            for n in 1..=2 {
                let d = tx.add_device(DeviceTag::parse(&format!("=A1+CAB1-K{n}")).unwrap(), "")?;
                tx.assign_part(d, part)?;
            }
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 250.0,
                    height: 200.0,
                    margin: 10.0,
                },
            )?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 300.0,
                    height: 300.0,
                    depth: 200.0,
                    plate_setback: 20.0,
                    door: Some(Door {
                        hinge: Hinge::Right,
                        max_angle: 120.0,
                        inner_depth: 0.0,
                    }),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            Ok(cab)
        })
        .unwrap();
    (p, cab)
}

#[test]
fn place_all_uses_the_plate_under_a_door_devices_coordinates() {
    let (mut p, cab) = project();
    let layout = load(&p, cab).unwrap();
    let (first, _) = plan(&p, cab, &layout, &RuleSet::standard());
    assert_eq!(first.placements.len(), 2, "{:?}", first.unplaced);
    p.transact("place", |tx| apply_plan(tx, cab, &first))
        .unwrap();
    // -K1 moves to the door and keeps its coordinates, so the door has it where the plate had it.
    let k1 = first.placements[0].id;
    let stored = p
        .all::<novo_core::CabinetPlacement>()
        .find(|q| q.device.raw() == k1)
        .map(|q| q.id)
        .unwrap();
    p.transact("door", |tx| {
        tx.update::<novo_core::CabinetPlacement>(stored, |q| {
            q.properties
                .insert(SURFACE_PROPERTY.into(), Value::Text("door".into()));
        })
    })
    .unwrap();
    // -K2 comes off the plate and Place all has the whole plate for it again.
    let mut layout = load(&p, cab).unwrap();
    assert_eq!(layout.on_plate().len(), 1);
    layout.placements.retain(|q| q.id == k1);
    let (again, why) = plan(&p, cab, &layout, &RuleSet::standard());
    assert!(again.unplaced.is_empty(), "{:?}", why.unplaced);
    let spot = |plan: &novo_layout::plan::Plan| (plan.placements[0].x, plan.placements[0].y);
    let alone = {
        layout.placements.clear();
        let (mut p2, c2) = project();
        p2.transact("one", |tx| {
            let d = tx
                .project()
                .devices()
                .find(|d| d.tag.to_string().ends_with("-K1"))
                .map(|d| d.id)
                .unwrap();
            tx.remove(d)
        })
        .unwrap();
        plan(&p2, c2, &load(&p2, c2).unwrap(), &RuleSet::standard()).0
    };
    assert_eq!(spot(&again), spot(&alone), "planned as on an empty plate");
}

/// Without an inside size there is no door: a button stays unplaced and the split says why. One
/// whose Mounted setting says plate still goes there.
#[test]
fn without_a_door_a_button_stays_unplaced_unless_mounted_says_plate() {
    let (mut p, cab) = project();
    p.transact("buttons", |tx| {
        let part = tx.add_part("ACME", "B22")?;
        tx.set_property(part, "width_mm", Some(Value::Float(30.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(30.0)))?;
        for n in 1..=2 {
            let d = tx.add_device(DeviceTag::parse(&format!("=A1+CAB1-S{n}")).unwrap(), "")?;
            tx.assign_part(d, part)?;
            if n == 2 {
                tx.set_property(
                    d,
                    novo_layout::site::SITE_KEY,
                    Some(Value::Text("plate".into())),
                )?;
            }
        }
        Ok(())
    })
    .unwrap();
    let mut layout = load(&p, cab).unwrap();
    layout.enclosure = None;
    let split = novo_layout::autoplan::surface_split(&p, cab, &layout);
    let id = |end: &str| {
        p.devices()
            .find(|d| d.tag.to_string().ends_with(end))
            .map(|d| d.id.raw())
            .unwrap()
    };
    let on_plate: Vec<u64> = split.plate.iter().map(|s| s.id).collect();
    assert!(!on_plate.contains(&id("-S1")), "{on_plate:?}");
    assert!(on_plate.contains(&id("-S2")), "{on_plate:?}");
    assert_eq!(on_plate.len(), 3);
    assert!(split.others.is_empty());
    assert!(
        split
            .problems
            .iter()
            .any(|x| x.starts_with("1 pilot device")
                && x.contains("belongs on the door and stays unplaced")),
        "{:?}",
        split.problems
    );
}
