//! Cable entries in the drill table and the parts lines (E3 of `docs/design/cable-entries.md`).

use novo_layout::Plate;
use novo_layout::drill::{CutoutShape, Surface, drill_table};
use novo_layout::drill_plan::{Basis, plan};
use novo_layout::enclosure::Enclosure;
use novo_layout::entries::Entry;
use novo_layout::entry_work::{EntryPlate, LineKind, dims, on_wall, part_lines};
use novo_layout::state::CabinetLayout;
use std::collections::HashMap;

fn layout(entries: &[(&str, &str)], plates: &[(&str, &str)]) -> CabinetLayout {
    let plate = Plate {
        width: 600.0,
        height: 800.0,
        margin: 10.0,
    };
    let mut l = CabinetLayout::new(plate);
    let e = Enclosure {
        width: 800.0,
        height: 1000.0,
        depth: 300.0,
        plate_setback: 0.0,
        door: None,
        front_clearance: None,
        hinge_side_clearance: None,
    };
    let (surfaces, _) = novo_layout::surfaces::Surfaces::from_enclosure(&e, &l.plate, &[]);
    l.surface_sizes = surfaces
        .list
        .iter()
        .map(|s| (s.name.clone(), (s.width, s.height)))
        .collect();
    l.enclosure = Some(e);
    l.entries = entries
        .iter()
        .map(|(n, t)| Entry::parse(n, t).unwrap())
        .collect();
    l.entry_plates = plates
        .iter()
        .map(|(n, t)| EntryPlate::parse(n, t).unwrap())
        .collect();
    for p in &l.entry_plates {
        l.surface_sizes.insert(p.sheet(), (p.w, p.h));
    }
    l
}

#[test]
fn an_entry_on_the_bottom_is_a_round_cutout_in_the_floor_at_mid_depth() {
    // The plate is centred: 100 mm from the left wall; a bottom entry at plate x 250 is at 350.
    let l = layout(&[("g1", "bottom 250 790 M25")], &[]);
    let t = drill_table(&l, &[]);
    assert!(t.problems.is_empty(), "{:?}", t.problems);
    let (_, floor) = t.on(&Surface::Named("floor".into()));
    assert_eq!(floor.len(), 1);
    assert_eq!(floor[0].shape, CutoutShape::Round { dia: 25.5 });
    assert_eq!((floor[0].x, floor[0].y), (350.0, 150.0));
    assert_eq!(floor[0].source, "Entry g1");
}

#[test]
fn a_stated_depth_and_the_side_walls_are_used() {
    let l = layout(
        &[
            ("a", "left 0 400 PG21 depth 80"),
            ("b", "right 600 100 hole 22"),
        ],
        &[],
    );
    let t = drill_table(&l, &[]);
    let (_, left) = t.on(&Surface::Named("left".into()));
    // plate_y = (1000 - 800) / 2 = 100
    assert_eq!((left[0].x, left[0].y), (80.0, 500.0));
    assert_eq!(left[0].shape, CutoutShape::Round { dia: 28.3 });
    let (_, right) = t.on(&Surface::Named("right".into()));
    assert_eq!((right[0].x, right[0].y), (150.0, 200.0));
    assert_eq!(right[0].shape, CutoutShape::Round { dia: 22.0 });
}

#[test]
fn a_gland_plate_is_a_rect_cutout_and_its_entries_are_holes_on_its_own_sheet() {
    let l = layout(
        &[
            ("g1", "bottom 210 800 M20 plate gp"),
            ("g2", "bottom 270 800 M20 plate gp"),
        ],
        &[("gp", "bottom 180 770 120 60 cut 90x30")],
    );
    let t = drill_table(&l, &[]);
    assert!(t.problems.is_empty(), "{:?}", t.problems);
    let (_, floor) = t.on(&Surface::Named("floor".into()));
    assert_eq!(floor.len(), 1);
    assert_eq!(floor[0].shape, CutoutShape::Rect { w: 90.0, h: 30.0 });
    assert_eq!(floor[0].source, "Gland plate gp");
    let (_, sheet) = t.on(&Surface::Named("gland plate gp".into()));
    assert_eq!(sheet.len(), 2);
    assert_eq!((sheet[0].x, sheet[0].y), (30.0, 30.0));
    assert_eq!((sheet[1].x, sheet[1].y), (90.0, 30.0));
}

