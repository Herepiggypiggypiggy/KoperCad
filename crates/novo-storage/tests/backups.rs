use std::time::{Duration, UNIX_EPOCH};

use novo_core::Document;
use novo_storage::{ProjectFile, Session, backup_dir, list_backups};

#[test]
fn a_save_is_kept_spaced_and_trimmed() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("Pump station.novo");
    let mut doc = Document::default();
    doc.transact("Page", |tx| tx.add_page("1")).unwrap();
    let mut session = Session::create(&project, doc.project()).unwrap();
    let folder = backup_dir(&dir.path().join("backups"), &project);
    assert!(list_backups(&folder).is_empty());

    let at = |s: u64| UNIX_EPOCH + Duration::from_secs(1_000_000 + s);
    let first = session.back_up(&folder, at(0)).unwrap().expect("kept");
    assert_eq!(
        ProjectFile::read(&first).unwrap().to_json(),
        doc.project().to_json()
    );
    assert!(
        session.back_up(&folder, at(60)).unwrap().is_none(),
        "too soon"
    );

    let (_, changes) = doc.transact("Page", |tx| tx.add_page("2")).unwrap();
    session.record(&changes);
    session.save(doc.project()).unwrap();
    for i in 1..=40 {
        session
            .back_up(&folder, at(i * 300))
            .unwrap()
            .expect("kept");
    }
    let kept = list_backups(&folder);
    assert_eq!(kept.len(), novo_storage::KEEP_BACKUPS);
    assert_eq!(kept[0].made, 1_000_000 + 40 * 300, "newest first");
    assert_eq!(
        ProjectFile::read(&kept[0].path).unwrap().to_json(),
        doc.project().to_json()
    );
}

#[test]
fn two_projects_of_one_name_keep_their_own() {
    let base = std::path::Path::new("base");
    assert_ne!(
        backup_dir(base, std::path::Path::new("a/P.novo")),
        backup_dir(base, std::path::Path::new("b/P.novo"))
    );
}
