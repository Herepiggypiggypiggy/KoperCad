//! The Inspector's Relations come from the cross-reference index, which is keyed by project revision.
//! Two example projects can share a revision, so after one lesson on the roller door the next
//! lesson (a motor starter) showed the old project's relations: blank "Symbol" rows and
//! "Not drawn yet" for devices that are drawn (laptop re-walk, Roller door then Motor starter).
use super::verify_cables_tests::Lv;

fn relations_of(lv: &mut Lv, tag: &str) -> usize {
    let app = &mut lv.d.app;
    let device = {
        let project = app.backend.document().expect("a project").project();
        project
            .devices()
            .find(|d| d.tag.to_string().ends_with(tag))
            .unwrap_or_else(|| panic!("no device {tag}"))
            .id
    };
    let index = crate::app::xref::xref_of(&*app.backend, &*app.canvas, &mut app.wb.xref);
    let doc = app.backend.document().expect("a project");
    crate::app::inspector::device_info(doc.project(), index, None, device)
        .expect("device info")
        .relations
        .len()
}

#[test]
fn the_index_is_dropped_when_another_project_replaces_the_open_one() {
    let mut lv = Lv::start("alu-312-field");
    lv.frames(3);
    let door = lv
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-M1"))
        .map(|d| d.tag.to_string())
        .expect("the roller door has a motor -M1");
    relations_of(&mut lv, &door);
    assert!(
        lv.d.app.wb.xref.is_built(),
        "the index is built and kept by revision"
    );
    // Another project replaces it (two projects can share a revision, so the revision cannot tell).
    lv.d.app.document_replaced();
    assert!(
        !lv.d.app.wb.xref.is_built(),
        "the previous project's index must not outlive it"
    );
}

#[test]
fn relations_follow_the_project_after_another_example_was_open() {
    let mut lv = Lv::start("alu-312-field");
    lv.frames(3);
    let door = lv
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-M1"))
        .map(|d| d.tag.to_string())
        .expect("the roller door has a motor -M1");
    relations_of(&mut lv, &door);
    lv.d.app.start_lesson("motor-starter");
    lv.frames(4);
    let shown = relations_of(&mut lv, "-M1");
    lv.d.app.wb.xref.invalidate();
    let fresh = relations_of(&mut lv, "-M1");
    assert_eq!(
        shown, fresh,
        "-M1's Relations must be those of this project"
    );
}
