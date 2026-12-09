use novo_core::{DeviceTag, MountingPlate, Project, RailKind, StructureId, Value};
use novo_layout::enclosure::{Door, Enclosure, Hinge};
use novo_layout::model::{apply_plan, candidates, load, set_enclosure, set_plate};
use novo_scene3d::build::{Options, model, refresh};
use novo_scene3d::scene::{ItemKind, Mark};

fn project() -> (Project, StructureId, novo_core::PartId) {
    let mut p = Project::new("t");
    let (r, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            tx.set_property(part, "depth_mm", Some(Value::Float(55.0)))?;
            for tag in ["=A1+CAB1-K1", "=A2+CAB1-K2", "=A1+CAB1-Q1"] {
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
            Ok((cab, part))
        })
        .unwrap();
    (p, r.0, r.1)
}

#[test]
fn scene_follows_the_project_through_edits() {
    let (mut p, cab, part) = project();
    let o = Options::default();
    let mut scene = model::scene(&p, cab, &o).unwrap();
    assert_eq!(scene.items.len(), 3); // shell, plate, door

    let plan = load(&p, cab).unwrap().preview(&candidates(&p, cab));
    p.transact("Place all", |tx| apply_plan(tx, cab, &plan))
        .unwrap();
    refresh(&mut scene, model::scene(&p, cab, &o).unwrap());
    assert_eq!(scene.revision, 1);
    let devices: Vec<_> = scene
        .items
        .iter()
        .filter(|i| i.id.kind == ItemKind::Device)
        .collect();
    assert_eq!(devices.len(), 3);
    // Two have the part (55 deep), K2 has none: default depth, marked.
    assert_eq!(devices.iter().filter(|i| i.size.z == 55.0).count(), 2);
    assert_eq!(
        devices
            .iter()
            .filter(|i| i.mark == Mark::GuessedSize)
            .count(),
        1
    );
    assert!(scene.items.iter().any(|i| i.id.kind == ItemKind::Rail));
    // Labels come from the tags.
    assert!(devices.iter().all(|i| i.label.is_some()));
    assert!(devices.iter().any(|i| i.label.as_deref() == Some("-K1")));

    // Changing a part depth is an edit too.
    p.transact("deeper", |tx| {
        tx.set_property(part, "depth_mm", Some(Value::Float(80.0)))
    })
    .unwrap();
    refresh(&mut scene, model::scene(&p, cab, &o).unwrap());
    assert_eq!(scene.revision, 2);
    assert!(scene.items.iter().any(|i| i.size.z == 80.0));
}

#[test]
fn ducts_come_from_the_model() {
    let (mut p, cab, _) = project();
    p.transact("duct", |tx| {
        tx.execute(novo_core::Command::AddRail {
            structure: cab,
            x: 20.0,
            y: 200.0,
            length: 300.0,
            kind: RailKind::Duct,
            vertical: false,
            width: 30.0,
            height: 40.0,
        })
        .map(|_| ())
    })
    .unwrap();
    let s = model::scene(&p, cab, &Options::default()).unwrap();
    let duct = s
        .items
        .iter()
        .find(|i| i.id.kind == ItemKind::Duct)
        .unwrap();
    assert_eq!(duct.size.to_array(), [300.0, 30.0, 40.0]);
    assert_eq!(duct.mark, Mark::None);
}

#[test]
fn a_busbar_is_a_solid_copper_bar_with_its_section() {
    let (mut p, cab, _) = project();
    p.transact("bar", |tx| {
        tx.execute(novo_core::Command::AddRail {
            structure: cab,
            x: 20.0,
            y: 200.0,
            length: 300.0,
            kind: RailKind::Busbar,
            vertical: false,
            width: 30.0,
            height: 10.0,
        })
        .map(|_| ())
    })
    .unwrap();
    let s = model::scene(&p, cab, &Options::default()).unwrap();
    let bar = s
        .items
        .iter()
        .find(|i| i.label.as_deref() == Some("Busbar"))
        .expect("the bar is in the scene");
    assert_eq!(bar.size.to_array(), [300.0, 30.0, 10.0]);
    assert_eq!(bar.tint, Some(novo_scene3d::build::BUSBAR_TINT));
    assert!(s.items.iter().all(|i| i.id.kind != ItemKind::Duct));
}

