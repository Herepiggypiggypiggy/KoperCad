//! Cable entries and a project (E4): the cables that leave an enclosure, their outside
//! diameter, and writing, moving and removing entries and assignments as undoable edits.

use novo_core::{
    CableCore, DeviceId, DeviceTag, Document, MountingPlate, Pin, PinRef, Placement,
    Point as CorePoint, StructureId, SymbolRole, Value,
};
use novo_layout::entries::{self, Class, Entry, Side, Size, Source, gland};
use novo_layout::entry_project as ep;

fn needs(p: &novo_core::Project, cab: StructureId) -> Vec<entries::CableNeed> {
    ep::leaving(p, cab)
        .into_iter()
        .filter_map(|(id, (x, y))| {
            novo_routing::entry::cable_need(p, id, novo_routing::Point::new(x, y))
        })
        .collect()
}

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn pin(tx: &mut novo_core::Tx<'_>, page: novo_core::PageId, device: DeviceId) -> PinRef {
    let symbol = tx
        .place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(CorePoint::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Device { device, main: true },
        )
        .unwrap();
    PinRef::new(symbol, 0)
}

/// +CAB1 with K1 on its plate, a motor -M1 in the field, a 4G1.5 cable -W1 between them and a
/// shielded 2x0.75 sensor cable -W2.
fn doc() -> (Document, StructureId) {
    let mut doc = Document::default();
    let (cab, _) = doc
        .transact("setup", |tx| {
            let cab = tx.add_structure(tag("+CAB1"), "", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                }),
            )?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            let page = tx.add_page("1")?;
            let mut pins = Vec::new();
            for (t, placed) in [
                ("=A1+CAB1-K1", true),
                ("=A1+FLD-M1", false),
                ("=A1+FLD-B1", false),
            ] {
                let d = tx.add_device(tag(t), "")?;
                tx.assign_part(d, part)?;
                if placed {
                    tx.place_device(d, cab, CorePoint::new(100.0, 100.0), false, None)?;
                }
                pins.push(pin(tx, page, d));
            }
            let w1 = tx.connect(pins[0], pins[1])?;
            let w2 = tx.connect(pins[0], pins[2])?;
            let mut cores: Vec<CableCore> = (1..=4)
                .map(|i| {
                    let mut c = CableCore::new(i.to_string());
                    c.cross_section_mm2 = Some(1.5);
                    c
                })
                .collect();
            cores[0].wire = Some(w1);
            tx.add_cable(tag("=A1-W1"), cores)?;
            let mut cores: Vec<CableCore> = (1..=2)
                .map(|i| {
                    let mut c = CableCore::new(i.to_string());
                    c.cross_section_mm2 = Some(0.75);
                    c
                })
                .collect();
            cores[0].wire = Some(w2);
            let mut shield = CableCore::new("SH");
            shield.shield = true;
            cores.push(shield);
            tx.add_cable(tag("=A1-W2"), cores)?;
            Ok(cab)
        })
        .unwrap();
    (doc, cab)
}

fn entry(name: &str, x: f64, size: &str, shield: bool) -> Entry {
    Entry {
        name: name.into(),
        side: Side::Bottom,
        x,
        y: 800.0,
        size: Size::Gland(gland(size).unwrap()),
        plate: None,
        depth_mm: None,
        part: None,
        shield,
        cables: vec![],
    }
}

#[test]
fn cables_that_leave_are_found_with_estimated_diameter_and_class() {
    let (doc, cab) = doc();
    let needs = needs(doc.project(), cab);
    assert_eq!(needs.len(), 2, "{needs:?}");
    let w1 = needs.iter().find(|n| n.tag.contains("W1")).unwrap();
    assert!(w1.od_estimated && !w1.shielded);
    assert_eq!(w1.class, Class::Power, "1.5 mm2 is above the signal limit");
    let od = w1.od_mm.unwrap();
    assert!(
        (6.0..14.0).contains(&od),
        "4G1.5 is about 8 to 12 mm, got {od}"
    );
    assert_eq!(w1.near, (122.5, 145.0), "centre of K1 on the plate");
    let w2 = needs.iter().find(|n| n.tag.contains("W2")).unwrap();
    assert!(w2.shielded);
    assert!(w2.od_mm.unwrap() < od);
}

#[test]
fn a_cable_with_a_part_diameter_is_exact() {
    let (mut doc, cab) = doc();
    doc.transact("part", |tx| {
        let part = tx.add_part("LAPP", "OLFLEX")?;
        tx.set_property(part, "outer_diameter_mm", Some(Value::Float(13.4)))?;
        let id = tx
            .project()
            .cables()
            .find(|c| c.tag.to_string().contains("W1"))
            .unwrap()
            .id;
        tx.update::<novo_core::Cable>(id, |c| c.part = Some(part))
    })
    .unwrap();
    let w1 = needs(doc.project(), cab)
        .into_iter()
        .find(|n| n.tag.contains("W1"))
        .unwrap();
    assert_eq!((w1.od_mm, w1.od_estimated), (Some(13.4), false));
}

