use novo_core::{DeviceTag, Document, Pin, Placement, Point, SymbolRole, Value};
use novo_sim::rest_state;

fn put(
    tx: &mut novo_core::Tx<'_>,
    page: novo_core::PageId,
    key: &str,
    poles: usize,
    role: SymbolRole,
) -> novo_core::SymbolId {
    let id = tx
        .place_symbol(
            page,
            key,
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
            role,
        )
        .unwrap();
    tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]; poles])
        .unwrap();
    id
}

#[test]
fn the_plant_at_rest_has_break_contacts_and_breakers_closed() {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let f1 = tx.add_device(DeviceTag::product("F1"), "")?;
            let f2 = tx.add_device(DeviceTag::product("F2"), "")?;
            let dev = |d| SymbolRole::Device {
                device: d,
                main: true,
            };
            let breaker = put(tx, page, "iec/protection/mcb_3p", 3, dev(f1));
            let off = put(tx, page, "iec/protection/mcb_3p", 3, dev(f2));
            tx.update::<novo_core::Device>(f2, |d| {
                d.properties
                    .insert("state".into(), Value::Text("off".into()));
            })?;
            let nc = put(
                tx,
                page,
                "iec/operators/pushbutton_nc",
                1,
                SymbolRole::Unassigned,
            );
            let no = put(
                tx,
                page,
                "iec/operators/pushbutton_no",
                1,
                SymbolRole::Unassigned,
            );
            Ok((breaker, off, nc, no))
        })
        .unwrap();
    let (breaker, off, nc, no) = ids;
    let rest = rest_state(doc.project());
    assert!((0..3).all(|g| rest.is_closed(breaker, g)));
    assert!((0..3).all(|g| !rest.is_closed(off, g)));
    assert!(rest.is_closed(nc, 0));
    assert!(!rest.is_closed(no, 0));
}

#[test]
fn a_breakers_auxiliary_contacts_follow_its_handle() {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let q1 = tx.add_device(DeviceTag::product("Q1"), "")?;
            let dev = |d| SymbolRole::Device {
                device: d,
                main: true,
            };
            let aux = |d| SymbolRole::Device {
                device: d,
                main: false,
            };
            let main = put(tx, page, "iec/protection/mcb_1p", 1, dev(q1));
            let no = put(tx, page, "iec/contacts/no", 1, aux(q1));
            let nc = put(tx, page, "iec/contacts/nc", 1, aux(q1));
            Ok((main, no, nc))
        })
        .unwrap();
    let (main, no, nc) = ids;
    let project = doc.project();

    // Handle on (the plant at rest): each contact is in its drawn state.
    let poles = rest_state(project);
    assert!(poles.is_closed(main, 0));
    assert!(
        !poles.is_closed(no, 0),
        "the normally open contact is open with the handle on"
    );
    assert!(
        poles.is_closed(nc, 0),
        "the normally closed contact is closed with the handle on"
    );

    // Handle switched off by hand: settling flips the auxiliary contacts.
    let mut manual = poles.clone();
    manual.set_all(project, main, false);
    let settled = novo_sim::settle(
        project,
        &project.netlist(),
        &manual,
        &Default::default(),
        &Default::default(),
    );
    assert!(!settled.poles.is_closed(main, 0));
    assert!(
        settled.poles.is_closed(no, 0),
        "the normally open contact closes with the handle off"
    );
    assert!(
        !settled.poles.is_closed(nc, 0),
        "the normally closed contact opens with the handle off"
    );
    assert!(settled.driven.contains(&no) && settled.driven.contains(&nc));
}

#[test]
fn an_overload_relays_signalling_contact_is_not_moved_by_a_handle() {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let f2 = tx.add_device(DeviceTag::product("F2"), "")?;
            let dev = || SymbolRole::Device {
                device: f2,
                main: true,
            };
            let main = put(tx, page, "iec/protection/overload_relay", 3, dev());
            let nc = put(tx, page, "iec/contacts/nc", 1, dev());
            Ok((main, nc))
        })
        .unwrap();
    let (main, nc) = ids;
    let poles = rest_state(doc.project());
    assert!(poles.is_closed(main, 0));
    assert!(poles.is_closed(nc, 0), "95-96 stays closed at rest");
}

/// B5-64: a breaker's auxiliary make contact 13-14 is closed while the breaker is on and opens when
/// it is switched off, as on a maker's auxiliary block; the unnumbered or 97-98 kind signals a trip.
#[test]
fn a_breakers_13_14_contact_is_closed_while_the_breaker_is_on() {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let q1 = tx.add_device(DeviceTag::product("Q1"), "")?;
            let dev = |d, main| SymbolRole::Device { device: d, main };
            let main = put(tx, page, "iec/protection/mcb_1p", 1, dev(q1, true));
            let no = put(tx, page, "iec/contacts/no", 1, dev(q1, false));
            tx.update::<novo_core::SymbolInstance>(no, |s| {
                s.pins[0].name = "13".into();
                s.pins[1].name = "14".into();
            })?;
            Ok((main, no))
        })
        .unwrap();
    let (main, no) = ids;
    let project = doc.project();
    let on = rest_state(project);
    assert!(on.is_closed(no, 0), "13-14 is closed with the breaker on");
    let mut manual = on.clone();
    manual.set_all(project, main, false);
    let off = novo_sim::settle(
        project,
        &project.netlist(),
        &manual,
        &Default::default(),
        &Default::default(),
    );
    assert!(
        !off.poles.is_closed(no, 0),
        "13-14 opens with the breaker off"
    );
}
