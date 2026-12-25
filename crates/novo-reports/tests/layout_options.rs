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
    let options = layout_options(&p, cab);
    assert_eq!(p.to_json(), before, "comparing changes nothing");
    let keys: Vec<_> = options.iter().map(|o| o.key).collect();
    assert_eq!(keys, ["standard", "cool", "tidy", "open"]);
    for o in &options {
        assert!(o.placed > 0, "{o:?}");
        assert!(o.wire_mm > 0.0, "{o:?}");
        assert!(o.free_below_mm < 780.0, "{o:?}");
    }
    // Applying twice gives the same layout: the old rails go first.
    let count = |p: &novo_core::Project| p.all::<novo_core::Rail>().count();
    p.transact("apply", |tx| apply_layout_option(tx, cab, "open"))
        .unwrap();
    let first = count(&p);
    p.transact("apply", |tx| apply_layout_option(tx, cab, "open"))
        .unwrap();
    assert_eq!(count(&p), first);
    let after = layout_options(&p, cab);
    assert_eq!(after[3].wire_mm, options[3].wire_mm);
}
