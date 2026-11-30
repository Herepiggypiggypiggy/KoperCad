use novo_core::{Command, DeviceTag, MountingPlate, Project, RailKind, StructureId, Value};
use novo_layout::enclosure::Enclosure;
use novo_layout::model::{place_device, set_enclosure, set_plate};
use novo_thermal::bridge::{BridgeError, BridgeOptions, scenario_from_project};
use novo_thermal::{ObstacleKind, Params};

fn fixture() -> (Project, StructureId) {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 400.0,
                    height: 600.0,
                    margin: 10.0,
                },
            )?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 500.0,
                    height: 700.0,
                    depth: 250.0,
                    plate_setback: 0.0,
                    door: None,
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            tx.set_property(part, "depth_mm", Some(Value::Int(70)))?;
            tx.set_property(part, "power_loss_w", Some(Value::Float(4.0)))?;
            tx.set_property(part, "max_ambient_c", Some(Value::Int(55)))?;
            tx.set_property(part, "max_surface_c", Some(Value::Int(80)))?;
            let silent = tx.add_part("ACME", "NOLOSS")?;
            tx.set_property(silent, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(silent, "height_mm", Some(Value::Int(90)))?;
            for (i, (tag, with)) in [
                ("=A1+CAB1-K1", part),
                ("=A1+CAB1-K2", part),
                ("=A1+CAB1-K3", silent),
                ("=A1+CAB1-K4", silent),
                ("=A1+CAB1-K5", part),
                ("=A1+FIELD-M1", part),
            ]
            .into_iter()
            .enumerate()
            {
                let d = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(d, with)?;
                if tag == "=A1+CAB1-K2" {
                    tx.set_property(d, "power_loss_w", Some(Value::Float(10.0)))?;
                    tx.set_property(d, "load_factor", Some(Value::Float(0.5)))?;
                    tx.set_property(d, "depth_mm", Some(Value::Int(120)))?;
                    tx.set_property(d, "max_ambient_c", Some(Value::Int(40)))?;
                }
                if tag != "=A1+CAB1-K5" && tag != "=A1+FIELD-M1" {
                    place_device(tx, cab, d.raw(), 20.0 + 60.0 * i as f64, 100.0, i == 1)?;
                }
            }
            tx.execute(Command::AddRail {
                structure: cab,
                x: 10.0,
                y: 50.0,
                length: 300.0,
                kind: RailKind::DinRail,
                vertical: false,
                width: 0.0,
                height: 0.0,
            })?;
            tx.execute(Command::AddRail {
                structure: cab,
                x: 380.0,
                y: 20.0,
                length: 500.0,
                kind: RailKind::Duct,
                vertical: true,
                width: 60.0,
                height: 0.0,
            })?;
            Ok(cab)
        })
        .unwrap();
    (p, cab)
}

#[test]
fn builds_devices_with_loss_depth_limits_and_interior_frame() {
    let (p, cab) = fixture();
    let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    let s = &b.scenario;
    assert_eq!(s.devices.len(), 4);
    // Interior 500 x 700 + 2 mm walls; plate 400 x 600 centred: origin (50, 50).
    assert_eq!(s.enclosure.width_mm, 504.0);
    assert_eq!(s.enclosure.plate.x, 50.0);
    assert_eq!(s.enclosure.plate.y, 50.0);
    let k1 = &s.devices[0];
    assert_eq!(k1.loss_w, 4.0);
    assert_eq!(k1.height_mm, Some(70.0));
    assert_eq!(k1.rated_max_ambient_c, Some(55.0));
    assert_eq!(k1.rated_max_surface_c, Some(80.0));
    assert_eq!((k1.footprint.x, k1.footprint.y), (70.0, 150.0));
    assert_eq!((k1.footprint.w, k1.footprint.h), (45.0, 90.0));
    // Device overrides part: loss 10 W at load factor 0.5, depth 120, ambient 40.
    let k2 = &s.devices[1];
    assert_eq!(k2.loss_w, 5.0);
    assert_eq!(k2.height_mm, Some(120.0));
    assert_eq!(k2.rated_max_ambient_c, Some(40.0));
    assert_eq!(k2.rated_max_surface_c, Some(80.0));
    // Rotated: width and height swap.
    assert_eq!((k2.footprint.w, k2.footprint.h), (90.0, 45.0));
    assert_eq!(b.report.total_loss_w, 4.0 + 5.0);
}

