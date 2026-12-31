use std::time::{Duration, UNIX_EPOCH};

use novo_core::{AnyId, Command, Document};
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

/// Every row of every table, so two files can be held against each other whole.
fn everything_in(path: &std::path::Path) -> Vec<String> {
    let db = rusqlite::Connection::open(path).unwrap();
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut out = Vec::new();
    for table in tables {
        let mut read = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let columns = read.column_count();
        let mut rows: Vec<String> = read
            .query_map([], |r| {
                (0..columns)
                    .map(|i| Ok(format!("{:?}", r.get::<_, rusqlite::types::Value>(i)?)))
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap()
            .map(|row| format!("{table}: {}", row.unwrap().join(" | ")))
            .collect();
        rows.sort();
        out.append(&mut rows);
    }
    out
}

/// A saved project with an issued revision, its kept copy and a sidecar.
fn saved_project(path: &std::path::Path) -> (Document, Session) {
    let mut doc = Document::default();
    doc.transact("Page", |tx| tx.add_page("1")).unwrap();
    let mut session = Session::create(path, doc.project()).unwrap();
    let outcome = doc
        .execute(Command::IssueRevision {
            index: "A".into(),
            date: "2026-10-15".into(),
            author: "AB".into(),
            description: "First".into(),
            note: String::new(),
        })
        .unwrap();
    let [AnyId::Revision(revision)] = outcome.created[..] else {
        panic!("{:?}", outcome.created)
    };
    session.record(&outcome.changes);
    session.put_snapshot(revision, doc.project()).unwrap();
    session.put_sidecar("notes", "{\"a\":1}").unwrap();
    session.save(doc.project()).unwrap();
    (doc, session)
}

#[test]
fn a_restored_backup_is_the_project_row_for_row() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("Plant.novo");
    let (_, mut session) = saved_project(&project);
    let folder = backup_dir(&dir.path().join("backups"), &project);
    let kept = session
        .back_up(&folder, UNIX_EPOCH + Duration::from_secs(1_000_000))
        .unwrap()
        .expect("kept");
    let restored = dir.path().join("Plant restored.novo");
    novo_storage::copy_whole(&kept, &restored).unwrap();
    session.close().unwrap();

    let original = everything_in(&project);
    assert!(original.iter().any(|row| row.contains("notes")), "sidecar");
    assert_eq!(everything_in(&restored), original);
    let copy = Session::open(&restored).unwrap();
    assert_eq!(
        copy.project.to_json(),
        ProjectFile::read(&project).unwrap().to_json()
    );
}

#[test]
fn a_backup_that_cannot_be_written_leaves_the_project_and_the_older_backups_alone() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("Plant.novo");
    let (_, mut session) = saved_project(&project);
    let before = std::fs::read(&project).unwrap();
    let folder = backup_dir(&dir.path().join("backups"), &project);
    let at = |s: u64| UNIX_EPOCH + Duration::from_secs(1_000_000 + s);
    let good = session.back_up(&folder, at(0)).unwrap().expect("kept");

    // The write itself fails: something sits where the unfinished file would go.
    let blocked = folder.join(format!("1000300.{}.part", novo_storage::PROJECT_EXTENSION));
    std::fs::create_dir(&blocked).unwrap();
    assert!(session.back_up(&folder, at(300)).is_err());
    let kept = list_backups(&folder);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].path, good);

    // The folder cannot be made at all.
    let file = dir.path().join("not a folder");
    std::fs::write(&file, b"x").unwrap();
    assert!(session.back_up(&file.join("sub"), at(600)).is_err());

    // Restoring over nothing that works leaves no half file.
    let target = dir.path().join("half.novo");
    assert!(novo_storage::copy_whole(&dir.path().join("gone.novo"), &target).is_err());
    assert!(!target.exists());

    assert_eq!(std::fs::read(&project).unwrap(), before);
}

#[test]
fn a_backup_from_the_future_does_not_stop_new_ones_and_older_days_are_kept() {
    let at = |s: u64| UNIX_EPOCH + Duration::from_secs(s);
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("backups");
    let mut session = Session::create(
        dir.path().join("p.novo"),
        novo_core::Document::default().project(),
    )
    .unwrap();
    let day = 86_400;
    // A clock that was once far ahead.
    session
        .back_up(&folder, UNIX_EPOCH + Duration::from_secs(900 * day))
        .unwrap();
    assert!(session.back_up(&folder, at(100 * day)).unwrap().is_some());
    // Three earlier days, then a long afternoon of saving: each day keeps one.
    for d in [101, 102, 103] {
        session
            .back_up(&folder, at(d * day))
            .unwrap()
            .expect("kept");
    }
    for i in 0..40 {
        session
            .back_up(&folder, at(104 * day + i * 300))
            .unwrap()
            .expect("kept");
    }
    let kept = novo_storage::list_backups(&folder);
    // The newest 30, one for each of four earlier days, and the future one, which is left alone.
    assert_eq!(kept.len(), novo_storage::KEEP_BACKUPS + 5);
}

#[test]
fn backups_from_the_future_do_not_push_out_the_real_ones_or_stop_the_spacing() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("backups");
    let mut session = Session::create(
        dir.path().join("p.novo"),
        novo_core::Document::default().project(),
    )
    .unwrap();
    let at = |s: u64| UNIX_EPOCH + Duration::from_secs(s);
    let day = 86_400;
    for i in 0..35 {
        session
            .back_up(&folder, at(900 * day + i * 300))
            .unwrap()
            .expect("kept");
    }
    let first = session
        .back_up(&folder, at(100 * day))
        .unwrap()
        .expect("kept");
    assert!(
        session
            .back_up(&folder, at(100 * day + 60))
            .unwrap()
            .is_none()
    );
    session
        .back_up(&folder, at(100 * day + 300))
        .unwrap()
        .expect("kept");
    assert!(
        first.exists(),
        "a real backup is not pushed out by the future ones"
    );
}