#[test]
fn no_plate_no_scene() {
    let mut p = Project::new("t");
    let (s, _) = p
        .transact("s", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB2").unwrap(), "", true)
        })
        .unwrap();
    assert!(model::scene(&p, s, &Options::default()).is_none());
}

#[test]
fn the_shell_and_the_door_follow_the_enclosure() {
    use novo_scene3d::build::HingeSide;

    let (mut p, cab, _) = project();
    // Without an interior the default shell is used.
    assert_eq!(model::shell(&p, cab), Options::default().shell);
    assert_eq!(model::door_limit_deg(&p, cab), None);

    let enclosure = Enclosure {
        width: 400.0,
        height: 400.0,
        depth: 300.0,
        plate_setback: 40.0,
        door: Some(Door {
            hinge: Hinge::Right,
            max_angle: 120.0,
            inner_depth: 0.0,
        }),
        front_clearance: None,
        hinge_side_clearance: None,
    };
    p.transact("Enclosure", |tx| set_enclosure(tx, cab, &enclosure))
        .unwrap();
    let shell = model::shell(&p, cab);
    assert_eq!(shell.depth, 260.0, "from the plate surface to the door");
    let door = shell.door.expect("a door");
    assert_eq!(door.hinge, HingeSide::Right);
    assert_eq!(door.open_deg, 0.0, "closed until the view opens it");
    assert_eq!(model::door_limit_deg(&p, cab), Some(120.0));

    let scene = model::scene(&p, cab, &model::options(&p, cab, true)).unwrap();
    let door_group = scene.group(novo_scene3d::build::DOOR_HINGE).unwrap();
    assert_eq!(door_group.pivot.x, 400.0, "hinged on the right edge");
    assert_eq!(door_group.pivot.z, 260.0);

    // A door-less enclosure has no door in the scene.
    let no_door = Enclosure {
        door: None,
        ..enclosure
    };
    p.transact("No door", |tx| set_enclosure(tx, cab, &no_door))
        .unwrap();
    assert_eq!(model::door_limit_deg(&p, cab), None);
    let scene = model::scene(&p, cab, &model::options(&p, cab, false)).unwrap();
    assert!(scene.items.iter().all(|i| i.id.kind != ItemKind::Door));
}

#[test]
fn a_plate_without_wires_has_none_in_the_scene() {
    let (p, cab, _) = project();
    assert!(model::wires(&p, cab).is_empty());
}

#[test]
fn insulation_colours_follow_the_iec_codes_and_bi_colours_have_a_stripe() {
    use novo_checks::standards::Colour;
    let plain = [Colour::Black, Colour::Blue, Colour::Red, Colour::White];
    for c in plain {
        assert_eq!(model::insulation(c).stripe, None, "{c:?}");
    }
    let pe = model::insulation(Colour::GreenYellow);
    assert_eq!(pe.body, [0x7F, 0xB0, 0x20]);
    assert_eq!(pe.stripe, Some([0xE3, 0xD3, 0x4A]));
    let grounded_dc = model::insulation(Colour::WhiteBlue);
    assert_eq!(grounded_dc.stripe, Some([0x2F, 0x6F, 0xD0]));
    // The codes the schematic's wire panel accepts all map to a colour.
    assert_eq!(
        Colour::parse("BU").map(model::insulation).map(|c| c.body),
        Some([0x2F, 0x6F, 0xD0])
    );
    assert!(Colour::parse("GNYE").is_some());
}

fn choose(p: &mut Project, cab: StructureId, spec: &novo_layout::spec::EnclosureSpec) {
    p.transact("Choose enclosure", |tx| {
        let mut props = std::collections::BTreeMap::new();
        spec.write(&mut props);
        for (k, v) in props {
            tx.set_property(cab, &k, Some(v))?;
        }
        Ok(())
    })
    .unwrap();
}

fn catalogue_spec(w: f64, h: f64, d: f64) -> novo_layout::spec::EnclosureSpec {
    use novo_layout::spec::{EnclosureSpec, Field, Source};
    let c = |v| Some(Field::new(v, Source::Catalogue));
    EnclosureSpec {
        article: "TEST.1".into(),
        series: "Synthetic".into(),
        width: c(w),
        height: c(h),
        depth: c(d),
        wall: c(2.0),
        plate_setback: c(30.0),
        door_inner_depth: c(10.0),
        ..Default::default()
    }
}