#[test]
fn reports_missing_data_instead_of_inventing_it() {
    let (p, cab) = fixture();
    let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    let r = &b.report;
    assert_eq!(r.placed, 4);
    let tags: Vec<&str> = r.without_loss.iter().map(|d| d.tag.as_str()).collect();
    assert_eq!(tags.len(), 2);
    assert!(tags.iter().all(|t| t.contains("K3") || t.contains("K4")));
    assert_eq!(r.without_depth.len(), 2);
    assert_eq!(r.guessed_size.len(), 0);
    assert_eq!(r.unplaced.len(), 1); // K5, not the FIELD motor
    assert!(r.unplaced[0].tag.contains("K5"));
    let msgs = r.messages();
    assert_eq!(msgs[0], "2 devices have no loss data");
    assert!(
        msgs.iter()
            .any(|m| m == "1 device has not been placed on the plate")
    );
    // Unknown loss is placed as 0 W, never a guess.
    assert!(
        b.scenario
            .devices
            .iter()
            .filter(|d| d.loss_w == 0.0)
            .count()
            == 2
    );
}

#[test]
fn one_missing_loss_reads_in_the_singular() {
    let (mut p, cab) = fixture();
    let k4 = p
        .all::<novo_core::Device>()
        .find(|d| d.tag.to_string().contains("K4"))
        .unwrap()
        .id;
    p.transact("loss", |tx| {
        tx.set_property(k4, "power_loss_w", Some(Value::Float(2.0)))?;
        Ok(())
    })
    .unwrap();
    let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    assert_eq!(b.report.messages()[0], "1 device has no loss data");
}

#[test]
fn rails_and_ducts_become_obstacles_in_the_interior_frame() {
    let (p, cab) = fixture();
    let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    let o = &b.scenario.obstacles;
    assert_eq!(o.len(), 2);
    use novo_thermal::ObstacleKind::*;
    let duct = o.iter().find(|o| o.kind == Duct).unwrap();
    // Vertical duct at plate x 380, 60 wide, centred on that line, 500 long.
    assert_eq!(
        (duct.rect.x, duct.rect.y, duct.rect.w, duct.rect.h),
        (400.0, 70.0, 60.0, 500.0)
    );
    let rail = o.iter().find(|o| o.kind == Rail).unwrap();
    assert_eq!((rail.rect.w, rail.rect.h), (300.0, 35.0));
}

#[test]
fn the_scenario_runs_in_the_engine() {
    let (p, cab) = fixture();
    let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    let r = novo_thermal::simulate_steady_with(
        &b.scenario,
        novo_thermal::Options {
            bands: false,
            advice: false,
        },
    )
    .unwrap();
    assert_eq!(r.devices.len(), 4);
}

#[test]
fn refuses_what_is_not_an_enclosure_with_a_plate_and_interior() {
    let mut p = Project::new("t");
    let ((room, bare, plated), _) = p
        .transact("s", |tx| {
            let room = tx.add_structure(DeviceTag::parse("+ROOM").unwrap(), "Room", false)?;
            let bare = tx.add_structure(DeviceTag::parse("+C1").unwrap(), "Box", true)?;
            let plated = tx.add_structure(DeviceTag::parse("+C2").unwrap(), "Box", true)?;
            set_plate(
                tx,
                plated,
                MountingPlate {
                    width: 300.0,
                    height: 300.0,
                    margin: 5.0,
                },
            )?;
            Ok((room, bare, plated))
        })
        .unwrap();
    let o = BridgeOptions::default();
    assert_eq!(
        scenario_from_project(&p, room, &o).unwrap_err(),
        BridgeError::NotAnEnclosure
    );
    assert_eq!(
        scenario_from_project(&p, bare, &o).unwrap_err(),
        BridgeError::NoPlate
    );
    // No inside stored: it follows the plate and the report says so.
    let b = scenario_from_project(&p, plated, &o).unwrap();
    assert!(b.report.interior_assumed);
    assert_eq!(b.scenario.enclosure.width_mm, 300.0 + 2.0 * o.wall_mm);
    let all = b.report.messages_with_enclosure();
    assert!(
        all.iter()
            .any(|m| m == novo_thermal::bridge::INTERIOR_ASSUMED_LINE)
    );
    assert!(all.iter().any(|m| m == novo_layout::spec::ESTIMATE_NOTICE));
}

#[test]
fn a_stored_wall_thickness_is_used_and_a_stored_inside_is_not_assumed() {
    let (mut p, cab) = fixture();
    let o = BridgeOptions::default();
    let b = scenario_from_project(&p, cab, &o).unwrap();
    assert!(!b.report.interior_assumed);
    assert_eq!(b.scenario.enclosure.wall_mm, o.wall_mm);
    p.transact("wall", |tx| {
        tx.set_property(
            cab,
            novo_layout::model::keys::WALL_THICKNESS,
            Some(Value::Float(1.5)),
        )
    })
    .unwrap();
    let b = scenario_from_project(&p, cab, &o).unwrap();
    assert_eq!(b.scenario.enclosure.wall_mm, 1.5);
    for bad in [Value::Float(5000.0), Value::Float(-3.0), Value::Int(10_000)] {
        p.transact("hostile wall", |tx| {
            tx.set_property(
                cab,
                novo_layout::model::keys::WALL_THICKNESS,
                Some(bad.clone()),
            )
        })
        .unwrap();
        let b = scenario_from_project(&p, cab, &o).unwrap();
        assert_eq!(b.scenario.enclosure.wall_mm, o.wall_mm, "{bad:?}");
    }
    p.transact("wall", |tx| {
        tx.set_property(
            cab,
            novo_layout::model::keys::WALL_THICKNESS,
            Some(Value::Float(1.5)),
        )
    })
    .unwrap();
    assert_eq!(b.scenario.enclosure.width_mm, 500.0 + 3.0);
}

