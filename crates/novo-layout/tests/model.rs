use novo_core::{DeviceTag, MountingPlate, Project, StructureId, Value};
use novo_layout::model::{
    apply_plan, candidates, device_size, load, place_device, rotate_device, set_plate,
    unplace_device,
};

fn project() -> (Project, StructureId) {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            for tag in ["=A1+CAB1-K1", "=A2+CAB1-K2", "=A1+CAB1-Q1", "=A1+FIELD-M1"] {
                let d = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                if tag != "=A2+CAB1-K2" {
                    tx.assign_part(d, part)?;
                }
            }
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 400.0,
                    height: 400.0,
                    margin: 10.0,
                },
            )?;
            Ok(cab)
        })
        .unwrap();
    (p, cab)
}

#[test]
fn candidates_are_the_devices_at_the_location_across_function_groups() {
    let (p, cab) = project();
    let c = candidates(&p, cab);
    assert_eq!(c.len(), 3); // not the FIELD motor
    let guessed = c.iter().filter(|c| c.size.guessed).count();
    assert_eq!(guessed, 1); // K2 has no part
    let d = p.all::<novo_core::Device>().next().unwrap();
    assert!(!device_size(&p, d).guessed);
}

#[test]
fn no_plate_means_no_layout() {
    let mut p = Project::new("t");
    let (s, _) = p
        .transact("s", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB2").unwrap(), "", true)
        })
        .unwrap();
    assert!(load(&p, s).is_none());
}

#[test]
fn place_all_is_one_undo_step_and_reloads_as_the_planned_layout() {
    let (mut p, cab) = project();
    let layout = load(&p, cab).unwrap();
    let cands = candidates(&p, cab);
    let plan = layout.preview(&cands);
    assert_eq!(plan.placements.len(), 3);
    let (_, tx) = p
        .transact("Place all", |tx| apply_plan(tx, cab, &plan))
        .unwrap();

    let after = load(&p, cab).unwrap();
    assert_eq!(after.placements.len(), 3);
    assert!(!after.rails.is_empty());
    assert!(after.placements.iter().all(|q| q.rail.is_some()));
    assert!(after.report().is_clean());
    assert!(after.preview(&cands).placements.is_empty());

    p.apply(&tx.inverse()).unwrap();
    let undone = load(&p, cab).unwrap();
    assert!(undone.placements.is_empty() && undone.rails.is_empty());
}

#[test]
fn a_second_place_all_skips_placed_devices_and_stays_below_them() {
    let (mut p, cab) = project();
    let cands = candidates(&p, cab);
    let first = load(&p, cab).unwrap().preview(&cands[..1]);
    p.transact("one", |tx| apply_plan(tx, cab, &first)).unwrap();
    let layout = load(&p, cab).unwrap();
    let placed_bottom = layout.placements[0].footprint().bottom();
    let plan = layout.preview(&cands);
    assert_eq!(plan.placements.len(), 2);
    assert!(plan.placements.iter().all(|q| q.y >= placed_bottom));
    p.transact("rest", |tx| apply_plan(tx, cab, &plan)).unwrap();
    assert!(load(&p, cab).unwrap().report().is_clean());
}

#[test]
fn part_clearances_reach_the_clearance_check_and_a_device_can_override_them() {
    use novo_core::{Command, Device};
    let (mut p, cab) = project();
    let part = p.all::<novo_core::Part>().next().unwrap().id;
    let devices: Vec<_> = p
        .all::<Device>()
        .filter(|d| d.tag.location == ["CAB1"] && !d.parts.is_empty())
        .map(|d| d.id)
        .collect();
    let (k1, q1) = (devices[0], devices[1]);
    p.transact("place", |tx| {
        for (device, x) in [(k1, 10.0), (q1, 75.0)] {
            // 20 mm between the 45 mm wide footprints.
            tx.execute(Command::PlaceDevice {
                device,
                structure: cab,
                x,
                y: 10.0,
                rotated: false,
                rail: None,
            })?;
        }
        Ok(())
    })
    .unwrap();
    // Without data the default 10 mm gap is kept.
    assert!(load(&p, cab).unwrap().report().too_close.is_empty());

    // The part asks for 40 mm at its right; the left neighbour is its own.
    p.transact("part data", |tx| {
        tx.set_property(part, "clearance_right_mm", Some(Value::Int(40)))
    })
    .unwrap();
    let too_close = load(&p, cab).unwrap().report().too_close;
    assert_eq!(too_close.len(), 1);
    assert_eq!(too_close[0].2, 20.0);

    // A device can say it needs less than its part does (and a negative
    // value is ignored, falling back to the part).
    p.transact("override", |tx| {
        tx.set_property(k1, "clearance_right_mm", Some(Value::Float(-5.0)))?;
        tx.set_property(q1, "clearance_left_mm", Some(Value::Int(0)))
    })
    .unwrap();
    assert_eq!(load(&p, cab).unwrap().report().too_close.len(), 1);
    p.transact("override", |tx| {
        tx.set_property(k1, "clearance_right_mm", Some(Value::Int(15)))
    })
    .unwrap();
    assert!(load(&p, cab).unwrap().report().too_close.is_empty());
}

