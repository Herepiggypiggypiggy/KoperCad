//! 3D workspace tests: wires.

use super::*;

#[test]
fn the_routed_wires_are_in_the_3d_scene_and_the_command_hides_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!scene(&d).wires.is_empty(), "the wires of the plate show");
    d.app.run_command(&ctx, "view.3d_wires", None);
    d.frame();
    assert!(scene(&d).wires.is_empty());
    assert!(has(scene(&d), ItemKind::Plate), "only the wires went");
    d.app.run_command(&ctx, "view.3d_wires", None);
    d.frame();
    assert!(!scene(&d).wires.is_empty(), "and they come back");
}

#[test]
fn the_slotted_ducts_command_makes_the_ducts_solid_and_back() {
    use novo_view3d::scene::{Profile, Shape};
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let duct_shapes = |d: &Drive| -> Vec<Shape> {
        scene(d)
            .items
            .iter()
            .filter(|i| i.id.kind == ItemKind::Duct)
            .map(|i| i.shape)
            .collect()
    };
    assert_eq!(
        duct_shapes(&d),
        vec![Shape::Profile(Profile::SlottedChannel)],
        "ducts are slotted by default"
    );
    d.app.run_command(&ctx, "view.3d_slotted_ducts", None);
    d.frame();
    assert_eq!(duct_shapes(&d), vec![Shape::Profile(Profile::Channel)]);
    d.app.run_command(&ctx, "view.3d_slotted_ducts", None);
    d.frame();
    assert_eq!(
        duct_shapes(&d),
        vec![Shape::Profile(Profile::SlottedChannel)]
    );
}

#[test]
fn wires_are_drawn_in_the_colour_the_schematic_gives_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ids = wire_ids(&d);
    assert!(ids.len() >= 2, "the fixture has wires");
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("Colours", |tx| {
        tx.update::<Wire>(ids[0], |w| w.color = Some("BU".into()))?;
        tx.update::<Wire>(ids[1], |w| w.color = Some("GNYE".into()))?;
        Ok(())
    })
    .unwrap();
    d.frame();
    let wire = |id: WireId| {
        let w = scene(&d)
            .wires
            .iter()
            .find(|w| w.id.raw == id.raw())
            .expect("the wire is still in the scene");
        (w.tint, w.stripe)
    };
    assert_eq!(wire(ids[0]), (Some([0x2F, 0x6F, 0xD0]), None));
    assert_eq!(
        wire(ids[1]),
        (Some([0x7F, 0xB0, 0x20]), Some([0xE3, 0xD3, 0x4A])),
        "green-yellow has a stripe"
    );
}

#[test]
fn a_wire_without_a_colour_takes_it_from_its_cable_core_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ids = wire_ids(&d);
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("Cable", |tx| {
        let cable = tx.add_cable(
            DeviceTag::parse("-W1")?,
            vec![CableCore::new("BK"), CableCore::new("1")],
        )?;
        tx.assign_core(cable, 0, Some(ids[0]))?;
        tx.assign_core(cable, 1, Some(ids[1]))?;
        Ok(())
    })
    .unwrap();
    d.frame();
    let tint_of = |id: WireId| {
        scene(&d)
            .wires
            .iter()
            .find(|w| w.id.raw == id.raw())
            .expect("the wire is still in the scene")
            .tint
    };
    // BK is a colour code and colours the wire; "1" is a number and does not. The second wire
    // then takes the colour of the phase its pins carry (L2, orange) rather than a core colour.
    assert_eq!(tint_of(ids[0]), Some([0x1B, 0x1B, 0x1E]));
    assert_eq!(tint_of(ids[1]), Some([0xE0, 0x7B, 0x22]));
}