fn enclosure_bounds(p: &Project, cab: StructureId) -> (f32, f32, f32) {
    let scene = model::scene(p, cab, &model::options(p, cab, false)).unwrap();
    let item = scene
        .items
        .iter()
        .find(|i| i.id.kind == ItemKind::Enclosure)
        .unwrap();
    (item.size.x, item.size.y, item.size.z)
}

#[test]
fn the_body_and_door_follow_the_chosen_spec() {
    let (mut p, cab, _) = project();
    // The door dialog sets hinge and angle; the size comes from the record.
    let hinge = Enclosure {
        width: 1.0,
        height: 1.0,
        depth: 1.0,
        plate_setback: 0.0,
        door: Some(Door {
            hinge: Hinge::Left,
            max_angle: 100.0,
            inner_depth: 0.0,
        }),
        front_clearance: None,
        hinge_side_clearance: None,
    };
    p.transact("door", |tx| set_enclosure(tx, cab, &hinge))
        .unwrap();

    choose(&mut p, cab, &catalogue_spec(600.0, 800.0, 300.0));
    let a = enclosure_bounds(&p, cab);
    assert_eq!(a.0, 600.0);
    assert_eq!(a.1, 800.0);
    // Door inside at 300 - 4 - 30 = 266; body adds setback and wall.
    assert_eq!(model::shell(&p, cab).depth, 266.0);
    assert_eq!(a.2, 266.0 + 30.0 + 2.0);

    choose(&mut p, cab, &catalogue_spec(800.0, 1000.0, 400.0));
    let b = enclosure_bounds(&p, cab);
    assert_eq!((b.0, b.1), (800.0, 1000.0));
    assert!(b.2 > a.2, "a deeper enclosure gives a deeper body");
    let scene = model::scene(&p, cab, &model::options(&p, cab, false)).unwrap();
    let g = scene.group(novo_scene3d::build::DOOR_HINGE).unwrap();
    // Left hinge on the left edge of the box (800 wide, plate 400 wide).
    assert_eq!(g.pivot.x, 200.0 - 400.0);
    assert_eq!(model::door_limit_deg(&p, cab), Some(100.0));
}

#[test]
fn a_chosen_enclosure_with_a_missing_number_is_reported() {
    let (mut p, cab, _) = project();
    assert_eq!(model::shell_problem(&p, cab), None, "old project: as now");
    let mut spec = catalogue_spec(600.0, 800.0, 300.0);
    spec.depth = None;
    choose(&mut p, cab, &spec);
    assert_eq!(
        model::shell_problem(&p, cab).as_deref(),
        Some("The enclosure has no outside depth.")
    );
    assert!(model::shell(&p, cab).body.is_none());
}

#[test]
fn a_dialog_edit_marks_only_the_changed_number_typed() {
    use novo_layout::model::{enclosure_of, spec_of};
    use novo_layout::spec::Source;
    let (mut p, cab, _) = project();
    choose(&mut p, cab, &catalogue_spec(600.0, 800.0, 300.0));
    let mut e = enclosure_of(&p, cab).unwrap();
    e.depth = 280.0;
    p.transact("dialog", |tx| set_enclosure(tx, cab, &e))
        .unwrap();
    let spec = spec_of(&p, cab).unwrap();
    assert_eq!(spec.depth.unwrap().source, Source::Typed);
    assert_eq!(spec.depth.unwrap().value, 284.0);
    assert_eq!(spec.width.unwrap().source, Source::Catalogue);
}

