//! The Assembly (IEC 61439) window: opens from the Check command, draws
//! every tab on the starter example, keeps records in the project and
//! exports the sheet.

use novo_checks::assembly::store;
use novo_core::Value;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn open(d: &mut Drive) {
    d.app.wb.queued.push("check.assembly");
    d.frame();
    d.frame();
}

#[test]
fn opens_and_draws_every_tab() {
    let (_dir, mut d) = drive();
    assert!(d.app.wb.engineering.assembly_doc.is_none());
    open(&mut d);
    assert!(d.app.wb.engineering.assembly_doc.is_some());
    for tab in 0..4 {
        d.app.wb.engineering.assembly_doc.as_mut().unwrap().tab = tab;
        d.frame();
        d.frame();
    }
    // The same command closes it.
    d.app.wb.queued.push("check.assembly");
    d.frame();
    assert!(d.app.wb.engineering.assembly_doc.is_none());
}

#[test]
fn a_record_in_the_project_shows_in_the_design_tab_and_exports() {
    let (dir, mut d) = drive();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("record", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    "assembly.design.protection".into(),
                    Value::Text("test|A. Tester|2026-12-07|IP report 3|pass||".into()),
                );
                i.properties
                    .insert("assembly.maker".into(), Value::Text("KoperVonk".into()));
            })
        })
        .unwrap();
    assert!(store::read_design(d.doc().project(), "protection").is_some());
    open(&mut d);
    d.app.wb.engineering.assembly_doc.as_mut().unwrap().tab = 1;
    d.frame();
    let out = dir.path().join("assembly.pdf");
    let written = d.app.write_assembly_doc(&out, "0001").expect("exported");
    let bytes = std::fs::read(written).unwrap();
    assert!(bytes.starts_with(b"%PDF"), "not a PDF");
    assert!(bytes.len() > 1500);
}
