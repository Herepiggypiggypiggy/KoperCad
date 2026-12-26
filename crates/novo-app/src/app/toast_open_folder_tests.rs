//! Guard: pressing "Open folder" on an export toast opens the folder and does not just
//! dismiss the toast (the toast frame used to lie over its buttons and take the click).

use eframe::egui;

use super::Level;
use super::gate1_tests::Drive;

fn frame(d: &mut Drive, events: Vec<egui::Event>) -> Option<egui::Rect> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1366.0, 768.0),
        )),
        events,
        ..Default::default()
    };
    let app = &mut d.app;
    let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
    out.textures_delta.clear();
    let update = out.platform_output.accesskit_update?;
    update.nodes.iter().find_map(|(_, n)| {
        if n.label() != Some("Open folder") {
            return None;
        }
        let r = n.bounds()?;
        Some(egui::Rect::from_min_max(
            egui::pos2(r.x0 as f32, r.y0 as f32),
            egui::pos2(r.x1 as f32, r.y1 as f32),
        ))
    })
}

#[test]
fn open_folder_on_a_toast_does_not_only_dismiss_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.ctx.enable_accesskit();
    d.app.raise(
        Level::Warning,
        "Exported PDF to somewhere.".to_owned(),
        Some(dir.path().join("out.pdf")),
    );
    let mut rect = None;
    for _ in 0..4 {
        rect = frame(&mut d, vec![]).or(rect);
    }
    let rect = rect.expect("the toast shows an Open folder button");
    let pos = rect.center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    crate::app::system_open::take_recorded();
    frame(&mut d, vec![egui::Event::PointerMoved(pos)]);
    frame(&mut d, vec![button(true)]);
    frame(&mut d, vec![button(false)]);
    frame(&mut d, vec![]);
    // The folder was handed to the system opener (a test run only records it), and the toast
    // was not simply dismissed.
    let opened = crate::app::system_open::take_recorded();
    let folder = dir.path().display().to_string();
    assert!(
        opened.len() == 1 && opened[0].ends_with(&folder),
        "{opened:?}"
    );
    let toast = d
        .app
        .messages
        .iter()
        .find(|m| m.text.starts_with("Exported PDF"))
        .expect("the export message");
    assert!(
        !toast.dismissed,
        "Open folder only dismissed the toast instead of opening the folder"
    );
}