#[test]
fn the_door_is_flush_on_the_front_of_the_body_and_swings_clear() {
    let (mut p, cab, _) = project();
    let hinge = Enclosure {
        width: 1.0,
        height: 1.0,
        depth: 1.0,
        plate_setback: 0.0,
        door: Some(Door {
            hinge: Hinge::Left,
            max_angle: 90.0,
            inner_depth: 0.0,
        }),
        front_clearance: None,
        hinge_side_clearance: None,
    };
    p.transact("door", |tx| set_enclosure(tx, cab, &hinge))
        .unwrap();
    for (w, h, d) in [(600.0, 800.0, 300.0), (800.0, 1000.0, 400.0)] {
        choose(&mut p, cab, &catalogue_spec(w, h, d));
        let scene = model::scene(&p, cab, &model::options(&p, cab, false)).unwrap();
        let bounds = |kind| {
            let i = scene.items.iter().find(|i| i.id.kind == kind).unwrap();
            scene.world_bounds(i)
        };
        let body = bounds(ItemKind::Enclosure);
        let door = bounds(ItemKind::Door);
        let eps = 1e-3;
        // Sizes straight from the record.
        assert!((body.max.x - body.min.x - w as f32).abs() < eps);
        assert!((body.max.y - body.min.y - h as f32).abs() < eps);
        // Back wall at -(setback + wall); front at the door inside plane.
        let inside = (d - 2.0 * 2.0 - 30.0) as f32;
        assert!((body.min.z + 32.0).abs() < eps);
        assert!((body.max.z - inside).abs() < eps);
        // The door covers the same outline and stands in front of the body.
        assert!((door.min.x - body.min.x).abs() < eps && (door.max.x - body.max.x).abs() < eps);
        assert!((door.min.y - body.min.y).abs() < eps && (door.max.y - body.max.y).abs() < eps);
        assert!(door.min.z > body.max.z, "no shared plane, no flicker");
        // Opened 90 degrees it swings out in front, not into the body.
        let open = scene.bounds_with_group_angle(
            novo_scene3d::build::DOOR_HINGE,
            -std::f32::consts::FRAC_PI_2,
        );
        assert!(
            open.max.z > inside + w as f32 - 1.0,
            "door opens out to its width"
        );
    }
}

/// A terminal strip of five terminals, the second and third protective
/// earth, placed on the plate.
fn strip_project(kinds: [novo_core::TerminalKind; 5]) -> (Project, StructureId) {
    let (mut p, cab, _) = project();
    p.transact("strip", |tx| {
        let part = tx.add_part("ACME", "UT4")?;
        tx.set_property(part, "width_mm", Some(Value::Float(30.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Int(60)))?;
        tx.set_property(part, "depth_mm", Some(Value::Float(50.0)))?;
        let strip = tx.add_terminal_strip(DeviceTag::parse("=A1+CAB1-X1").unwrap())?;
        tx.assign_part(strip, part)?;
        for (i, kind) in kinds.into_iter().enumerate() {
            let t = tx.add_terminal(strip, format!("{}", i + 1))?;
            tx.update::<novo_core::Terminal>(t, |t| {
                t.kind = kind;
                t.order = i as i64;
            })?;
        }
        Ok(())
    })
    .unwrap();
    let plan = load(&p, cab).unwrap().preview(&candidates(&p, cab));
    p.transact("Place all", |tx| apply_plan(tx, cab, &plan))
        .unwrap();
    (p, cab)
}

#[test]
fn a_strip_with_protective_earth_terminals_is_drawn_with_them_marked() {
    use novo_core::TerminalKind::{Feedthrough as F, ProtectiveEarth as PE};
    use novo_scene3d::device_shape;
    use novo_scene3d::scene::Shape;

    let (p, cab) = strip_project([F, PE, PE, F, F]);
    let scene = model::scene(&p, cab, &Options::default()).unwrap();
    let strip = scene
        .items
        .iter()
        .find(|i| i.label.as_deref() == Some("-X1"))
        .expect("the strip");
    let Shape::Part(k) = strip.shape else {
        panic!("a typical shape")
    };
    // The terminals take equal shares of the strip: 2/5 to 3/5 are PE.
    let pe = scene.pe_strips.get(&k).expect("registered by its key");
    assert_eq!(pe.runs.len(), 1);
    assert!((pe.runs[0].0 - 0.2).abs() < 1e-5 && (pe.runs[0].1 - 0.6).abs() < 1e-5);
    let mut library = novo_scene3d::mesh::MeshLibrary::new();
    assert!(device_shape::ensure(&mut library, &scene));
    let g = library.get(k).unwrap();
    assert!(
        g.lods[0].is_coloured(),
        "green and yellow on the PE terminals"
    );
    // The family colour stays the strip's own: the shape key is the family's tint.
    assert_eq!(strip.tint, strip.class_tint);

    // Without protective earth it is the plain family shape.
    let (p, cab) = strip_project([F; 5]);
    let scene = model::scene(&p, cab, &Options::default()).unwrap();
    assert!(scene.pe_strips.is_empty());
}