#[test]
fn place_rotate_move_and_remove_a_device() {
    let (mut p, cab) = project();
    let cands = candidates(&p, cab);
    let id = cands[0].id;
    p.transact("drop", |tx| place_device(tx, cab, id, 50.0, 60.0, false))
        .unwrap();
    let l = load(&p, cab).unwrap();
    assert_eq!(
        (
            l.placements[0].x,
            l.placements[0].y,
            l.placements[0].rotated
        ),
        (50.0, 60.0, false)
    );
    p.transact("turn", |tx| rotate_device(tx, id)).unwrap();
    assert!(load(&p, cab).unwrap().placements[0].rotated);
    p.transact("move", |tx| place_device(tx, cab, id, 100.0, 120.0, true))
        .unwrap();
    let l = load(&p, cab).unwrap();
    assert_eq!(l.placements.len(), 1);
    assert_eq!((l.placements[0].x, l.placements[0].y), (100.0, 120.0));
    p.transact("remove", |tx| unplace_device(tx, id)).unwrap();
    assert!(load(&p, cab).unwrap().placements.is_empty());
    // Turning or removing a device that is not placed does nothing.
    p.transact("noop", |tx| {
        rotate_device(tx, id)?;
        unplace_device(tx, id)
    })
    .unwrap();
}

#[test]
fn the_enclosure_is_stored_as_properties_in_one_undo_step() {
    use novo_layout::enclosure::{Door, Enclosure, Hinge};
    use novo_layout::model::{enclosure_of, set_enclosure};
    let (mut p, cab) = project();
    assert!(enclosure_of(&p, cab).is_none());
    let e = Enclosure {
        width: 600.0,
        height: 800.0,
        depth: 250.0,
        plate_setback: 20.0,
        door: Some(Door {
            hinge: Hinge::Right,
            max_angle: 110.0,
            inner_depth: 15.0,
        }),
        front_clearance: Some(500.0),
        hinge_side_clearance: None,
    };
    let (_, set) = p
        .transact("enclosure", |tx| set_enclosure(tx, cab, &e))
        .unwrap();
    assert_eq!(enclosure_of(&p, cab), Some(e));
    assert_eq!(load(&p, cab).unwrap().enclosure, Some(e));
    // One transaction: undoing it takes the whole enclosure away.
    p.apply(&set.inverse()).unwrap();
    assert!(enclosure_of(&p, cab).is_none());
    p.transact("enclosure", |tx| set_enclosure(tx, cab, &e))
        .unwrap();
    // Removing the door and a clearance takes their properties away.
    let e2 = Enclosure {
        door: None,
        front_clearance: None,
        ..e
    };
    p.transact("enclosure", |tx| set_enclosure(tx, cab, &e2))
        .unwrap();
    assert_eq!(enclosure_of(&p, cab), Some(e2));
}

#[test]
fn placed_devices_carry_the_depth_of_their_part() {
    use novo_layout::enclosure::{Enclosure, check};
    let (mut p, cab) = project();
    p.transact("depth", |tx| {
        let part = tx.add_part("ACME", "DEEP")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
        tx.set_property(part, "depth_mm", Some(Value::Float(120.0)))?;
        let d = tx.add_device(DeviceTag::parse("=A1+CAB1-K9").unwrap(), "")?;
        tx.assign_part(d, part)?;
        tx.execute(novo_core::Command::PlaceDevice {
            device: d,
            structure: cab,
            x: 20.0,
            y: 20.0,
            rotated: false,
            rail: None,
        })?;
        Ok(())
    })
    .unwrap();
    let layout = load(&p, cab).unwrap();
    let id = layout.placements[0].id;
    assert_eq!(layout.depths.get(&id), Some(&120.0));
    // Shallow enclosure: the device is too deep. No interior set: no report.
    assert!(layout.door_report().is_none());
    let e = Enclosure {
        width: 400.0,
        height: 400.0,
        depth: 100.0,
        plate_setback: 0.0,
        door: None,
        front_clearance: None,
        hinge_side_clearance: None,
    };
    let r = check(&e, &layout.plate, &[(id, layout.depths.get(&id).copied())]);
    assert_eq!(r.too_deep, vec![(id, 20.0)]);
}

