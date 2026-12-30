use novo_core::{DeviceTag, MountingPlate, Project, StructureId, Value};
use novo_layout::drill::{
    CutoutShape, Surface, drill_table, features_from_text, mm, parse_cutout, parse_holes,
    rail_holes,
};
use novo_layout::model::{
    apply_plan, candidates, drill_plan, load, plate_documents, set_plate, set_plate_part,
};
use novo_layout::plate_drawing::{choose_scale, plate_drawing, scale_text, tables};
use novo_layout::state::CabinetLayout;
use novo_layout::{Margins, Placement, Plate, Rail, Size};

fn layout() -> CabinetLayout {
    let mut l = CabinetLayout::new(Plate {
        width: 600.0,
        height: 800.0,
        margin: 10.0,
    });
    l.rails.push(Rail {
        id: 1,
        x: 10.0,
        y: 100.0,
        length: 580.0,
        vertical: false,
    });
    l.placements.push(Placement {
        id: 7,
        x: 100.0,
        y: 120.0,
        rotated: false,
        size: Size::from_part(Some(40.0), Some(80.0)),
        clearance: None,
        margins: Margins::default(),
        rail: Some(1),
    });
    l
}

#[test]
fn hole_patterns_are_read_and_bad_entries_reported() {
    let (holes, bad) = parse_holes("5,5,4.2; 35,75,4.2;\nnope; 1,2,0");
    assert_eq!(holes.len(), 2);
    assert_eq!(holes[1].dy, 75.0);
    assert_eq!(bad.len(), 2);
}

#[test]
fn cutouts_are_read() {
    let c = parse_cutout("rect 22.5x22.5").unwrap();
    assert_eq!(c.shape, CutoutShape::Rect { w: 22.5, h: 22.5 });
    assert_eq!(c.centre, None);
    let c = parse_cutout("Round 30.5 @10, 20").unwrap();
    assert_eq!(c.shape, CutoutShape::Round { dia: 30.5 });
    assert_eq!(c.centre, Some((10.0, 20.0)));
    assert!(parse_cutout("oval 3").is_err());
    assert!(parse_cutout("rect 0x4").is_err());
}

#[test]
fn rail_holes_sit_at_both_ends_and_at_most_200_apart() {
    let r = Rail {
        id: 1,
        x: 10.0,
        y: 100.0,
        length: 580.0,
        vertical: false,
    };
    let h = rail_holes(&r);
    assert_eq!(h.first().unwrap().0, 20.0);
    assert_eq!(h.last().unwrap().0, 580.0);
    assert!(h.windows(2).all(|w| w[1].0 - w[0].0 <= 200.0 + 1e-9));
    assert_eq!(h.len(), 4);
    let short = Rail { length: 15.0, ..r };
    assert_eq!(rail_holes(&short), vec![(17.5, 100.0)]);
}

#[test]
fn a_hostile_rail_length_has_no_holes_and_never_sizes_the_list() {
    let r = Rail {
        id: 1,
        x: 10.0,
        y: 100.0,
        length: 580.0,
        vertical: false,
    };
    for length in [1.0e17, f64::MAX, f64::INFINITY, f64::NAN, -5.0, 0.0] {
        assert!(rail_holes(&Rail { length, ..r }).is_empty(), "{length}");
    }
    // A long but real rail still gets its holes.
    assert_eq!(
        rail_holes(&Rail {
            length: 6000.0,
            ..r
        })
        .len(),
        31
    );
}

#[test]
fn a_rail_of_absurd_length_is_a_drilling_problem_not_a_crash() {
    let mut layout = CabinetLayout::new(Plate {
        width: 600.0,
        height: 800.0,
        margin: 10.0,
    });
    layout.rails.push(Rail {
        id: 1,
        x: 10.0,
        y: 100.0,
        length: 1.0e17,
        vertical: false,
    });
    let table = drill_table(&layout, &[]);
    assert!(table.holes.is_empty());
    assert!(
        table.problems.iter().any(|p| p.starts_with("Rail 1:")),
        "{:?}",
        table.problems
    );
}

