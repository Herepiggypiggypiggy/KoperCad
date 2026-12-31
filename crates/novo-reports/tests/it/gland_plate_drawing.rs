//! A maker's gland plate on all four walls, every printed figure worked out by hand.
//!
//! nVent Eldon AF00SR5, gland plate type 0S: opening 110 x 56, plate width 142, depth 88
//! (<https://docs.rs-online.com/f9c9/A700000009963834.pdf>, and the opening again in
//! <https://www.nvent.com/sites/default/files/dam/g6dt3xswyu/afenglish.pdf>). Neither sheet
//! gives where the screw holes are, so nothing about them is printed.

use novo_core::{MountingPlate, Project, Structure, Value};
use novo_layout::enclosure::Enclosure;
use novo_layout::model::set_enclosure;
use novo_reports::Report;

/// Inside 1000 x 1400 x 300 with a 900 x 1300 mounting plate, so the plate's corner is 50 mm
/// from the left wall and 50 mm from the top. Every gland plate starts 40 mm from the back.
fn cabinet(cut: &str) -> Project {
    let mut project = Project::new("t");
    project
        .transact("cabinet", |tx| {
            let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
            tx.update::<Structure>(cab, |s| {
                s.plate = Some(MountingPlate {
                    width: 900.0,
                    height: 1300.0,
                    margin: 0.0,
                });
            })?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 1000.0,
                    height: 1400.0,
                    depth: 300.0,
                    plate_setback: 0.0,
                    door: None,
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            for (name, at) in [
                ("f", "bottom 200 1300"),
                ("r", "roof 400 0"),
                ("l", "left 0 300"),
                ("s", "right 900 500"),
            ] {
                tx.set_property(
                    cab,
                    format!("entryplate.{name}"),
                    Some(Value::Text(format!("{at} 142 88 {cut} depth 40"))),
                )?;
            }
            // One gland 30 along and 40 across from each plate's corner, inside the opening.
            for (name, at) in [
                ("ef", "bottom 230 1340 M20 plate f"),
                ("er", "roof 430 40 M20 plate r"),
                ("el", "left 30 340 M20 plate l"),
                ("es", "right 930 540 M20 plate s"),
            ] {
                tx.set_property(
                    cab,
                    novo_layout::entries::key(name),
                    Some(Value::Text(at.into())),
                )?;
            }
            Ok(())
        })
        .unwrap();
    project
}

#[test]
fn the_order_sheet_prints_the_drawing_and_the_place_on_each_wall() {
    let project = cabinet("cut 110x56");
    let rows = novo_reports::enclosure_sheet::EnclosureSheet
        .generate(&project)
        .sections[0]
        .text_rows();
    let row = |item: &str| {
        let r = rows.iter().find(|r| r[0] == item).expect(item);
        (r[1].as_str(), r[2].as_str())
    };
    // Centre across: 50 + X + 71. Centre from the back: 40 + 44 on floor and roof, 40 + 71 on
    // the side walls. Centre from the top: 50 + Y + 44.
    for (name, place, wall) in [
        ("f", "321 mm from left, 84 mm from back", "on the floor"),
        ("r", "521 mm from left, 84 mm from back", "on the roof"),
        ("l", "111 mm from back, 394 mm from top", "on the left wall"),
        (
            "s",
            "111 mm from back, 594 mm from top",
            "on the right wall",
        ),
    ] {
        assert_eq!(row(&format!("Gland plate {name}")), ("142 x 88 mm", wall));
        assert_eq!(
            row(&format!("Cut-out, gland plate {name}")),
            (&*format!("110 x 56 mm; {place} to the centre"), wall)
        );
        assert_eq!(
            row(&format!("Fixing holes, gland plate {name}")).0,
            "positions not given, see the maker's drawing"
        );
        assert!(
            row(&format!("Holes, gland plate {name}"))
                .0
                .starts_with("1 x gland M20")
        );
    }
}

