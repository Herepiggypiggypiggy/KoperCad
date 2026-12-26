use std::collections::BTreeSet;

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx,
};
use novo_sim::order::{Change, switching_order};
use novo_sim::{Clock, Faults, PoleState, settle};

fn put(tx: &mut Tx<'_>, page: novo_core::PageId, key: &str, y: f64, role: SymbolRole) -> SymbolId {
    let id = tx
        .place_symbol(
            page,
            key,
            Placement::at(Point::new(0.0, y)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
            role,
        )
        .unwrap();
    if key.contains("contact") {
        tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])
            .unwrap();
    }
    id
}

/// L1 -> start -> coil K1 -> N, and L1 -> K1 contact -> coil K2 -> N.
#[test]
fn a_button_pulls_in_a_relay_whose_contact_then_pulls_in_the_next() {
    let mut doc = Document::default();
    let ((start, k1, contact, k2), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let n = tx.add_potential("N", PotentialKind::Neutral)?;
            let d1 = tx.add_device(DeviceTag::product("K1"), "")?;
            let d2 = tx.add_device(DeviceTag::product("K2"), "")?;
            let s = tx.add_device(DeviceTag::product("S1"), "")?;
            let dev = |device, main| SymbolRole::Device { device, main };
            let feed = |potential| SymbolRole::PotentialFeed { potential };
            let f1 = put(tx, page, "t/feed", 0.0, feed(l1));
            let fnn = put(tx, page, "t/feed", 10.0, feed(n));
            let start = put(tx, page, "t/contact/no", 20.0, dev(s, true));
            let k1 = put(tx, page, "t/coil/relay", 30.0, dev(d1, true));
            let contact = put(tx, page, "t/contact/no", 40.0, dev(d1, false));
            let k2 = put(tx, page, "t/coil/relay", 50.0, dev(d2, true));
            tx.connect(Endpoint::pin(f1, 1), Endpoint::pin(start, 0))?;
            tx.connect(Endpoint::pin(start, 1), Endpoint::pin(k1, 0))?;
            tx.connect(Endpoint::pin(f1, 1), Endpoint::pin(contact, 0))?;
            tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(k2, 0))?;
            tx.connect(Endpoint::pin(k1, 1), Endpoint::pin(fnn, 1))?;
            tx.connect(Endpoint::pin(k2, 1), Endpoint::pin(fnn, 1))?;
            Ok((start, k1, contact, k2))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let rest = PoleState::all_open();
    let none = BTreeSet::new();
    let before = settle(project, &netlist, &rest, &none, &none);
    let mut pressed = rest.clone();
    pressed.set_all(project, start, true);
    let steps = switching_order(
        project,
        &netlist,
        &before.poles,
        &before.energized,
        &pressed,
        &none,
        &mut Clock::default(),
        &Faults::default(),
    );
    let seen: Vec<_> = steps
        .iter()
        .map(|s| (s.round, s.symbol, s.change))
        .collect();
    assert_eq!(
        seen,
        [
            (1, start, Change::Closes),
            (2, k1, Change::PullsIn),
            (3, contact, Change::Closes),
            (4, k2, Change::PullsIn),
        ]
    );
}