/// A terminal strip made as `-X1` has no location. The only enclosure takes
/// it; with two enclosures nobody does, and `without_enclosure` names it.
#[test]
fn a_device_without_a_location_goes_to_the_only_enclosure() {
    let (mut p, cab) = project();
    let (strip, _) = p
        .transact("strip", |tx| {
            tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())
        })
        .unwrap();
    let id = strip.raw();
    assert!(candidates(&p, cab).iter().any(|c| c.id == id));
    assert!(novo_layout::model::without_enclosure(&p, cab).is_empty());

    let (second, _) = p
        .transact("second", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB2").unwrap(), "Second", true)
        })
        .unwrap();
    assert!(!candidates(&p, cab).iter().any(|c| c.id == id));
    assert!(!candidates(&p, second).iter().any(|c| c.id == id));
    assert_eq!(novo_layout::model::without_enclosure(&p, cab), vec![id]);
    assert_eq!(novo_layout::model::without_enclosure(&p, second), vec![id]);
}

#[test]
fn rails_and_ducts_that_ran_across_the_plate_follow_a_new_plate_size() {
    use novo_core::{Command, MountingPlate, RailKind};
    use novo_layout::model::{set_plate, set_plate_following};
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let plate = MountingPlate {
                width: 600.0,
                height: 800.0,
                margin: 10.0,
            };
            set_plate(tx, cab, plate)?;
            // Full width rail, full height duct, a short rail.
            for (x, y, len, vertical, kind) in [
                (10.0, 100.0, 580.0, false, RailKind::DinRail),
                (300.0, 10.0, 780.0, true, RailKind::Duct),
                (10.0, 300.0, 200.0, false, RailKind::DinRail),
            ] {
                tx.execute(Command::AddRail {
                    structure: cab,
                    x,
                    y,
                    length: len,
                    kind,
                    vertical,
                    width: 25.0,
                    height: 60.0,
                })?;
            }
            Ok(cab)
        })
        .unwrap();
    let resized = p
        .transact("grow", |tx| {
            set_plate_following(
                tx,
                cab,
                MountingPlate {
                    width: 750.0,
                    height: 950.0,
                    margin: 10.0,
                },
            )
        })
        .unwrap()
        .0;
    assert_eq!(resized, 2);
    let mut lengths: Vec<f64> = p.all::<novo_core::Rail>().map(|r| r.length).collect();
    lengths.sort_by(f64::total_cmp);
    assert_eq!(lengths, vec![200.0, 730.0, 930.0]);
    // Back to a smaller plate: the full ones shrink, nothing sticks out.
    p.transact("shrink", |tx| {
        set_plate_following(
            tx,
            cab,
            MountingPlate {
                width: 400.0,
                height: 800.0,
                margin: 10.0,
            },
        )
    })
    .unwrap();
    let longest_across = p
        .all::<novo_core::Rail>()
        .filter(|r| !r.vertical)
        .map(|r| r.x + r.length)
        .fold(0.0, f64::max);
    assert!(longest_across <= 390.0 + 1e-6, "{longest_across}");
}

#[test]
fn small_parts_are_not_planned_as_din_modules() {
    let mut p = Project::new("t");
    let (ids, _) = p
        .transact("setup", |tx| {
            let mut ids = Vec::new();
            for tag in ["-C1", "-V1", "-H1", "-P1", "-A1"] {
                ids.push(tx.add_device(DeviceTag::parse(tag).unwrap(), "")?);
            }
            Ok(ids)
        })
        .unwrap();
    let size = |i: usize| {
        let d = p.get::<novo_core::Device>(ids[i]).unwrap();
        device_size(&p, d)
    };
    assert!(size(0).guessed && size(0).width < 45.0);
    assert!(size(1).width < size(0).width);
    assert!(size(2).guessed);
    assert_eq!(size(3).width, 72.0);
    // Unknown function: still the DIN module guess.
    assert_eq!(
        (size(4).width, size(4).height),
        novo_layout::DEFAULT_FOOTPRINT_MM
    );
}

#[test]
fn a_transformer_is_sized_by_its_rating() {
    let mut p = Project::new("t");
    let (id, _) = p
        .transact("setup", |tx| {
            let d = tx.add_device(DeviceTag::parse("-X9").unwrap(), "")?;
            tx.set_property(d, "power_kva", Some(Value::Float(400.0)))?;
            Ok(d)
        })
        .unwrap();
    let s = device_size(&p, p.get::<novo_core::Device>(id).unwrap());
    assert!(s.guessed && s.width >= 1000.0, "{s:?}");
}

