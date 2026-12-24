//! Cable entries appear in the bill of materials and the drill table of a stored project
//! (E3 of `docs/design/cable-entries.md`).

use novo_core::{DeviceTag, MountingPlate, Project, Value};
use novo_reports::{BillOfMaterials, Report};

fn project(props: &[(&str, &str)]) -> (Project, novo_core::StructureId) {
    let mut p = Project::new("t");
    let mut id = None;
    p.transact("cabinet", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
        novo_layout::model::set_plate(
            tx,
            cab,
            MountingPlate {
                width: 560.0,
                height: 1700.0,
                margin: 10.0,
            },
        )?;
        for (k, v) in props {
            tx.set_property(cab, *k, Some(Value::Text((*v).into())))?;
        }
        id = Some(cab);
        Ok(())
    })
    .unwrap();
    (p, id.unwrap())
}

#[test]
fn no_entries_no_section() {
    let (p, _) = project(&[]);
    assert!(BillOfMaterials.generate(&p).section("entries").is_none());
}

#[test]
fn entries_become_gland_nut_and_plate_rows_marked_typical_or_part() {
    let (p, _) = project(&[
        ("entry.g1", "bottom 100 790 M25"),
        ("entry.g2", "bottom 200 790 M25"),
        ("entry.g3", "bottom 300 790 M20 part 1234.5"),
        ("entryplate.gp", "bottom 0 0 100 50 part GP-1"),
    ]);
    let out = BillOfMaterials.generate(&p);
    let rows = out.section("entries").unwrap().text_rows();
    let find = |s: &str| {
        rows.iter()
            .find(|r| r.iter().any(|c| c.contains(s)))
            .unwrap()
    };
    let g25 = find("Cable gland M25");
    assert!(
        g25.contains(&"2".to_owned()) && g25.contains(&"typical".to_owned()),
        "{g25:?}"
    );
    assert!(g25.contains(&"g1, g2".to_owned()), "{g25:?}");
    let g20 = find("Cable gland M20");
    assert!(
        g20.contains(&"1234.5".to_owned()) && g20.contains(&"part".to_owned()),
        "{g20:?}"
    );
    assert!(find("Lock nut M25").contains(&"2".to_owned()));
    assert!(find("Gland plate 100 x 50").contains(&"GP-1".to_owned()));
}

#[test]
fn a_stored_project_gives_the_layout_its_entries_and_the_drill_table_their_holes() {
    let (p, id) = project(&[
        ("entry.g1", "bottom 100 790 M25"),
        ("entry.broken", "sideways 1 2 M25"),
        ("entryplate.gp", "bottom 80 770 120 60"),
    ]);
    let layout = novo_layout::model::load(&p, id).unwrap();
    assert_eq!(layout.entries.len(), 1);
    // The gland plate's own drill sheet has the plate's size, not the mounting plate's.
    assert_eq!(
        layout.surface_sizes.get("gland plate gp"),
        Some(&(120.0, 60.0))
    );
    assert!(
        layout
            .entry_problems
            .iter()
            .any(|s| s.contains("entry.broken"))
    );
    // No enclosure interior is set: the sentence says why there is no hole.
    let t = novo_layout::drill::drill_table(&layout, &[]);
    assert!(
        t.problems.iter().any(|s| s.contains("no enclosure")),
        "{:?}",
        t.problems
    );
}
