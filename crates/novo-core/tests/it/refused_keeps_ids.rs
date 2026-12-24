//! A refused transaction rolls back the id counter too, so replaying the
//! accepted steps on an identical project hands out the same ids.

use novo_core::{ModelError, Project};

#[test]
fn a_refused_transaction_does_not_use_up_ids() {
    let mut project = Project::default();
    let first_free = project.next_id();
    let refused = project.transact("Refused", |tx| {
        tx.add_page("1")?;
        Err::<(), _>(ModelError::Refused {
            what: "test".into(),
            reason: "no".into(),
        })
    });
    assert!(refused.is_err());
    assert_eq!(project.next_id(), first_free);

    let mut replay = Project::default();
    let (a, _) = project.transact("A", |tx| tx.add_page("1")).unwrap();
    let (b, _) = replay.transact("A", |tx| tx.add_page("1")).unwrap();
    assert_eq!(a, b);
}