#[test]
fn keys_match_novo_parts() {
    use novo_parts::keys as part;
    use novo_thermal::bridge::keys as mine;
    assert_eq!(mine::POWER_LOSS_W, part::POWER_LOSS_W);
    assert_eq!(mine::LOAD_FACTOR, part::LOAD_FACTOR);
    assert_eq!(mine::MAX_AMBIENT_C, part::MAX_AMBIENT_C);
    assert_eq!(mine::MAX_SURFACE_C, part::MAX_SURFACE_C);
    assert_eq!(mine::DEPTH_MM, part::DEPTH_MM);
}

#[test]
fn a_duct_stands_as_high_as_its_cross_section_says() {
    let (mut p, cab) = fixture();
    let air = {
        let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
        // no height in the model: the width (60 mm) is used and reported
        assert_eq!(b.report.unsized_ducts, 1);
        assert!(b.report.messages().iter().any(|m| m.contains("no height")));
        let s = &b.scenario;
        let air = s.enclosure.interior_depth_mm() - Params::default().plate_thickness_mm;
        let duct = s
            .obstacles
            .iter()
            .find(|o| o.kind == ObstacleKind::Duct)
            .unwrap();
        assert!((duct.blockage() - 60.0 / air).abs() < 1e-9);
        air
    };
    let rail = p
        .all::<novo_core::Rail>()
        .find(|r| r.kind == RailKind::Duct)
        .map(|r| r.id)
        .unwrap();
    p.transact("size", |tx| tx.set_rail_size(rail, 500.0, 60.0, 80.0))
        .unwrap();
    let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    assert_eq!(b.report.unsized_ducts, 0);
    let duct = b
        .scenario
        .obstacles
        .iter()
        .find(|o| o.kind == ObstacleKind::Duct)
        .unwrap();
    assert!(
        (duct.blockage() - 80.0 / air).abs() < 1e-9,
        "{}",
        duct.blockage()
    );
    // far below the old typical 70 % of the air depth
    assert!(duct.blockage() < 0.35);
}

#[test]
fn an_absurd_device_loss_is_refused_with_the_device_named() {
    let (mut p, cab) = fixture();
    let k2 = p
        .all::<novo_core::Device>()
        .find(|d| d.tag.to_string() == "=A1+CAB1-K2")
        .map(|d| d.id)
        .unwrap();
    p.transact("typo", |tx| {
        tx.set_property(k2, "power_loss_w", Some(Value::Float(1e12)))
    })
    .unwrap();
    let e = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap_err();
    assert!(matches!(e, BridgeError::ImplausibleLoss { .. }), "{e}");
    assert!(e.to_string().contains("K2"), "{e}");
}