#[test]
fn an_opening_the_drawing_does_not_give_is_said_to_be_unknown() {
    let rows = novo_reports::enclosure_sheet::EnclosureSheet
        .generate(&cabinet(""))
        .sections[0]
        .text_rows();
    let cut = rows
        .iter()
        .find(|r| r[0] == "Cut-out, gland plate f")
        .unwrap();
    assert_eq!(
        cut[1],
        "size: see maker's drawing; 321 mm from left, 84 mm from back to the centre"
    );
    assert!(rows.iter().all(|r| !r[1].contains("110")));
}

#[test]
fn the_entry_schedule_places_each_gland_on_its_plates_wall() {
    let rows = novo_reports::entry_schedule::EntrySchedule
        .generate(&cabinet("cut 110x56"))
        .sections[0]
        .text_rows();
    // Plate corner plus 30 and 40: floor and roof (from left, from back), sides (from top,
    // from back).
    for (name, wall, place) in [
        ("ef", "bottom", ["280", "", "80"]),
        ("er", "roof", ["480", "", "80"]),
        ("el", "left", ["", "390", "70"]),
        ("es", "right", ["", "590", "70"]),
    ] {
        let row = rows.iter().find(|r| r[0] == name).expect(name);
        assert_eq!(row[1], wall, "{name}");
        assert_eq!(row[2..5], place, "{name}");
    }
}

/// The opening starts 16 mm inside the plate (142 - 110 and 88 - 56, halved): an M20 hole of
/// 20.5 mm needs its centre at least 26.25 mm from the plate's corner, and 26.25 short of the
/// far edges.
#[test]
fn a_gland_that_reaches_past_the_opening_is_said_to_on_both_sheets() {
    for (x, y, past) in [
        (27.0, 44.0, false),
        (115.0, 61.0, false),
        (26.0, 44.0, true),
        (116.0, 44.0, true),
        (71.0, 26.0, true),
        (71.0, 62.0, true),
    ] {
        let mut project = cabinet("cut 110x56");
        let cab = project.structures().next().unwrap().id;
        let entry = format!("bottom {} {} M20 plate f", 200.0 + x, 1300.0 + y);
        project
            .transact("move", |tx| {
                tx.set_property(
                    cab,
                    novo_layout::entries::key("ef"),
                    Some(Value::Text(entry.clone())),
                )?;
                Ok(())
            })
            .unwrap();
        let said = |rows: Vec<Vec<String>>, first: &str| {
            let row = rows.into_iter().find(|r| r[0] == first).unwrap();
            row.last().unwrap().contains("reaches past the cut-out")
        };
        let order = novo_reports::enclosure_sheet::EnclosureSheet.generate(&project);
        assert_eq!(
            said(order.sections[0].text_rows(), "Holes, gland plate f"),
            past,
            "{x} {y}"
        );
        let schedule = novo_reports::entry_schedule::EntrySchedule.generate(&project);
        assert_eq!(
            said(schedule.sections[0].text_rows(), "ef"),
            past,
            "{x} {y}"
        );
        let layout = novo_layout::model::load(&project, cab).unwrap();
        let drill = novo_layout::drill::drill_table(&layout, &[]);
        assert_eq!(
            drill.problems.iter().any(|p| p.contains("reaches past")),
            past,
            "{x} {y}"
        );
    }
}

#[test]
fn only_the_row_of_the_size_that_reaches_past_is_noted() {
    let mut project = cabinet("cut 110x56");
    let cab = project.structures().next().unwrap().id;
    project
        .transact("a big one", |tx| {
            tx.set_property(
                cab,
                novo_layout::entries::key("big"),
                Some(Value::Text("bottom 310 1340 M40 plate f".into())),
            )?;
            Ok(())
        })
        .unwrap();
    let rows = novo_reports::enclosure_sheet::EnclosureSheet
        .generate(&project)
        .sections[0]
        .text_rows();
    let holes: Vec<_> = rows
        .iter()
        .filter(|r| r[0] == "Holes, gland plate f")
        .collect();
    assert_eq!(holes.len(), 2, "{holes:?}");
    for row in holes {
        let noted = row[2] == "reaches past the cut-out";
        assert_eq!(noted, row[1].contains("M40"), "{row:?}");
    }
}
