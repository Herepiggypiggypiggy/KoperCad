use novo_core::*;
use novo_revisions::{IndexRule, issue_revision, take_back};
use novo_storage::Session;

fn place(doc: &mut Document, page: PageId, tag: &str, x: f64) -> (DeviceId, SymbolId) {
    doc.transact("Place", |tx| {
        let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "Relay")?;
        let symbol = tx.place_symbol(
            page,
            "coil",
            Placement::at(Point::new(x, 0.0)),
            vec![Pin::new("A1", 0.0, 0.0)],
            SymbolRole::Device { device, main: true },
        )?;
        Ok((device, symbol))
    })
    .unwrap()
    .0
}

#[test]
fn one_change_goes_back_and_the_others_stay() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    let page = doc.transact("Page", |tx| tx.add_page("1")).unwrap().0;
    let (k1, coil) = place(&mut doc, page, "-K1", 0.0);
    let (k2, coil2) = place(&mut doc, page, "-K2", 40.0);
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    let a = issue_revision(
        &mut doc,
        &mut session,
        IndexRule::Letters,
        "2026-10-15",
        "KV",
        "First",
    )
    .unwrap()
    .revision;
    let issued = session.snapshot(a).unwrap().unwrap();
    doc.transact("Unlock", |tx| {
        tx.allow_locked_pages();
        tx.update::<Page>(page, |p| p.locked = None)
    })
    .unwrap();

    // Three changes: K1 moved, K2 removed, K3 added.
    doc.transact("Move", |tx| {
        tx.update::<SymbolInstance>(coil, |s| s.placement.origin.x = 8.0)
    })
    .unwrap();
    doc.transact("Remove", |tx| tx.remove(k2)).unwrap();
    let (k3, coil3) = place(&mut doc, page, "-K3", 80.0);

    // The removed device comes back with its symbol.
    take_back(&mut doc, &issued, k2.into()).unwrap();
    assert!(doc.project().device(k2).is_some());
    assert!(doc.project().symbol(coil2).is_some());
    assert_eq!(doc.project().symbol(coil).unwrap().placement.origin.x, 8.0);
    assert!(doc.project().device(k3).is_some());

    // The added device goes with its symbol.
    take_back(&mut doc, &issued, k3.into()).unwrap();
    assert!(doc.project().device(k3).is_none());
    assert!(doc.project().symbol(coil3).is_none());

    // The move alone.
    take_back(&mut doc, &issued, coil.into()).unwrap();
    assert_eq!(doc.project().symbol(coil).unwrap().placement.origin.x, 0.0);
    assert!(doc.project().device(k1).is_some());

    // It is one undo step.
    doc.undo().unwrap();
    assert_eq!(doc.project().symbol(coil).unwrap().placement.origin.x, 8.0);
}

#[test]
fn a_locked_page_stays_as_issued_or_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    let page = doc.transact("Page", |tx| tx.add_page("1")).unwrap().0;
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    let a = issue_revision(
        &mut doc,
        &mut session,
        IndexRule::Letters,
        "2026-10-15",
        "KV",
        "Empty",
    )
    .unwrap()
    .revision;
    let issued = session.snapshot(a).unwrap().unwrap();
    let (_, symbol) = {
        doc.transact("Unlock", |tx| {
            tx.allow_locked_pages();
            tx.update::<Page>(page, |p| p.locked = None)
        })
        .unwrap();
        let placed = place(&mut doc, page, "-K1", 0.0);
        doc.transact("Lock", |tx| {
            tx.update::<Page>(page, |p| p.locked = Some("A".into()))
        })
        .unwrap();
        placed
    };
    assert!(take_back(&mut doc, &issued, symbol.into()).is_err());
    assert!(doc.project().symbol(symbol).is_some());
}

#[test]
fn a_removed_page_comes_back_with_what_was_drawn_on_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    doc.transact("Page", |tx| tx.add_page("1")).unwrap();
    let page = doc.transact("Page", |tx| tx.add_page("2")).unwrap().0;
    let (k1, coil) = place(&mut doc, page, "-K1", 0.0);
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    let a = issue_revision(
        &mut doc,
        &mut session,
        IndexRule::Letters,
        "2026-10-15",
        "KV",
        "First",
    )
    .unwrap()
    .revision;
    let issued = session.snapshot(a).unwrap().unwrap();
    doc.transact("Remove the page", |tx| {
        tx.allow_locked_pages();
        tx.remove(coil)?;
        tx.remove(k1)?;
        tx.remove(page)
    })
    .unwrap();

    take_back(&mut doc, &issued, page.into()).unwrap();
    assert!(doc.project().page(page).is_some());
    assert!(doc.project().symbol(coil).is_some());
    assert!(doc.project().device(k1).is_some());
}

#[test]
fn a_removed_page_does_not_pull_back_what_was_moved_off_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    let first = doc.transact("Page", |tx| tx.add_page("1")).unwrap().0;
    let page = doc.transact("Page", |tx| tx.add_page("2")).unwrap().0;
    let (_, moved) = place(&mut doc, page, "-K1", 0.0);
    let (_, gone) = place(&mut doc, page, "-K2", 40.0);
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    let a = issue_revision(
        &mut doc,
        &mut session,
        IndexRule::Letters,
        "2026-10-15",
        "KV",
        "First",
    )
    .unwrap()
    .revision;
    let issued = session.snapshot(a).unwrap().unwrap();
    // K1 is moved to page 1, which is then locked; page 2 is removed with K2.
    doc.transact("Move and remove", |tx| {
        tx.allow_locked_pages();
        tx.update::<SymbolInstance>(moved, |s| s.page = first)?;
        tx.remove(gone)?;
        tx.remove(page)?;
        tx.update::<Page>(first, |p| p.locked = Some("B".into()))
    })
    .unwrap();

    take_back(&mut doc, &issued, page.into()).unwrap();
    assert!(doc.project().page(page).is_some());
    assert!(doc.project().symbol(gone).is_some());
    assert_eq!(doc.project().symbol(moved).unwrap().page, first);
}

#[test]
fn taking_a_page_name_back_leaves_the_page_unlocked() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    let page = doc.transact("Page", |tx| tx.add_page("1")).unwrap().0;
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    let a = issue_revision(
        &mut doc,
        &mut session,
        IndexRule::Letters,
        "2026-10-15",
        "KV",
        "First",
    )
    .unwrap()
    .revision;
    let issued = session.snapshot(a).unwrap().unwrap();
    doc.transact("Rename", |tx| {
        tx.allow_locked_pages();
        tx.update::<Page>(page, |p| {
            p.locked = None;
            p.frozen = None;
            p.name = "2".to_owned();
        })
    })
    .unwrap();
    take_back(&mut doc, &issued, page.into()).unwrap();
    let now = doc.project().page(page).unwrap();
    assert_eq!(now.name, "1");
    assert_eq!((now.locked.as_ref(), now.frozen.is_none()), (None, true));
}
