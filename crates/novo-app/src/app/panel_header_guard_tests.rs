//! Guard: the header of the outline (tabs plus pin, dock and move buttons)
//! never has two interactive controls on top of each other, at any width the
//! column can be dragged to, on either side.

use eframe::egui;

use super::gate1_tests::Drive;
use crate::actions::Action;

fn header_rects(d: &mut Drive, width: f32) -> Vec<(String, egui::Rect)> {
    d.ctx.enable_accesskit();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(600.0, 300.0),
        )),
        ..Default::default()
    };
    let app = &mut d.app;
    let mut out = d.ctx.run_ui(input, |ui| {
        egui::Area::new(egui::Id::new("guard_area"))
            .fixed_pos(egui::pos2(10.0, 10.0))
            .show(ui.ctx(), |ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                app.outline(ui, &mut Vec::new());
            });
    });
    out.textures_delta.clear();
    let update = out.platform_output.accesskit_update.expect("accesskit");
    update
        .nodes
        .iter()
        .filter(|(_, n)| n.supports_action(egui::accesskit::Action::Click))
        .filter_map(|(_, n)| {
            let r = n.bounds()?;
            let rect = egui::Rect::from_min_max(
                egui::pos2(r.x0 as f32, r.y0 as f32),
                egui::pos2(r.x1 as f32, r.y1 as f32),
            );
            // The header row.
            (rect.top() < 30.0).then(|| (n.label().unwrap_or("").to_owned(), rect))
        })
        .collect()
}

#[test]
fn outline_header_controls_never_overlap_at_any_width() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    // Pinned, so the dock and move buttons are in the header too.
    if !d.app.outline_pinned() {
        d.app.run(&ctx, Action::PinOutline);
    }
    for mode in 0..4 {
        d.app.outline_mode = [
            super::OutlineMode::Pages,
            super::OutlineMode::Issues,
            super::OutlineMode::Changes,
            super::OutlineMode::Commissioning,
        ][mode];
        let mut w = 120.0;
        while w <= 420.0 {
            d.frame();
            let rects = header_rects(&mut d, w);
            for (i, (la, a)) in rects.iter().enumerate() {
                assert!(
                    a.right() <= 10.0 + w + 0.5,
                    "mode {mode} width {w}: `{la}` sticks out ({a:?})"
                );
                for (lb, b) in rects.iter().skip(i + 1) {
                    let i = a.intersect(*b);
                    assert!(
                        i.width() < 1.0 || i.height() < 1.0,
                        "mode {mode} width {w}: `{la}` {a:?} overlaps `{lb}` {b:?}"
                    );
                }
            }
            w += 10.0;
        }
    }
}
