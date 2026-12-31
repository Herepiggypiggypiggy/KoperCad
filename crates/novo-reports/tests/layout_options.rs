use novo_layout::rules::RuleSet;
use novo_reports::{apply_layout_option, layout_options};

#[test]
fn every_layout_places_the_starter_and_applying_one_gives_what_was_measured() {
    let mut p = novo_core::Project::new("t");
    let cab = p
        .transact("starter", |tx| {
            novo_tests::motor_starter_in(tx)?;
            let cab = tx.add_structure(
                novo_core::DeviceTag::parse("+CAB").unwrap(),
                "Cabinet",
                true,
            )?;
            tx.set_plate(
                cab,
                Some(novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                }),
            )?;
            Ok(cab)
        })
        .unwrap()
        .0;
    let before = p.to_json();
    let options = layout_options(&p, cab, &RuleSet::standard());
    assert_eq!(p.to_json(), before, "comparing changes nothing");
    let keys: Vec<_> = options.iter().map(|o| o.key).collect();
    assert_eq!(keys, ["standard", "cool", "tidy", "open"]);
    for o in &options {
        assert!(o.placed > 0, "{o:?}");
        assert!(o.wire_mm > 0.0, "{o:?}");
        assert_eq!(o.wire_problems, 0, "{o:?}");
        assert!(o.free_below_mm < 780.0, "{o:?}");
    }
    // Applying twice gives the same layout: the old rails go first.
    let count = |p: &novo_core::Project| p.all::<novo_core::Rail>().count();
    p.transact("apply", |tx| {
        apply_layout_option(tx, cab, "open", &RuleSet::standard())
    })
    .unwrap();
    let first = count(&p);
    p.transact("apply", |tx| {
        apply_layout_option(tx, cab, "open", &RuleSet::standard())
    })
    .unwrap();
    assert_eq!(count(&p), first);
    let after = layout_options(&p, cab, &RuleSet::standard());
    assert_eq!(after[3].wire_mm, options[3].wire_mm);
}

/// The comparison follows the person's own Place rules, not the built-in ones, and counts
/// every device that is on no surface.
#[test]
fn the_comparison_uses_the_given_rules_and_counts_every_device_left_off() {
    let mut p = novo_core::Project::new("t");
    let cab = p
        .transact("starter", |tx| {
            novo_tests::motor_starter_in(tx)?;
            let cab = tx.add_structure(
                novo_core::DeviceTag::parse("+CAB").unwrap(),
                "Cabinet",
                true,
            )?;
            tx.set_plate(
                cab,
                Some(novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                }),
            )?;
            Ok(cab)
        })
        .unwrap()
        .0;
    let standard = layout_options(&p, cab, &RuleSet::standard());
    let mut wide = RuleSet::standard();
    wide.gap += 40.0;
    let spaced = layout_options(&p, cab, &wide);
    assert!(spaced[0].wire_mm > standard[0].wire_mm, "{spaced:?}");
    let all = novo_layout::model::candidates(&p, cab).len();
    for o in &standard {
        assert_eq!(o.placed + o.unplaced, all, "{o:?}");
        // No door: the two push buttons are left off and counted.
        assert_eq!(o.unplaced, 2, "{o:?}");
    }
}

/// Laying the plate out again keeps devices off the plate's openings and leaves a device the
/// person put on the door where it is.
#[test]
fn a_new_layout_keeps_openings_clear_and_the_door_device_on_the_door() {
    let mut p = novo_core::Project::new("t");
    let (cab, k1) = p
        .transact("starter", |tx| {
            novo_tests::motor_starter_in(tx)?;
            let cab = tx.add_structure(
                novo_core::DeviceTag::parse("+CAB").unwrap(),
                "Cabinet",
                true,
            )?;
            tx.set_plate(
                cab,
                Some(novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                }),
            )?;
            tx.set_property(
                cab,
                "opening.hole",
                Some(novo_core::Value::Text("plate rect 200 200 120 120".into())),
            )?;
            novo_layout::model::set_enclosure(
                tx,
                cab,
                &novo_layout::enclosure::Enclosure {
                    width: 700.0,
                    height: 900.0,
                    depth: 300.0,
                    plate_setback: 20.0,
                    door: Some(novo_layout::enclosure::Door {
                        hinge: novo_layout::enclosure::Hinge::Left,
                        max_angle: 120.0,
                        inner_depth: 0.0,
                    }),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            let k1 = tx
                .project()
                .devices()
                .find(|d| d.tag.to_string().ends_with("-K1"))
                .map(|d| d.id.raw())
                .expect("a contactor");
            novo_layout::model::place_device(tx, cab, k1, 100.0, 100.0, false)?;
            novo_layout::model::set_surface(tx, cab, k1, "door")?;
            Ok((cab, k1))
        })
        .unwrap()
        .0;
    p.transact("apply", |tx| {
        apply_layout_option(tx, cab, "standard", &RuleSet::standard())
    })
    .unwrap();
    let layout = novo_layout::model::load(&p, cab).unwrap();
    assert_eq!(layout.off_plate.get(&k1).map(String::as_str), Some("door"));
    assert!(layout.report().opening_conflicts.is_empty());
    assert!(layout.on_plate().len() > 2);
}