#[test]
fn what_cannot_be_drilled_is_a_sentence_never_a_row() {
    let l = layout(
        &[
            ("lost", "bottom 10 10 M20 plate nope"),
            ("out", "bottom 50 10 M20 plate gp"),
        ],
        &[("gp", "bottom 180 770 120 60 cut 90x30")],
    );
    let t = drill_table(&l, &[]);
    assert!(t.cutouts.iter().all(|c| c.source != "Entry lost"));
    assert!(t.cutouts.iter().all(|c| c.source != "Entry out"));
    assert!(t.problems.iter().any(|p| p.contains("nope is not defined")));
    assert!(
        t.problems
            .iter()
            .any(|p| p.contains("outside gland plate gp"))
    );

    let mut none = layout(&[("g", "bottom 100 100 M20")], &[]);
    none.enclosure = None;
    none.surface_sizes.clear();
    let t = drill_table(&none, &[]);
    assert!(t.cutouts.is_empty());
    assert!(t.problems.iter().any(|p| p.contains("no enclosure")));
}

#[test]
fn glands_whose_lock_nuts_touch_are_reported() {
    // M25 nut: 30 mm across flats, 34.6 mm across corners.
    let close = layout(
        &[
            ("a", "bottom 100 790 M25 depth 100"),
            ("b", "bottom 130 790 M25 depth 100"),
        ],
        &[],
    );
    let p = drill_table(&close, &[]).problems;
    assert!(
        p.iter()
            .any(|p| p.contains("30 mm apart") && p.contains("34.64")),
        "{p:?}"
    );
    let ok = layout(
        &[
            ("a", "bottom 100 790 M25 depth 100"),
            ("b", "bottom 140 790 M25 depth 100"),
        ],
        &[],
    );
    assert!(drill_table(&ok, &[]).problems.is_empty());
}

#[test]
fn the_drill_plan_says_the_rows_come_from_the_project_entries() {
    let l = layout(&[("g1", "bottom 250 790 M25")], &[]);
    let t = drill_table(&l, &[]);
    let p = plan("P", "T", &l, &t, &HashMap::new(), false);
    let basis: Vec<Basis> = p
        .sheets
        .iter()
        .flat_map(|s| {
            s.groups
                .iter()
                .flat_map(|g| g.steps.iter().map(|s| s.basis))
        })
        .collect();
    assert!(!basis.is_empty());
    assert!(basis.iter().all(|b| *b == Basis::Entry));
}

#[test]
fn on_wall_follows_the_enclosure_frames() {
    let l = layout(&[], &[]);
    assert_eq!(
        on_wall(&l, novo_layout::entries::Side::Roof, 0.0, 0.0, Some(10.0)),
        Some(("roof", 100.0, 10.0))
    );
}

#[test]
fn every_gland_size_has_dimensions_and_the_nut_is_wider_than_the_hole() {
    for g in novo_layout::entries::GLANDS {
        let d = dims(g.name).unwrap_or_else(|| panic!("{} has no dimensions", g.name));
        assert!(
            d.wrench_mm > g.hole_mm,
            "{}: nut narrower than hole",
            g.name
        );
        assert!(d.across_corners_mm() > d.wrench_mm);
    }
}

#[test]
fn parts_lines_count_a_gland_and_a_nut_per_entry_and_merge_equal_rows() {
    let entries: Vec<Entry> = [
        ("g1", "bottom 100 790 M25"),
        ("g2", "bottom 200 790 M25 shield"),
        ("g3", "bottom 300 790 M25 part 1234.5"),
        ("g4", "bottom 400 790 M20"),
        ("h1", "left 10 10 hole 22"),
    ]
    .iter()
    .map(|(n, t)| Entry::parse(n, t).unwrap())
    .collect();
    let plates = [EntryPlate::parse("gp", "bottom 0 0 100 50 part GP-1").unwrap()];
    let lines = part_lines(&entries, &plates);
    let glands: Vec<_> = lines.iter().filter(|l| l.kind == LineKind::Gland).collect();
    assert_eq!(
        glands.len(),
        4,
        "M25, M25 EMC, M25 part, M20; the plain hole has none"
    );
    assert!(glands.iter().filter(|l| l.typical).count() == 3);
    let nuts: Vec<_> = lines
        .iter()
        .filter(|l| l.kind == LineKind::LockNut)
        .collect();
    let m25 = nuts
        .iter()
        .find(|l| l.description.starts_with("Lock nut M25"))
        .unwrap();
    assert_eq!(
        (m25.quantity, m25.used_by.as_slice()),
        (3, ["g1", "g2", "g3"].map(String::from).as_slice())
    );
    assert!(m25.description.contains("30 mm across flats"));
    let plate = lines.iter().find(|l| l.kind == LineKind::Plate).unwrap();
    assert_eq!(
        (plate.article.as_deref(), plate.typical),
        (Some("GP-1"), false)
    );
}

