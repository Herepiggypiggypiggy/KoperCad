//! Place all keeps door devices clear of what stands behind them over the whole swing.
use novo_core::{DeviceTag, MountingPlate, Project, StructureId, Value};
use novo_layout::enclosure::{Door, Enclosure, Hinge};
use novo_layout::model::{
    clear_door_swing, load, place_device, set_enclosure, set_plate, set_surface,
};

/// -K1 stands on the plate and reaches almost to the door; -H1 sits on the door in front of it.
fn project(deep_width: f64, deep_height: f64) -> (Project, StructureId, u64) {
    let mut p = Project::new("t");
    let (ids, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let mut add = |name: &str, w: f64, h: f64, d: f64| {
                let part = tx.add_part("ACME", name)?;
                tx.set_property(part, "width_mm", Some(Value::Float(w)))?;
                tx.set_property(part, "height_mm", Some(Value::Float(h)))?;
                tx.set_property(part, "depth_mm", Some(Value::Float(d)))?;
                let dev =
                    tx.add_device(DeviceTag::parse(&format!("=A1+CAB1-{name}")).unwrap(), "")?;
                tx.assign_part(dev, part)?;
                Ok::<_, novo_core::ModelError>(dev.raw())
            };
            let deep = add("K1", deep_width, deep_height, 170.0)?;
            let lamp = add("H1", 30.0, 30.0, 40.0)?;
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 380.0,
                    height: 380.0,
                    margin: 0.0,
                },
            )?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 400.0,
                    height: 400.0,
                    depth: 200.0,
                    plate_setback: 20.0,
                    door: Some(Door {
                        hinge: Hinge::Left,
                        max_angle: 120.0,
                        inner_depth: 0.0,
                    }),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            place_device(tx, cab, deep, 0.0, 0.0, false)?;
            place_device(tx, cab, lamp, 50.0, 50.0, false)?;
            set_surface(tx, cab, lamp, "door")?;
            Ok((cab, lamp))
        })
        .unwrap();
    (p, ids.0, ids.1)
}

#[test]
fn a_door_device_moves_clear_of_the_whole_swing() {
    let (mut p, cab, _) = project(150.0, 150.0);
    assert!(!load(&p, cab).unwrap().swing_report().unwrap().is_clean());
    let (stuck, _) = p
        .transact("clear", |tx| clear_door_swing(tx, cab, None))
        .unwrap();
    assert!(stuck.is_empty());
    let after = load(&p, cab).unwrap().swing_report().unwrap();
    assert!(after.is_clean(), "{:?}", after.hits);
}

#[test]
fn a_door_device_with_no_clear_place_is_named_and_stays() {
    let (mut p, cab, lamp) = project(380.0, 380.0);
    let before = load(&p, cab).unwrap().door_devices[0].rect;
    let (stuck, _) = p
        .transact("clear", |tx| clear_door_swing(tx, cab, None))
        .unwrap();
    assert_eq!(stuck, vec![lamp]);
    assert_eq!(load(&p, cab).unwrap().door_devices[0].rect, before);
}

#[test]
fn a_door_device_placed_by_hand_stays_and_is_named() {
    let (mut p, cab, lamp) = project(150.0, 150.0);
    let before = load(&p, cab).unwrap().door_devices[0].rect;
    let (stuck, _) = p
        .transact("clear", |tx| clear_door_swing(tx, cab, Some(&[])))
        .unwrap();
    assert_eq!(stuck, vec![lamp]);
    assert_eq!(load(&p, cab).unwrap().door_devices[0].rect, before);
}

#[test]
fn a_moved_device_stays_on_a_smaller_door() {
    let (mut p, cab, lamp) = project(150.0, 150.0);
    let (stuck, _) = p
        .transact("clear", |tx| {
            let size = Value::Text("250 250 0".into());
            tx.set_property(cab, "surface.door", Some(size))?;
            clear_door_swing(tx, cab, Some(&[lamp]))
        })
        .unwrap();
    assert!(stuck.is_empty(), "{stuck:?}");
    let at = load(&p, cab).unwrap().door_devices[0].rect;
    assert!(at.right() <= 250.0 && at.y + at.h <= 250.0, "{at:?}");
}