#[test]
fn entries_are_edited_as_undoable_steps_and_read_back() {
    let (mut doc, cab) = doc();
    doc.transact("add", |tx| {
        ep::set_entry(tx, cab, &entry("e1", 150.0, "M20", false))
    })
    .unwrap();
    doc.transact("add", |tx| {
        ep::set_entry(tx, cab, &entry("e2", 450.0, "M12", true))
    })
    .unwrap();
    let (list, problems) = ep::read(doc.project(), cab);
    assert!(problems.is_empty());
    assert_eq!(
        list.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        ["e1", "e2"]
    );
    assert_eq!(ep::next_name(&list), "e3");
    doc.undo().unwrap();
    assert_eq!(ep::read(doc.project(), cab).0.len(), 1);
    doc.redo().unwrap();
    doc.transact("remove", |tx| ep::remove_entry(tx, cab, "e1"))
        .unwrap();
    assert_eq!(ep::read(doc.project(), cab).0.len(), 1);
    assert!(
        doc.transact("remove", |tx| ep::remove_entry(tx, cab, "nope"))
            .is_err()
    );
}

#[test]
fn a_bad_entry_is_refused_not_stored() {
    let (mut doc, cab) = doc();
    let mut off = entry("e1", 900.0, "M25", false);
    assert!(
        doc.transact("x", |tx| ep::set_entry(tx, cab, &off))
            .is_err(),
        "off the plate"
    );
    off.x = 100.0;
    off.name = "bad name".into();
    assert!(
        doc.transact("x", |tx| ep::set_entry(tx, cab, &off))
            .is_err(),
        "name with a space"
    );
    off.name = "wall".into();
    assert!(
        doc.transact("x", |tx| ep::set_entry(tx, cab, &off))
            .is_err(),
        "a single-entry key"
    );
    assert!(ep::read(doc.project(), cab).0.is_empty());
}

#[test]
fn the_proposal_is_written_only_on_assign_and_moving_a_cable_takes_it_out_of_the_old_entry() {
    let (mut doc, cab) = doc();
    doc.transact("add", |tx| {
        ep::set_entry(tx, cab, &entry("e1", 150.0, "M20", false))?;
        ep::set_entry(tx, cab, &entry("e2", 450.0, "M12", true))
    })
    .unwrap();
    let (list, _) = ep::read(doc.project(), cab);
    let needs = needs(doc.project(), cab);
    let a = entries::assign(&list, &needs);
    assert_eq!(a.assigned.len(), 2);
    assert!(a.assigned.iter().all(|x| x.source == Source::Proposed));
    assert!(
        ep::read(doc.project(), cab)
            .0
            .iter()
            .all(|e| e.cables.is_empty()),
        "nothing written yet"
    );
    let written = doc
        .transact("assign", |tx| ep::write_assignment(tx, cab, &a))
        .unwrap()
        .0;
    assert_eq!(written, 2);
    let (list, _) = ep::read(doc.project(), cab);
    let a = entries::assign(&list, &needs);
    assert!(a.assigned.iter().all(|x| x.source == Source::Explicit));
    let w1 = a
        .assigned
        .iter()
        .find(|x| x.cable.contains("W1"))
        .unwrap()
        .clone();
    let other = if w1.entry == "e1" { "e2" } else { "e1" };
    doc.transact("move", |tx| ep::move_cable(tx, cab, &w1.cable, Some(other)))
        .unwrap();
    let (list, _) = ep::read(doc.project(), cab);
    let holders: Vec<_> = list
        .iter()
        .filter(|e| e.cables.contains(&w1.cable))
        .collect();
    assert_eq!(holders.len(), 1);
    assert_eq!(holders[0].name, other);
    doc.transact("free", |tx| ep::move_cable(tx, cab, &w1.cable, None))
        .unwrap();
    assert!(
        ep::read(doc.project(), cab)
            .0
            .iter()
            .all(|e| !e.cables.contains(&w1.cable))
    );
}

#[test]
fn propose_entries_makes_one_gland_per_cable_with_an_emc_gland_for_the_shielded_one() {
    let (doc, cab) = doc();
    let list = ep::propose_entries(doc.project(), cab, &needs(doc.project(), cab));
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|e| e.side == Side::Bottom && e.y == 800.0));
    let shielded = list.iter().find(|e| e.cables[0].contains("W2")).unwrap();
    assert!(shielded.shield);
    let plain = list.iter().find(|e| e.cables[0].contains("W1")).unwrap();
    assert!(!plain.shield);
    let a = entries::assign(&list, &needs(doc.project(), cab));
    assert!(a.problems.is_empty(), "{:?}", a.problems);
}

/// With no entry on the bottom wall the glands keep the even spread (40 mm from the corners).
#[test]
fn propose_entries_on_a_wall_without_entries_keeps_the_even_spread() {
    let (doc, cab) = doc();
    let list = ep::propose_entries(doc.project(), cab, &needs(doc.project(), cab));
    let plate = doc
        .project()
        .get::<novo_core::Structure>(cab)
        .unwrap()
        .plate
        .unwrap();
    let mut xs: Vec<f64> = list.iter().map(|e| e.x).collect();
    xs.sort_by(f64::total_cmp);
    assert_eq!(xs, vec![40.0, (plate.width - 40.0).round()]);
}
