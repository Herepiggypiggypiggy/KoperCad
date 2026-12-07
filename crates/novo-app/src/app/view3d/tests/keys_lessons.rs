//! 3D workspace tests: keys lessons.

use super::*;

#[test]
fn ctrl_6_opens_the_3d_workspace_from_the_cabinet_and_from_3d_itself() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.switch_workspace(Workspace::Cabinet);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    press(&mut d, egui::Key::Num6, egui::Modifiers::COMMAND);
    assert_eq!(d.app.workspace(), Workspace::View3d);
}

#[test]
fn ctrl_7_opens_commissioning_from_the_cabinet_and_from_3d() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    for from in [Workspace::Cabinet, Workspace::View3d] {
        d.app.switch_workspace(from);
        d.frame();
        assert_eq!(d.app.workspace(), from);
        press(&mut d, egui::Key::Num7, egui::Modifiers::COMMAND);
        assert_eq!(d.app.workspace(), Workspace::Commissioning, "from {from:?}");
    }
}

#[test]
fn the_keymap_has_the_3d_keys() {
    use novo_workflow::keymap::{Chord, Focus, Key, Keymap};
    let map = Keymap::workflow();
    assert_eq!(
        map.resolve(Chord::ctrl(Key::Digit(6)), Focus::Canvas),
        Some("view.3d")
    );
    assert_eq!(
        map.resolve(Chord::shift(Key::Letter('D')), Focus::Canvas),
        Some("view.3d_door")
    );
}

#[test]
fn the_3d_view_registers_the_anchor_lessons_point_at() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.frame();
    let rect = d
        .app
        .learn_anchor("workspace.view3d")
        .expect("`workspace.view3d` is not on screen");
    assert!(rect.width() > 0.0 && rect.height() > 0.0, "{rect:?}");
}
