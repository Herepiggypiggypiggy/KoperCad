//! The EMC plate lesson's sample project is the shields fixture of the EMC
//! lane (`qa/fixtures/emc-cabinet-shields.novo`): a galvanised plate, a drive
//! and two shielded cables that carry all three shield-end states.

use novo_core::{Document, Point, WireId};

use super::common::{assert_lint, check_file};

#[test]
fn emc_on_the_plate_files_are_current() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/emc-cabinet-shields.novo");
    let project = novo_storage::ProjectFile::read(path).expect("the shields fixture opens");
    // The fixture draws the analog wire along the drive's motor wire (both on one line, one over
    // the other). The lesson's copy takes it round, so no two wires share a stretch.
    let mut doc = Document::new(project);
    doc.transact("lesson copy", |tx| {
        tx.update::<novo_core::Wire>(WireId(17), |w| {
            w.route = vec![Point::new(100.0, 4.0), Point::new(640.0, 4.0)];
        })
    })
    .expect("the analog wire exists");
    let project = doc.project().clone();
    check_file("emc-on-the-plate", "project.json", &project);
    check_file("emc-fix-it", "project.json", &project);
    assert_lint(&[("emc-on-the-plate", &project), ("emc-fix-it", &project)]);
}
