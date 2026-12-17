//! A wire from a device on the door of one section to a device on the plate of another section of
//! the same line-up is routed: the leg on the door goes through the wiring opening, the plate leg
//! to the side-wall passage, and the transit and the other plate leg are as for any wire between
//! sections. It used to be listed as unrouted (the door lamps of the process site).

use novo_core::{
    CabinetPlacement, DeviceTag, MountingPlate, PinRef, Placement, Point as CorePoint, Project,
    StructureId, SymbolRole, Value,
};
use novo_layout::enclosure::{Door, Enclosure, Hinge};
use novo_layout::model::set_enclosure;
use novo_routing::lineup::set_place;
use novo_routing::model::{Connection, route_connections};
use novo_routing::Rules;

fn pin(tx: &mut novo_core::Tx<'_>, page: novo_core::PageId, device: novo_core::DeviceId) -> PinRef {
    let symbol = tx
        .place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(CorePoint::new(0.0, 0.0)),
            vec![novo_core::Pin::new("1", 0.0, 0.0)],
            SymbolRole::Device { device, main: true },
        )
        .unwrap();
    PinRef::new(symbol, 0)
}

/// Sections +CAB1 (lamp H1 on the door, a gland opening) and +CAB2 (coil K1 and K2 on the plate)
/// in the row "R"; pins: H1, K1, K2.
fn lineup(opening: bool) -> (Project, [StructureId; 2], Vec<PinRef>) {
    let mut p = Project::new("t");
    let (out, _) = p
        .transact("setup", |tx| {
            let mut secs = Vec::new();
            for (i, tag) in ["+CAB1", "+CAB2"].into_iter().enumerate() {
                let cab = tx.add_structure(DeviceTag::parse(tag).unwrap(), "", true)?;
                tx.set_plate(
                    cab,
                    Some(MountingPlate {
                        width: 400.0,
                        height: 400.0,
                        margin: 10.0,
                    }),
                )?;
                set_enclosure(
                    tx,
                    cab,
                    &Enclosure {
                        width: 450.0,
                        height: 450.0,
                        depth: 200.0,
                        plate_setback: 20.0,
                        door: Some(Door {
                            hinge: Hinge::Left,
                            ..Door::default()
                        }),
                        front_clearance: None,
                        hinge_side_clearance: None,
                    },
                )?;
                set_place(tx, cab, Some(("R", i as i64 + 1)), None)?;
                if opening && i == 0 {
                    tx.set_property(
                        cab,
                        "opening.gland",
                        Some(Value::Text("plate round 25 150 300 to door 200 150".into())),
                    )?;
                }
                secs.push(cab);
            }
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            let page = tx.add_page("1")?;
            let mut pins = Vec::new();
            for (tag, cab, x, y, door) in [
                ("=A1+CAB1-H1", secs[0], 100.0, 100.0, true),
                ("=A1+CAB2-K1", secs[1], 50.0, 50.0, false),
                ("=A1+CAB2-K2", secs[1], 150.0, 50.0, false),
            ] {
                let d = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(d, part)?;
                tx.place_device(d, cab, CorePoint::new(x, y), false, None)?;
                if door {
                    let id = tx
                        .project()
                        .all::<CabinetPlacement>()
                        .find(|c| c.device == d)
                        .unwrap()
                        .id;
                    tx.set_property(id, "surface", Some(Value::Text("door".into())))?;
                }
                pins.push(pin(tx, page, d));
            }
            Ok(([secs[0], secs[1]], pins))
        })
        .unwrap();
    (p, out.0, out.1)
}

fn conn(id: u64, a: PinRef, b: PinRef) -> Connection {
    Connection {
        id,
        from: a,
        to: b,
        diameter_mm: Some(3.0),
    }
}

#[test]
fn a_door_lamp_wired_to_the_next_section_is_routed() {
    let (p, [s1, s2], pins) = lineup(true);
    let r = route_connections(&p, &[conn(7, pins[0], pins[1])], &Rules::default());
    assert!(r.unrouted.is_empty(), "unrouted: {:?}", r.unrouted);
    assert!(r.cross_routes.contains_key(&(7, s1)));
    assert!(r.cross_routes.contains_key(&(7, s2)));
    let leg = &r.surface_legs[&7];
    assert_eq!(leg.surface, "door");
    assert_eq!(leg.opening.as_deref(), Some("gland"));
    // The door leg is inside the length of the section's plate leg, so the whole length counts it.
    let whole = r.whole_length(7).unwrap();
    let t = &r.transits[&7];
    let legs = r.cross_routes[&(7, s1)].length_mm + r.cross_routes[&(7, s2)].length_mm;
    assert!((whole - (legs + t.length_mm)).abs() < 1e-6);
    assert!(r.cross_routes[&(7, s1)].length_mm >= leg.length_mm);
}

#[test]
fn the_door_leg_is_part_of_the_plate_leg_of_its_section() {
    let (p, [s1, _], pins) = lineup(true);
    let with_door = route_connections(&p, &[conn(7, pins[0], pins[1])], &Rules::default());
    let leg = with_door.surface_legs[&7].length_mm;
    assert!(leg > 0.0);
    // The leg of the door section ends at the opening, so the stored length grew by the door leg.
    assert!(with_door.cross_routes[&(7, s1)].length_mm > leg);
}

#[test]
fn without_an_opening_the_wire_stays_unrouted_and_says_so() {
    let (p, _, pins) = lineup(false);
    let r = route_connections(&p, &[conn(7, pins[0], pins[1])], &Rules::default());
    assert_eq!(r.unrouted, vec![7]);
    assert!(r.surface_legs.is_empty());
    assert!(r.cross_routes.is_empty() && r.transits.is_empty());
}

#[test]
fn plate_wires_between_the_sections_are_unchanged() {
    let (p, _, pins) = lineup(true);
    let r = route_connections(&p, &[conn(9, pins[1], pins[2])], &Rules::default());
    assert!(r.unrouted.is_empty());
    // K1 and K2 are in the same section: an ordinary route.
    assert!(r.routes.contains_key(&9));
    assert!(r.surface_legs.is_empty());
}