#[test]
fn holes_follow_the_device_and_its_rotation() {
    let mut l = layout();
    let f = features_from_text(7, "-K1", None, Some("5,5,4.2;35,75,4.2"), None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    // 4 rail holes (5.5) after the two 4.2 holes, numbered by diameter.
    assert_eq!(t.holes.len(), 6);
    assert_eq!(t.holes[0].dia, 4.2);
    assert_eq!((t.holes[0].x, t.holes[0].y), (105.0, 125.0));
    assert_eq!((t.holes[1].x, t.holes[1].y), (135.0, 195.0));
    assert_eq!(
        t.holes.iter().map(|h| h.no).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6]
    );
    assert_eq!(t.holes[2].source, "Rail 1");

    // Rotated 90 degrees clockwise: footprint 80 x 40, (5,5) -> (80-5, 5).
    l.placements[0].rotated = true;
    let t = drill_table(&l, &[f]);
    assert_eq!((t.holes[0].x, t.holes[0].y), (175.0, 125.0));
}

#[test]
fn door_devices_go_to_the_door_and_cutouts_default_to_the_centre() {
    let l = layout();
    let f = features_from_text(7, "-P1", Some("door_cutout"), None, Some("rect 22.5x22.5"));
    let t = drill_table(&l, &[f]);
    assert_eq!(t.cutouts.len(), 1);
    assert_eq!(t.cutouts[0].surface, Surface::Door);
    assert_eq!((t.cutouts[0].x, t.cutouts[0].y), (120.0, 160.0));
    // Only the rail holes stay on the plate.
    assert!(t.holes.iter().all(|h| h.surface == Surface::Plate));
    assert_eq!(tables(&t, &Surface::Door).len(), 1);
}

#[test]
fn unreadable_patterns_are_listed_as_problems() {
    let l = layout();
    let f = features_from_text(7, "-K1", None, Some("1,2"), Some("blob"));
    let t = drill_table(&l, &[f]);
    assert_eq!(t.problems.len(), 2);
    assert!(t.problems[0].starts_with("-K1: "));
}

#[test]
fn the_drawing_carries_dimensions_and_every_hole() {
    let l = layout();
    let f = features_from_text(7, "-K1", None, Some("5,5,4.2"), None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    let d = plate_drawing(&l, &[f], &t, &Surface::Plate, 5.0);
    let texts: Vec<_> = d.marks.texts.iter().map(|x| x.text.as_str()).collect();
    assert!(texts.contains(&"600") && texts.contains(&"800"));
    assert!(texts.contains(&"-K1"));
    let circles = d
        .marks
        .shapes
        .iter()
        .filter(|(_, s)| matches!(s, novo_layout::plate_drawing::Shape::Circle { .. }))
        .count();
    assert_eq!(circles, t.holes.len());
}

#[test]
fn scale_is_the_smallest_standard_one_that_fits() {
    assert_eq!(choose_scale(200.0, 150.0, (275.0, 250.0)), 1.0);
    assert_eq!(choose_scale(600.0, 800.0, (275.0, 250.0)), 5.0);
    assert_eq!(choose_scale(1e6, 1e6, (275.0, 250.0)), 100.0);
    assert_eq!(scale_text(2.5), "1:2.5");
}

fn project() -> (Project, StructureId) {
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Int(90)))?;
            tx.set_property(part, "hole_pattern", Some(Value::Text("5,5,4.2".into())))?;
            let disp = tx.add_part("ACME", "D1")?;
            tx.set_property(disp, "width_mm", Some(Value::Float(72.0)))?;
            tx.set_property(disp, "height_mm", Some(Value::Float(72.0)))?;
            tx.set_property(disp, "mounting", Some(Value::Text("door_cutout".into())))?;
            tx.set_property(disp, "cutout", Some(Value::Text("round 22.5".into())))?;
            let k = tx.add_device(DeviceTag::parse("=A1+CAB1-K1").unwrap(), "")?;
            tx.assign_part(k, part)?;
            let h = tx.add_device(DeviceTag::parse("=A1+CAB1-P1").unwrap(), "")?;
            tx.assign_part(h, disp)?;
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
    let layout = load(&p, cab).unwrap();
    let plan = layout.preview(&candidates(&p, cab));
    p.transact("place", |tx| apply_plan(tx, cab, &plan))
        .unwrap();
    (p, cab)
}

#[test]
fn documents_read_the_part_keys_from_the_project() {
    let (p, cab) = project();
    let (docs, table) = plate_documents(&p, cab).unwrap();
    assert_eq!(docs.len(), 2); // plate and door
    assert_eq!(docs[0].title, "+CAB1");
    assert_eq!(table.cutouts.len(), 1);
    assert_eq!(table.cutouts[0].surface, Surface::Door);
    assert!(
        table
            .holes
            .iter()
            .any(|h| h.dia == 4.2 && h.source.contains("K1"))
    );
    assert_eq!(docs[0].drawing.scale, docs[1].drawing.scale);
}