#[test]
fn an_enclosure_too_small_for_the_layout_is_refused_and_a_few_strays_are_listed() {
    let (mut p, cab) = fixture();
    // The fixture layout fits: nothing outside.
    let ok = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    assert!(ok.report.outside.is_empty());
    p.transact("shrink", |tx| {
        set_enclosure(
            tx,
            cab,
            &Enclosure {
                width: 100.0,
                height: 100.0,
                depth: 250.0,
                plate_setback: 0.0,
                door: None,
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )
    })
    .unwrap();
    let e = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap_err();
    assert!(matches!(e, BridgeError::MostlyOutside { .. }), "{e}");
    assert!(e.to_string().contains("outside the enclosure"), "{e}");
}

mod spec {
    use super::*;
    use novo_layout::spec::{EnclosureSpec, Field, Missing, Source};

    fn with_spec(p: &mut Project, cab: StructureId, spec: &EnclosureSpec) {
        let old: Vec<String> = p
            .get::<novo_core::Structure>(cab)
            .unwrap()
            .properties
            .keys()
            .filter(|k| k.starts_with("encl."))
            .cloned()
            .collect();
        let mut fresh = novo_core::Properties::new();
        spec.write(&mut fresh);
        p.transact("spec", |tx| {
            for k in old {
                tx.set_property(cab, k, None)?;
            }
            for (k, v) in fresh {
                tx.set_property(cab, k, Some(v))?;
            }
            Ok(())
        })
        .unwrap();
    }

    fn catalogue(w: f64, h: f64, d: f64, wall: f64) -> EnclosureSpec {
        let c = |v| Some(Field::new(v, Source::Catalogue));
        EnclosureSpec {
            article: "TEST.001".into(),
            series: "Synthetic".into(),
            width: c(w),
            height: c(h),
            depth: c(d),
            wall: c(wall),
            ..EnclosureSpec::default()
        }
    }

    fn air_c(b: &novo_thermal::bridge::Bridge) -> f64 {
        let r = novo_thermal::simulate_steady_with(
            &b.scenario,
            novo_thermal::Options {
                bands: false,
                advice: false,
            },
        )
        .unwrap();
        r.devices.iter().map(|d| d.air_c).fold(f64::MIN, f64::max)
    }

    #[test]
    fn the_spec_gives_outside_size_and_wall() {
        let (mut p, cab) = fixture();
        with_spec(&mut p, cab, &catalogue(520.0, 720.0, 270.0, 2.5));
        let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
        let e = &b.scenario.enclosure;
        assert_eq!((e.width_mm, e.height_mm, e.depth_mm), (520.0, 720.0, 270.0));
        assert_eq!(e.wall_mm, 2.5);
        assert_eq!(b.report.enclosure_source, Some(Source::Catalogue));
        assert_eq!(b.report.enclosure_article, "TEST.001");
    }

    #[test]
    fn a_larger_enclosure_runs_cooler() {
        let (mut p, cab) = fixture();
        with_spec(&mut p, cab, &catalogue(500.0, 700.0, 250.0, 2.0));
        let small = air_c(&scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap());
        with_spec(&mut p, cab, &catalogue(800.0, 1200.0, 400.0, 2.0));
        let big = air_c(&scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap());
        assert!(big < small, "big {big} should be cooler than small {small}");
    }

    #[test]
    fn the_weakest_source_travels_into_the_report() {
        let (mut p, cab) = fixture();
        let mut s = catalogue(500.0, 700.0, 250.0, 2.0);
        s.width = Some(Field::new(500.0, Source::Step));
        s.wall = Some(Field::new(2.0, Source::Typed));
        with_spec(&mut p, cab, &s);
        let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
        assert_eq!(b.report.enclosure_source, Some(Source::Typed));
    }

    #[test]
    fn the_estimate_notice_shows_when_any_number_is_catalogue() {
        let (mut p, cab) = fixture();
        let mut s = catalogue(500.0, 700.0, 250.0, 2.0);
        s.wall = Some(Field::new(2.0, Source::Typed)); // weakest is typed, size is still catalogue
        with_spec(&mut p, cab, &s);
        let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
        assert_eq!(b.report.enclosure_source, Some(Source::Typed));
        assert!(
            b.report
                .messages_with_enclosure()
                .contains(&novo_layout::spec::ESTIMATE_NOTICE.to_owned())
        );
        let mut all_typed = catalogue(500.0, 700.0, 250.0, 2.0);
        for f in [
            &mut all_typed.width,
            &mut all_typed.height,
            &mut all_typed.depth,
            &mut all_typed.wall,
        ] {
            *f = f.map(|f| Field::new(f.value, Source::Typed));
        }
        with_spec(&mut p, cab, &all_typed);
        let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
        assert!(!b.report.enclosure_estimate);
    }

    #[test]
    fn a_chosen_enclosure_with_a_missing_field_fails_loudly() {
        let (mut p, cab) = fixture();
        let mut s = catalogue(500.0, 700.0, 250.0, 2.0);
        s.wall = None;
        with_spec(&mut p, cab, &s);
        assert_eq!(
            scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap_err(),
            BridgeError::SpecIncomplete(Missing("wall thickness"))
        );
    }

    #[test]
    fn a_project_without_a_record_behaves_as_before() {
        let (p, cab) = fixture();
        let b = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
        assert_eq!(b.report.enclosure_source, None);
        assert_eq!(b.scenario.enclosure.width_mm, 504.0);
    }
}

#[test]
fn the_enclosure_line_names_article_and_weakest_source() {
    use novo_layout::spec::ESTIMATE_NOTICE;
    let (p, cab) = fixture();
    let plain = scenario_from_project(&p, cab, &BridgeOptions::default()).unwrap();
    assert_eq!(
        plain.report.messages_with_enclosure(),
        plain.report.messages()
    );
    let mut b = plain;
    b.report.enclosure_source = Some(novo_layout::spec::Source::Catalogue);
    b.report.enclosure_article = "8455.600".into();
    b.report.enclosure_estimate = true;
    let m = b.report.messages_with_enclosure();
    assert!(m.contains(&"Enclosure 8455.600: catalogue".to_owned()));
    assert!(m.contains(&ESTIMATE_NOTICE.to_owned()));
}
