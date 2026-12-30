//! B7-548/662: a metering lesson does not draw its hidden fault.

use crate::app::gate1_tests::Drive;
use crate::app::live::cabinet::PartState;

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
    assert!(
        snap.blades.is_closed(contact, 0),
        "the blade is drawn closed too"
    );
    // Underneath it is still open, so the meter reads the truth.
    let (_, poles) = d.app.wb.live.solved_parts().unwrap();
    assert!(!poles.is_closed(contact, 0), "the fault is still there");
}

#[test]
fn the_cabinet_and_3d_views_keep_them_off_too() {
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
        if d.app.wb.live.defects.any_masked() {
            break;
        }
        d.app.learn_skip(&ctx);
    }
    d.app
        .switch_workspace(crate::app::workspace::Workspace::Cabinet);
    for _ in 0..3 {
        d.frame();
    }
    let parts = &d.app.wb.live.cabinet.parts;
    assert!(parts.colours_off);
    assert!(parts.wires.is_empty(), "no wire is coloured");
    assert!(
        parts
            .devices
            .values()
            .all(|s| matches!(s, PartState::On | PartState::Fault)),
        "no device is marked live or off"
    );
    assert_eq!(parts.wire_words(1), crate::app::live::COLOURS_OFF);
}
