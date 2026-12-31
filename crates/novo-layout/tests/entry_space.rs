use novo_layout::entries::{Assigned, Assignment, CableNeed, Class, Entry, Source};
use novo_layout::entry_space::{bend_problems, bend_room_mm, overhangs, plate_use};
use novo_layout::entry_work::EntryPlate;
use novo_layout::state::CabinetLayout;
use novo_layout::{Margins, Placement, Plate, Size};

fn plate() -> EntryPlate {
    EntryPlate::parse("gp1", "bottom 100 700 200 100").unwrap()
}

#[test]
fn fill_counts_each_nut_as_a_square_across_its_corners() {
    let e = Entry::parse("a", "bottom 150 750 M20 plate gp1").unwrap();
    let used = plate_use(&[plate()], &[e]);
    let across = 24.0 / (std::f64::consts::PI / 6.0).cos();
    assert_eq!(used[0].entries, 1);
    assert!((used[0].fill - across * across / 20_000.0).abs() < 1e-9);
}

#[test]
fn a_nut_over_the_edge_is_named_and_one_inside_is_not() {
    let near = Entry::parse("near", "bottom 105 750 M20 plate gp1").unwrap();
    let fine = Entry::parse("fine", "bottom 200 750 M20 plate gp1").unwrap();
    let found = overhangs(&[plate()], &[near, fine]);
    assert_eq!(found.len(), 1, "{found:?}");
    // Nut 27.7 mm across: 13.9 to the centre, 5 mm of plate, 9 mm over (rounded up).
    assert!(found[0].starts_with("Entry near: the lock nut hangs 9 mm"));
}

fn layout_with_device(bottom_of_device: f64) -> (CabinetLayout, Vec<CableNeed>, Assignment) {
    let mut layout = CabinetLayout::new(Plate {
        width: 400.0,
        height: 600.0,
        margin: 10.0,
    });
    layout.entries = vec![Entry::parse("e1", "bottom 100 600 M20").unwrap()];
    layout.placements = vec![Placement {
        id: 1,
        x: 80.0,
        y: bottom_of_device - 90.0,
        rotated: false,
        size: Size {
            width: 45.0,
            height: 90.0,
            guessed: false,
        },
        clearance: None,
        margins: Margins::default(),
        rail: None,
    }];
    let need = CableNeed {
        tag: "W1".into(),
        od_mm: Some(10.0),
        od_estimated: false,
        shielded: false,
        class: Class::Power,
        toward: None,
        near: (100.0, 500.0),
    };
    let assignment = Assignment {
        assigned: vec![Assigned {
            cable: "W1".into(),
            entry: "e1".into(),
            source: Source::Explicit,
        }],
        problems: Vec::new(),
    };
    (layout, vec![need], assignment)
}

#[test]
fn a_device_close_behind_the_gland_leaves_too_little_room_to_bend() {
    assert_eq!(bend_room_mm(10.0, 6.0), 70.0);
    let (layout, needs, assignment) = layout_with_device(560.0);
    let found = bend_problems(&layout, &needs, &assignment, 6.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("Cable W1 at entry e1: 40 mm to bend in, 70 mm needed"));
    let (layout, needs, assignment) = layout_with_device(500.0);
    assert!(bend_problems(&layout, &needs, &assignment, 6.0).is_empty());
    // The sentence adds up, with a factor that is not whole.
    let (layout, needs, assignment) = layout_with_device(560.0);
    let found = bend_problems(&layout, &needs, &assignment, 7.5);
    assert!(
        found[0]
            .contains("85 mm needed (planning radius 7.5 x 10.0 mm plus the cable's own 10.0 mm"),
        "{found:?}"
    );
    // Exactly the room it needs is enough.
    let (layout, needs, assignment) = layout_with_device(530.0);
    assert!(bend_problems(&layout, &needs, &assignment, 6.0).is_empty());
}

#[test]
fn an_estimated_diameter_is_said_in_the_bend_warning() {
    let (layout, mut needs, assignment) = layout_with_device(560.0);
    needs[0].od_estimated = true;
    let found = bend_problems(&layout, &needs, &assignment, 7.5);
    assert!(found[0].contains("estimated diameter"), "{found:?}");
}

#[test]
fn a_nut_on_the_very_edge_of_the_plate_is_still_judged() {
    // The plate starts at x 100, y 700 and is 200 x 100.
    for at in [
        "bottom 100 750 M20 plate gp1",
        "bottom 300 750 M20 plate gp1",
        "bottom 200 700 M20 plate gp1",
        "bottom 200 800 M20 plate gp1",
    ] {
        let e = Entry::parse("edge", at).unwrap();
        let found = overhangs(&[plate()], &[e]);
        assert_eq!(found.len(), 1, "{at}: {found:?}");
        assert!(found[0].contains("hangs 14 mm"), "{found:?}");
    }
}

#[test]
fn one_gland_is_not_said_in_the_plural() {
    let mut layout = CabinetLayout::new(Plate {
        width: 400.0,
        height: 900.0,
        margin: 10.0,
    });
    layout.entry_plates = vec![plate()];
    layout.entries = vec![Entry::parse("a", "bottom 150 750 M20 plate gp1").unwrap()];
    let (lines, _) = novo_layout::entry_space::notes(&layout, &[], &Assignment::default(), 6.0);
    assert!(lines[0].contains(": 1 gland,"), "{lines:?}");
}

/// A hole beside the plate is the drill table's to report, not a nut hanging over an edge.
#[test]
fn a_hole_outside_the_plate_is_not_judged_as_an_overhang() {
    for at in [
        "bottom 310 750 M20 plate gp1",
        "bottom 200 810 M20 plate gp1",
    ] {
        let e = Entry::parse("out", at).unwrap();
        let found = overhangs(&[plate()], &[e]);
        assert!(found.is_empty(), "{at}: {found:?}");
    }
}

/// A hole of 20 mm with its centre 10 mm from the edge just fits; half a millimetre nearer and it
/// hangs over.
#[test]
fn a_nut_that_just_fits_is_not_reported() {
    let fits = Entry::parse("fits", "bottom 110 750 hole 20 plate gp1").unwrap();
    assert!(overhangs(&[plate()], &[fits]).is_empty());
    let over = Entry::parse("over", "bottom 109.5 750 hole 20 plate gp1").unwrap();
    assert_eq!(overhangs(&[plate()], &[over]).len(), 1);
}
