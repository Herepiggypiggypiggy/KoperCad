use novo_core::*;
use novo_revisions::{Counts, IndexRule, history, issue_revision_noted};
use novo_storage::Session;

fn issue(doc: &mut Document, session: &mut Session, author: &str, what: &str, why: &str) {
    issue_revision_noted(
        doc,
        session,
        IndexRule::Letters.next(doc.project()).unwrap(),
        "2026-10-15",
        author,
        what,
        why,
    )
    .unwrap();
}

#[test]
fn the_history_says_who_when_why_and_how_much_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    let read = |s: &Session, doc: &Document| history(doc.project(), |id| s.snapshot(id));

    let empty = read(&session, &doc);
    assert!(empty.entries.is_empty());
    assert_eq!(empty.pending, None);

    doc.transact("Draw", |tx| tx.add_page("1")).unwrap();
    issue(&mut doc, &mut session, "KV", "First", "Order placed");
    let page = doc
        .transact("Second page", |tx| tx.add_page("2"))
        .unwrap()
        .0;
    issue(&mut doc, &mut session, "AB", "Page 2", "");

    let h = read(&session, &doc);
    let [b, a] = h.entries.as_slice() else {
        panic!("two revisions, newest first: {:?}", h.entries);
    };
    assert_eq!((a.index.as_str(), b.index.as_str()), ("A", "B"));
    assert_eq!(
        (a.author.as_str(), a.description.as_str(), a.note.as_str()),
        ("KV", "First", "Order placed")
    );
    assert_eq!((a.previous, a.changes), (None, None));
    assert_eq!(b.previous, Some(a.id));
    assert_eq!(
        b.changes,
        Some(Counts {
            added: 1,
            ..Counts::default()
        })
    );
    assert!(a.stored && b.stored);
    assert!(h.pending.unwrap().is_none(), "nothing changed since B");

    doc.transact("Remove", |tx| tx.remove(page)).unwrap();
    assert_eq!(
        read(&session, &doc).pending,
        Some(Counts {
            removed: 1,
            ..Counts::default()
        })
    );
}

#[test]
fn a_changed_project_name_is_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = Document::default();
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    issue(&mut doc, &mut session, "KV", "First", "");
    doc.transact("Rename", |tx| tx.set_info(|i| i.name = "Pump".to_owned()))
        .unwrap();
    let h = history(doc.project(), |id| session.snapshot(id));
    assert_eq!(
        h.pending,
        Some(Counts {
            changed: 1,
            ..Counts::default()
        })
    );
}
