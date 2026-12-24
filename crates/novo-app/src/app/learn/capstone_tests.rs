//! What a capstone refuses to pass (the passing case is in `nav_tests`).

use crate::app::lesson::verify_cables_tests::Lv;

#[test]
fn a_capstone_on_a_blank_page_does_not_pass() {
    let mut lv = Lv::start("placing-parts");
    lv.d.app.learn.show_drafts = true;
    lv.d.app.start_lesson("lead-capstone");
    lv.frames(8);
    let lesson = lv.d.app.learn.run.as_ref().expect("the capstone runs");
    assert_eq!(lesson.lesson().kind, novo_learn::Kind::Capstone);
    assert!(
        !lv.d
            .app
            .learn
            .progress()
            .grades
            .contains_key("lead-capstone"),
        "nothing was drawn, so nothing is graded as passed"
    );
}
