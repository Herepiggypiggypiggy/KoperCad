//! The Backups window.

use super::{copy_name, when};

#[test]
fn a_time_reads_as_date_and_clock() {
    assert_eq!(when(0), "1970-01-01 00:00");
    assert_eq!(when(86_400 + 3600 * 13 + 60 * 5), "1970-01-02 13:05");
}

#[test]
fn a_copy_never_takes_the_name_of_a_file_that_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir
        .path()
        .join(format!("Pump.{}", novo_storage::PROJECT_EXTENSION));
    let first = copy_name(&project, 0);
    assert_eq!(
        first.file_name().unwrap().to_string_lossy(),
        format!(
            "Pump (backup 1970-01-01 0000).{}",
            novo_storage::PROJECT_EXTENSION
        )
    );
    std::fs::write(&first, b"x").unwrap();
    assert_ne!(copy_name(&project, 0), first);
}

#[test]
fn a_recovered_copy_knows_the_file_it_came_from() {
    let dir = std::path::Path::new("d");
    for name in ["Pump.recovered.kopercad", "Pump.recovered-2.kopercad"] {
        assert_eq!(
            super::original_of(&dir.join(name)),
            Some(dir.join("Pump.kopercad"))
        );
    }
    assert_eq!(super::original_of(&dir.join("Pump.kopercad")), None);
    assert_eq!(
        super::original_of(&dir.join("x.recovered data.kopercad")),
        None
    );
}