#[test]
fn devices_that_do_not_fit_move_to_a_new_cabinet_with_the_same_plate() {
    let (mut p, cab) = project();
    let before = candidates(&p, cab).len();
    let moved_ids: Vec<u64> = candidates(&p, cab).iter().take(2).map(|c| c.id).collect();
    let (made, _) = p
        .transact("move", |tx| {
            novo_layout::model::move_to_new_cabinet(tx, cab, &moved_ids)
        })
        .unwrap();
    let (new_id, tag, moved) = made.expect("moved");
    assert_eq!(moved, 2);
    assert_eq!(tag.location, vec!["CAB1_2".to_owned()]);
    assert_eq!(candidates(&p, cab).len(), before - 2);
    assert_eq!(candidates(&p, new_id).len(), 2);
    assert_eq!(load(&p, new_id).unwrap().plate.width, 400.0);
    // A second overflow takes the next number.
    let rest: Vec<u64> = candidates(&p, cab).iter().take(1).map(|c| c.id).collect();
    let (again, _) = p
        .transact("move", |tx| {
            novo_layout::model::move_to_new_cabinet(tx, cab, &rest)
        })
        .unwrap();
    assert_eq!(again.unwrap().1.location, vec!["CAB1_3".to_owned()]);
    // Nothing to move changes nothing.
    let (none, _) = p
        .transact("move", |tx| {
            novo_layout::model::move_to_new_cabinet(tx, cab, &[])
        })
        .unwrap();
    assert!(none.is_none());
}

#[test]
fn a_device_dropped_past_the_end_of_a_full_rail_makes_it_longer_in_one_undo_step() {
    use novo_core::{CabinetPlacement, Command, RailKind};
    let (mut p, cab) = project();
    p.transact("rail", |tx| {
        tx.execute(Command::AddRail {
            structure: cab,
            x: 10.0,
            y: 200.0,
            length: 100.0,
            kind: RailKind::DinRail,
            vertical: false,
            width: 35.0,
            height: 7.5,
        })
        .map(|_| ())
    })
    .unwrap();
    // Three devices with a part: 45 x 90 mm each (the setup has two).
    p.transact("third", |tx| {
        let part = tx.add_part("ACME", "C2")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
        let d = tx.add_device(DeviceTag::parse("=A1+CAB1-Q2").unwrap(), "")?;
        tx.assign_part(d, part)?;
        Ok(())
    })
    .unwrap();
    let with_part: Vec<u64> = candidates(&p, cab)
        .into_iter()
        .filter(|c| !c.size.guessed)
        .map(|c| c.id)
        .collect();
    assert!(with_part.len() >= 3, "{with_part:?}");
    let rail_len = |p: &Project| {
        p.all::<novo_core::Rail>()
            .find(|r| r.kind == RailKind::DinRail)
            .unwrap()
            .length
    };
    // Two fill the 100 mm rail (10 to 55 and 60 to 105).
    for (id, x) in [(with_part[0], 10.0), (with_part[1], 60.0)] {
        p.transact("fill", |tx| place_device(tx, cab, id, x, 155.0, false))
            .unwrap();
    }
    assert_eq!(rail_len(&p), 100.0);
    // The third one past the end, on the line: the rail grows to hold it.
    let (_, drop_tx) = p
        .transact("drop", |tx| {
            place_device(tx, cab, with_part[2], 125.0, 155.0, false)
        })
        .unwrap();
    let l = load(&p, cab).unwrap();
    let third = l.placements.iter().find(|q| q.id == with_part[2]).unwrap();
    let rail = l.rails.iter().find(|r| Some(r.id) == third.rail);
    assert!(rail.is_some(), "the device is mounted on the rail");
    assert!(
        rail.unwrap().length >= 125.0 + 45.0 + 10.0 - 10.0,
        "{}",
        rail.unwrap().length
    );
    assert_eq!(p.all::<CabinetPlacement>().count(), 3);
    // One undo takes the device and the extra length away together.
    p.apply(&drop_tx.inverse()).unwrap();
    assert_eq!(rail_len(&p), 100.0);
    assert_eq!(p.all::<CabinetPlacement>().count(), 2);
    // Far from the rail's end nothing grows.
    p.transact("far", |tx| {
        place_device(tx, cab, with_part[2], 250.0, 155.0, false)
    })
    .unwrap();
    assert_eq!(rail_len(&p), 100.0);
}