#[test]
fn a_wire_without_a_colour_takes_the_colour_of_its_potential() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ids = wire_ids(&d);
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("Earth", |tx| {
        let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
        let l1 = tx.add_potential("L1", PotentialKind::Line)?;
        tx.set_wire_potential(ids[0], Some(pe))?;
        tx.set_wire_potential(ids[1], Some(l1))?;
        Ok(())
    })
    .unwrap();
    d.frame();
    fn look(d: &Drive, id: WireId) -> (Option<[u8; 3]>, Option<[u8; 3]>) {
        let w = scene(d)
            .wires
            .iter()
            .find(|w| w.id.raw == id.raw())
            .expect("the wire is still in the scene");
        (w.tint, w.stripe)
    }
    assert_eq!(
        look(&d, ids[0]),
        (Some([0x7F, 0xB0, 0x20]), Some([0xE3, 0xD3, 0x4A])),
        "PE is green-yellow"
    );
    assert_eq!(
        look(&d, ids[1]),
        (Some([0x6B, 0x42, 0x26]), None),
        "L1 is brown, as on the plate"
    );
    // Neutral is light blue, 0 V black, positive DC red.
    for (name, kind, tint) in [
        ("N", PotentialKind::Neutral, [0x2B, 0xB3, 0xB3]),
        ("0V", PotentialKind::DcNegative, [0x1B, 0x1B, 0x1E]),
        ("24V", PotentialKind::DcPositive, [0xB3, 0x3A, 0x3A]),
    ] {
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("Potential", |tx| {
            let p = tx.add_potential(name, kind)?;
            tx.set_wire_potential(ids[1], Some(p))
        })
        .unwrap();
        d.frame();
        assert_eq!(look(&d, ids[1]), (Some(tint), None), "{name}");
    }
    // The schematic's own colour wins.
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("Colour", |tx| {
        tx.update::<Wire>(ids[0], |w| w.color = Some("BU".into()))
    })
    .unwrap();
    d.frame();
    assert_eq!(look(&d, ids[0]), (Some([0x2F, 0x6F, 0xD0]), None));
}

#[test]
fn the_last_build_order_step_draws_the_wires_even_with_the_layer_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    let all = |d: &Drive| {
        d.app
            .view3d
            .built
            .as_ref()
            .map_or(0, |(_, _, s)| s.wires.len())
    };
    assert!(all(&d) > 0, "the cabinet has drawn wires with the layer on");
    d.app.view3d.controls.layers.wires = false;
    d.frame();
    assert_eq!(all(&d), 0, "off means off outside the build order");
    d.app.run_command(&ctx, "view.3d_assembly", None);
    d.frame();
    d.frame();
    let steps = d.app.view3d.assembly_steps.len();
    for _ in 0..steps {
        d.app.run_command(&ctx, "view.3d_assembly_next", None);
    }
    for _ in 0..3 {
        d.frame();
    }
    assert!(all(&d) > 0, "the closing step draws the wires");
    assert!(
        !d.app.view3d.view.state.related.is_empty(),
        "and lights them"
    );
    let last = d.app.view3d.assembly_steps.last().unwrap();
    assert!(last.text.contains("drawn in blue"), "{}", last.text);
}

#[test]
fn the_wire_runs_command_opens_the_list_turns_the_wires_on_and_reads_their_lengths() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.view3d.controls.layers.wires = false;
    d.app.run_command(&ctx, "view.3d_wire_runs", None);
    d.frame();
    d.frame();
    assert!(d.app.view3d.wire_runs);
    assert!(d.app.view3d.controls.layers.wires, "the wires layer is on");
    let facts = d.app.view3d.wire_facts.as_ref().map(|f| &f.2);
    assert!(facts.is_some(), "the lengths were read with the routes");
    for f in facts.unwrap().values() {
        assert!(f.length_mm > 0.0, "a cut length is never zero: {f:?}");
        assert!(!f.from.is_empty() && !f.to.is_empty());
    }
    d.app.run_command(&ctx, "view.3d_wire_runs", None);
    assert!(!d.app.view3d.wire_runs);
}