#[test]
fn a_maker_plate_sets_the_size_and_its_holes_reach_the_layout_and_the_drill_plan() {
    let (mut p, cab) = project();
    // The device hole of -K1 is the first planned hole; find where it is.
    let before = drill_plan(&p, cab, "t").unwrap();
    let first = &before.sheets[0].groups[0].steps[0];
    let at = format!("{},{},9; 390,390,9", first.x, first.y);
    p.transact("plate part", |tx| {
        set_plate_part(tx, cab, "Rittal 8806000", 500.0, 700.0, Some(&at)).map(|_| ())
    })
    .unwrap();
    let layout = load(&p, cab).unwrap();
    assert_eq!((layout.plate.width, layout.plate.height), (500.0, 700.0));
    // The margin stays what the user had.
    assert_eq!(layout.plate.margin, 10.0);
    assert_eq!(layout.factory_holes.len(), 2);
    let plan = drill_plan(&p, cab, "t").unwrap();
    let sheet = &plan.sheets[0];
    assert_eq!(sheet.factory_holes.len(), 2);
    assert!(
        sheet
            .groups
            .iter()
            .flat_map(|g| &g.steps)
            .any(|s| s.source.contains("on a factory hole"))
    );
    // Taking the holes away again clears them.
    p.transact("plate part", |tx| {
        set_plate_part(tx, cab, "Rittal 8806000", 500.0, 700.0, None).map(|_| ())
    })
    .unwrap();
    assert!(load(&p, cab).unwrap().factory_holes.is_empty());
}

#[test]
fn no_plate_no_documents() {
    let mut p = Project::new("t");
    let (s, _) = p
        .transact("s", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB2").unwrap(), "", true)
        })
        .unwrap();
    assert!(plate_documents(&p, s).is_none());
}

#[test]
fn vertical_rails_get_holes_down_their_length_and_are_drawn_vertical() {
    let r = Rail {
        id: 1,
        x: 100.0,
        y: 50.0,
        length: 500.0,
        vertical: true,
    };
    let h = rail_holes(&r);
    assert_eq!(h.first(), Some(&(100.0, 60.0)));
    assert_eq!(h.last(), Some(&(100.0, 540.0)));
    assert!(h.iter().all(|p| p.0 == 100.0));

    let mut l = layout();
    l.rails = vec![r];
    let t = drill_table(&l, &[]);
    assert!(t.holes.iter().all(|h| h.x == 100.0));
    let d = plate_drawing(&l, &[], &t, &Surface::Plate, 5.0);
    let rail_lines: Vec<_> = d
        .marks
        .shapes
        .iter()
        .filter(|(layer, _)| *layer == novo_layout::plate_drawing::Layer::Rails)
        .collect();
    assert_eq!(rail_lines.len(), 2);
    for (_, s) in rail_lines {
        let novo_layout::plate_drawing::Shape::Line { a, b } = s else {
            panic!()
        };
        assert_eq!(a.0, b.0);
        assert_eq!(b.1 - a.1, 500.0);
    }
}

#[test]
fn the_door_sheet_takes_its_size_from_the_enclosure() {
    use novo_layout::enclosure::Enclosure;
    let mut l = layout();
    let f = features_from_text(7, "-P1", Some("door_cutout"), None, Some("rect 22.5x22.5"));
    let t = drill_table(&l, std::slice::from_ref(&f));
    let door = |l: &CabinetLayout, scale| {
        plate_drawing(l, std::slice::from_ref(&f), &t, &Surface::Door, scale)
    };
    assert_eq!((door(&l, 5.0).width, door(&l, 5.0).height), (600.0, 800.0));

    l.enclosure = Some(Enclosure {
        width: 650.0,
        height: 850.0,
        depth: 250.0,
        plate_setback: 20.0,
        door: None,
        front_clearance: None,
        hinge_side_clearance: None,
    });
    let d = door(&l, 5.0);
    assert_eq!((d.width, d.height), (650.0, 850.0));
    let plate = plate_drawing(&l, std::slice::from_ref(&f), &t, &Surface::Plate, 5.0);
    assert_eq!((plate.width, plate.height), (600.0, 800.0));
}

