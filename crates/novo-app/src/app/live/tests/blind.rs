//! B7-548/662: a metering lesson does not draw its hidden fault.

use crate::app::gate1_tests::Drive;

#[test]
fn a_metering_lesson_keeps_the_colours_and_the_faulted_contact_off_the_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("tin-fault-ctl-overload-contact");
    let ctx = d.ctx.clone();
    for _ in 0..12 {
        d.frame();
        d.frame();
        // Planted when the report step opens.
        if d.app.wb.live.defects.any_masked() {
            break;
        }
        d.app.learn_skip(&ctx);
    }
    assert!(d.app.wb.live.defects.any_masked(), "the fault is planted");
    let project = d.app.backend.document().unwrap().project();
    let device = novo_sim::inject::device_by_text(project, "-F2").expect("-F2");
    let contact = project
        .symbols_of_device(device)
        .into_iter()
        .find(|s| s.pins.iter().any(|p| p.name == "95"))
        .expect("the 95-96 contact");
    let (contact, page) = (contact.id, contact.page);
    d.app.show_page(page);
    d.frame();
    d.frame();
    let snap = d.app.live_snapshot(&ctx).expect("live");
    assert!(snap.blind);
    assert!(snap.legend.carried.is_empty(), "no colours in the legend");
    let badge = snap
        .badges
        .iter()
        .find(|b| b.symbol == contact)
        .expect("the contact has a badge");
    assert!(badge.closed, "drawn as a healthy relay holds it");
    // Underneath it is still open, so the meter reads the truth.
    let (_, poles) = d.app.wb.live.solved_parts().unwrap();
    assert!(!poles.is_closed(contact, 0), "the fault is still there");
}