#[test]
fn a_gland_plate_is_fixed_with_corner_holes_in_its_wall_by_a_rule() {
    let l = layout(&[], &[("gp", "bottom 180 770 120 60 cut 90x30")]);
    let t = drill_table(&l, &[]);
    let (holes, _) = t.on(&Surface::Named("floor".into()));
    // 120 x 60: only the four corners (spans 100 and 40 are under the pitch of 150 mm).
    assert_eq!(holes.len(), 4, "{holes:?}");
    assert!(
        holes
            .iter()
            .all(|h| h.dia == 5.5 && h.source == "Gland plate gp fixing")
    );
    let xs: Vec<f64> = holes.iter().map(|h| h.x).collect();
    assert!(xs.contains(&290.0) && xs.contains(&390.0), "{xs:?}");
    let p = plan("P", "T", &l, &t, &HashMap::new(), false);
    let rule = p
        .sheets
        .iter()
        .flat_map(|s| {
            s.groups
                .iter()
                .flat_map(|g| g.steps.iter().map(|s| s.basis))
        })
        .any(|b| b == Basis::Rule);
    assert!(rule, "fixing holes are a planning rule");

    let none = layout(&[], &[("gp", "bottom 180 770 120 60 cut 90x30 fix none")]);
    assert!(drill_table(&none, &[]).holes.is_empty());
    let long = EntryPlate::parse("w", "bottom 0 0 400 60").unwrap();
    assert_eq!(long.fixing_holes().len(), 8, "{:?}", long.fixing_holes());
}

#[test]
fn unused_punched_holes_need_blanking_plugs_and_too_many_entries_are_reported() {
    let entries: Vec<Entry> = [
        ("a", "bottom 200 790 M25 plate gp"),
        ("b", "bottom 230 790 M25 plate gp"),
    ]
    .iter()
    .map(|(n, t)| Entry::parse(n, t).unwrap())
    .collect();
    let plate =
        EntryPlate::parse("gp", "bottom 180 770 120 60 cut 90x30 punched M25:4,M20:2").unwrap();
    let lines = part_lines(&entries, std::slice::from_ref(&plate));
    let plug = |s: &str| {
        lines
            .iter()
            .find(|l| l.kind == LineKind::Plug && l.description.ends_with(s))
            .map_or(0, |l| l.quantity)
    };
    assert_eq!((plug("M25"), plug("M20")), (2, 2));
    let fixing = lines.iter().find(|l| l.kind == LineKind::Fixing).unwrap();
    assert_eq!(fixing.quantity, 4);

    let mut l = layout(&[], &[]);
    l.entries = entries;
    l.entry_plates =
        vec![EntryPlate::parse("gp", "bottom 180 770 120 60 cut 90x30 punched M25:1").unwrap()];
    let t = drill_table(&l, &[]);
    assert!(
        t.problems
            .iter()
            .any(|p| p.contains("has 1 M25 holes and 2 entries")),
        "{:?}",
        t.problems
    );
    assert!(EntryPlate::parse("gp", "bottom 0 0 1 1 punched M99:2").is_err());
}

/// Nothing about the opening follows from the plate's size: without the maker's figure the wall
/// gets no cut-out and no fixing holes, and the plan says why. A cut-out the planned holes would
/// reach into keeps its opening and loses the holes.
#[test]
fn only_a_stated_cut_out_is_drilled() {
    let l = layout(&[], &[("gp", "bottom 180 770 142 88")]);
    let t = drill_table(&l, &[]);
    assert!(t.cutouts.is_empty());
    assert!(t.holes.iter().all(|h| !h.source.ends_with("fixing")));
    assert!(
        t.problems
            .iter()
            .any(|p| p.contains("cut-out is not known"))
    );
    let l = layout(&[], &[("gp", "bottom 180 770 142 88 cut 130x80")]);
    let t = drill_table(&l, &[]);
    assert_eq!(t.cutouts.len(), 1);
    assert!(t.holes.iter().all(|h| !h.source.ends_with("fixing")));
    assert!(
        t.problems
            .iter()
            .any(|p| p.contains("reach into the cut-out"))
    );
    for bad in ["cut 142x56", "cut 110x88", "cut 110", "cut 0x56"] {
        let text = format!("bottom 180 770 142 88 {bad}");
        assert!(EntryPlate::parse("gp", &text).is_err(), "{bad}");
    }
}

/// On a side wall the plate's `W` runs toward the door, on the floor its `H` does.
#[test]
fn a_stated_depth_is_to_the_plates_near_edge_on_every_wall() {
    for (wall, centre) in [
        ("bottom", 84.0),
        ("roof", 84.0),
        ("left", 111.0),
        ("right", 111.0),
    ] {
        let plate = EntryPlate::parse("gp", &format!("{wall} 200 300 142 88 depth 40")).unwrap();
        assert_eq!(plate.centre_depth(), Some(centre), "{wall}");
    }
}