#[test]
fn the_device_tag_is_short_and_sits_above_the_outline_with_the_ducts_drawn() {
    use novo_layout::plate_drawing::{Layer, Shape};
    let mut l = layout();
    l.ducts.push(novo_layout::Duct {
        id: 3,
        x: 10.0,
        y: 400.0,
        length: 500.0,
        width: 40.0,
        vertical: false,
    });
    let f = features_from_text(7, "=A1+CAB-K1", None, Some("5,30,4.2"), None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    let d = plate_drawing(&l, &[f], &t, &Surface::Plate, 5.0);
    let tag = d
        .marks
        .texts
        .iter()
        .find(|x| x.text == "-K1")
        .expect("the short tag");
    assert!(
        !d.marks.texts.iter().any(|x| x.text == "=A1+CAB-K1"),
        "the long tag is in the tables, not on the plate"
    );
    // The device outline is at x 100..140, y 120..200: the tag is above it,
    // centred, so the hole numbers inside never lie under it.
    assert_eq!(tag.pos.0, 120.0);
    assert!(tag.pos.1 < 120.0, "{:?}", tag.pos);
    let duct = d.marks.shapes.iter().any(|(layer, s)| {
        *layer == Layer::Rails
            && matches!(s, Shape::Rect { min, max } if *min == (10.0, 380.0) && *max == (510.0, 420.0))
    });
    assert!(duct, "the duct outline is drawn");
}

#[test]
fn a_tag_that_would_cross_the_plate_edge_goes_below_its_device() {
    let mut l = layout();
    l.placements[0].y = 10.0;
    let f = features_from_text(7, "-F1", None, None, None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    let d = plate_drawing(&l, &[f], &t, &Surface::Plate, 5.0);
    let tag = d.marks.texts.iter().find(|x| x.text == "-F1").unwrap();
    // The device spans y 10..90: the tag sits under it, not across the edge line.
    assert!(tag.pos.1 > 90.0, "{:?}", tag.pos);
}

#[test]
fn a_wiring_opening_on_the_plate_is_drawn_and_numbered_like_a_cutout() {
    use novo_layout::openings::{Opening, OpeningShape};
    use novo_layout::plate_drawing::{Layer, Shape};
    let mut l = layout();
    l.openings.push(Opening {
        name: "grommet".into(),
        surface: "plate".into(),
        shape: OpeningShape::Round { dia: 30.0 },
        x: 300.0,
        y: 600.0,
        keep: 5.0,
        exit: None,
        carries: Vec::new(),
    });
    let t = drill_table(&l, &[]);
    assert_eq!(t.cutouts.len(), 1, "{:?}", t.problems);
    assert_eq!(t.cutouts[0].source, "Opening grommet");
    let d = plate_drawing(&l, &[], &t, &Surface::Plate, 5.0);
    let circle = d.marks.shapes.iter().any(|(layer, s)| {
        *layer == Layer::Cutouts
            && matches!(s, Shape::Circle { centre, radius } if *centre == (300.0, 600.0) && *radius == 15.0)
    });
    assert!(circle, "the opening's outline is on the plate drawing");
    assert!(d.marks.texts.iter().any(|x| x.text == "C1"));
}

#[test]
fn a_tag_never_lies_on_a_hole_number_and_a_long_tag_stays_on_the_sheet() {
    // A hole at the top of the device puts its number above the outline: the
    // tag moves below the device instead of printing over it.
    let l = layout();
    let f = features_from_text(7, "=A1+CAB-K1", None, Some("5,5,4.2"), None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    let d = plate_drawing(&l, &[f], &t, &Surface::Plate, 5.0);
    let tag = d.marks.texts.iter().find(|x| x.text == "-K1").unwrap();
    assert!(tag.pos.1 > 200.0, "{:?}", tag.pos);
    // A very long tag is cut to fit and stays between the sheet edges.
    let long = format!("-{}", "X".repeat(200));
    let f = features_from_text(7, long, None, None, None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    let d = plate_drawing(&l, &[f], &t, &Surface::Plate, 5.0);
    let tag = d
        .marks
        .texts
        .iter()
        .find(|x| x.text.starts_with("-X"))
        .unwrap();
    assert!(tag.text.chars().count() <= 24, "{}", tag.text);
}

#[test]
fn every_rail_carries_its_mark_clear_of_the_devices_and_other_text() {
    let mut l = layout();
    l.rails.push(Rail {
        id: 2,
        x: 10.0,
        y: 300.0,
        length: 580.0,
        vertical: false,
    });
    let f = features_from_text(7, "-K1", None, Some("5,5,4.2"), None);
    let t = drill_table(&l, std::slice::from_ref(&f));
    let d = plate_drawing(&l, &[f], &t, &Surface::Plate, 5.0);
    let at = |name: &str| {
        d.marks
            .texts
            .iter()
            .find(|x| x.text == name)
            .unwrap_or_else(|| panic!("no mark {name}"))
    };
    // Counted from the top: the rail at y 100 is Rail 1, the one at 300 is Rail 2.
    assert!(at("Rail 1").pos.1 < at("Rail 2").pos.1);
    // It sits at the start of its rail (x 10..), well away from the device
    // outline at x 100..140, y 120..200, and on the sheet.
    let m = at("Rail 1").pos;
    assert!(m.0 >= 0.0 && m.0 < 60.0 && m.1 > 0.0, "{m:?}");
}

#[test]
fn tags_of_narrow_neighbours_use_further_rows_instead_of_printing_into_each_other() {
    let mut l = layout();
    l.placements.clear();
    let mut features = Vec::new();
    for i in 0..4_u64 {
        l.placements.push(Placement {
            id: 10 + i,
            x: 100.0 + i as f64 * 9.0,
            y: 120.0,
            rotated: false,
            size: Size::from_part(Some(8.0), Some(80.0)),
            clearance: None,
            margins: Margins::default(),
            rail: Some(1),
        });
        features.push(features_from_text(
            10 + i,
            format!("-Q{}", i + 1),
            None,
            None,
            None,
        ));
    }
    let t = drill_table(&l, &features);
    let d = plate_drawing(&l, &features, &t, &Surface::Plate, 5.0);
    let tags: Vec<_> = d
        .marks
        .texts
        .iter()
        .filter(|x| x.text.starts_with("-Q"))
        .collect();
    assert_eq!(tags.len(), 4);
    // Each tag is 3 characters of 0.6 x text height wide: two tags on one row
    // would have to be at least that far apart, and none is.
    let width = 3.0 * 0.6 * novo_layout::plate_drawing::TEXT_MM * 5.0;
    for (n, a) in tags.iter().enumerate() {
        for b in &tags[n + 1..] {
            let apart_x = (a.pos.0 - b.pos.0).abs() >= width;
            let apart_y = (a.pos.1 - b.pos.1).abs() >= novo_layout::plate_drawing::TEXT_MM * 5.0;
            assert!(apart_x || apart_y, "{} and {} overlap", a.text, b.text);
        }
    }
}

#[test]
fn every_duct_carries_its_mark_counted_like_the_drill_plan_and_the_cut_list() {
    let mut l = layout();
    for (id, y) in [(30_u64, 500.0), (20, 400.0)] {
        l.ducts.push(novo_layout::Duct {
            id,
            x: 10.0,
            y,
            length: 500.0,
            width: 40.0,
            vertical: false,
        });
    }
    let t = drill_table(&l, &[]);
    let d = plate_drawing(&l, &[], &t, &Surface::Plate, 5.0);
    let at = |name: &str| {
        d.marks
            .texts
            .iter()
            .find(|x| x.text == name)
            .unwrap_or_else(|| panic!("no mark {name}"))
            .pos
    };
    // The duct at y 400 (id 20) is above the one at y 500 (id 30).
    assert!(
        at("Duct 1").1 < at("Duct 2").1,
        "{:?} {:?}",
        at("Duct 1"),
        at("Duct 2")
    );
}

#[test]
fn the_grid_snap_never_makes_a_too_close_warning_of_its_own() {
    // The neighbour (id 7) is 40 mm wide at x 100..140 and needs 10 mm. A
    // device dropped at x 150.6 is 10.6 mm away; the 5 mm grid would round it
    // to 150, 10 mm away: just enough. At 153.9 the grid gives 155; at 148.4
    // (8.4 mm away, already too close) the grid point stays.
    let l = layout();
    let size = Size::from_part(Some(20.0), Some(20.0));
    let (x, _) = l.snapped_clear(9, size, 150.6, 300.0);
    assert_eq!(x, 150.0);
    // A neighbour needing 12 mm: 150 is too close, so the snap moves out to
    // the next grid point that keeps clear instead of warning.
    let mut wide = layout();
    wide.placements[0].clearance = Some(12.0);
    let (x, _) = wide.snapped_clear(9, size, 150.6, 100.0);
    assert!(x >= 152.0, "{x}");
    assert_eq!(x % 5.0, 0.0, "stays on the grid when a grid point is clear");
    // Already too close at the raw point: the snap still moves out to the
    // nearest grid point that keeps clear.
    let (x, _) = l.snapped_clear(9, size, 146.0, 120.0);
    assert_eq!(x, 150.0);
}

#[test]
fn a_drop_well_inside_the_clearance_stays_there_and_never_on_the_neighbour() {
    // The neighbour (id 7) spans x 100..140 and needs 10 mm. A device dropped
    // 3 mm beside it was meant that close: it stays (grid 145, 5 mm away, so
    // the too-close warning appears). It used to be moved onto the neighbour
    // (which counted as clear) and refused.
    let l = layout();
    let size = Size::from_part(Some(20.0), Some(20.0));
    let (x, _) = l.snapped_clear(9, size, 143.0, 120.0);
    assert_eq!(x, 145.0);
    // 1 mm beside it: the grid point touches the neighbour but does not lie on it.
    let (x, _) = l.snapped_clear(9, size, 141.0, 120.0);
    assert!(x == 140.0 || x == 145.0, "{x}");
    // Dragged one full grid step closer than clear (150 to 145): it goes there.
    let (x, _) = l.snapped_clear(9, size, 145.0, 120.0);
    assert_eq!(x, 145.0);
}

#[test]
fn a_door_device_is_not_drawn_on_the_plate_sheet() {
    let f = [features_from_text(7, "-S1", None, None, None)];
    let tags = |l: &CabinetLayout| {
        let t = drill_table(l, &f);
        let d = plate_drawing(l, &f, &t, &Surface::Plate, 1.0);
        d.marks.texts.iter().any(|x| x.text == "-S1")
    };
    let mut l = layout();
    assert!(tags(&l));
    l.off_plate.insert(7, "door".to_owned());
    assert!(!tags(&l));
}

#[test]
fn the_plate_drawing_the_template_and_the_drill_plan_drill_the_same_holes() {
    let mut l = layout();
    l.ducts.push(novo_layout::Duct {
        id: 9,
        x: 10.0,
        y: 300.0,
        width: 40.0,
        length: 580.0,
        vertical: false,
    });
    let table = drill_table(&l, &[]);
    let count = table.holes.len() + table.duct_holes.len();
    assert!(!table.duct_holes.is_empty());

    // The hole table of the plate drawing: number, dia, x, y, source.
    let drawing = tables(&table, &Surface::Plate);
    let rows = &drawing
        .iter()
        .find(|b| b.title == "Drill holes")
        .unwrap()
        .rows;
    let listed: Vec<(String, String, String)> = rows
        .iter()
        .map(|r| (r[0].clone(), r[2].clone(), r[3].clone()))
        .collect();
    assert_eq!(listed.len(), count);

    let plan = novo_layout::drill_plan::plan("P", "T", &l, &table, &Default::default(), true);
    let steps: Vec<(String, String, String)> = plan.sheets[0]
        .groups
        .iter()
        .flat_map(|g| &g.steps)
        .filter(|s| !s.label.starts_with('C'))
        .map(|s| (s.label.clone(), mm(s.x), mm(s.y)))
        .collect();
    assert_eq!(steps.len(), count);
    for step in &steps {
        assert!(
            listed.contains(step),
            "{step:?} is not on the plate drawing"
        );
    }

    let (sheets, _) = novo_layout::template::template_sheets("T", &l, &[]);
    assert_eq!(sheets[0].holes.len(), count);
}

#[test]
fn a_door_cutout_part_still_on_a_rail_is_not_drawn_on_the_plate_sheet() {
    let tags = |mounting| {
        let f = [features_from_text(7, "-S1", mounting, None, None)];
        let l = layout();
        let t = drill_table(&l, &f);
        let d = plate_drawing(&l, &f, &t, &Surface::Plate, 1.0);
        d.marks.texts.iter().any(|x| x.text == "-S1")
    };
    assert!(tags(None));
    assert!(!tags(Some("door_cutout")));
}
