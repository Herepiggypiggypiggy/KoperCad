//! The part names on the water treatment's signals page stay readable as drawn on screen
//! (PW-A-045). Text has a smallest size there, so only the drawn frame can tell.

use eframe::egui;
use novo_examples::lineup::WaterTreatmentInput;

use super::gate1_tests::Drive;

/// The part names of the shown page as the canvas would paint them, with their rectangles in
/// screen points from the canvas corner. No graphics adapter paints in a test, so the drawn
/// labels are laid out here with the real fonts, as `paint_labels` does.
fn names(d: &mut Drive) -> Vec<(String, egui::Rect)> {
    let ctx = d.ctx.clone();
    let view = d.app.canvas.schematic().expect("the editor canvas");
    let scene = view.scene().expect("a page is shown").scene();
    let viewport = &view.canvas.viewport;
    let mut out = Vec::new();
    for drawn in view.canvas.labels_drawn() {
        let label = &scene.get(drawn.item).expect("its item").labels[drawn.label];
        let text = drawn.text.clone().unwrap_or_else(|| label.text.clone());
        let part = ["-SWITCH", "-CONTACT", "FLOAT-", "RELAY-", "SEL-"];
        let joined = text.replace('\n', "");
        if !part.iter().any(|p| joined.contains(p)) {
            continue;
        }
        let font = egui::FontId::proportional(2f32.powf((drawn.size.log2() * 12.0).round() / 12.0));
        let size = ctx.fonts_mut(|f| {
            f.layout_no_wrap(text.clone(), font, egui::Color32::WHITE)
                .size()
        });
        let f = label.anchor.fractions();
        let at = viewport.world_to_screen(label.pos) + drawn.shift;
        let min = egui::pos2(at.x - f.x * size.x, at.y - f.y * size.y);
        out.push((text, egui::Rect::from_min_size(min, size)));
    }
    out
}

#[test]
fn the_part_names_of_the_signals_page_are_apart_and_inside_the_frame() {
    // The window sizes, each with the zoom the program fits the page to there (90 and 111 %).
    for (size, zoom) in [
        (egui::vec2(1366.0, 768.0), 3.4),
        (egui::vec2(1920.0, 1080.0), 4.2),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(dir.path());
        d.app.new_water_treatment(&WaterTreatmentInput::default());
        d.frame_sized(size, Vec::new());
        let project = d.app.backend.document().unwrap().project();
        let page = project
            .pages()
            .find(|p| p.title.starts_with("Signals"))
            .expect("the signals page")
            .id;
        d.app.current_page = Some(page);
        for _ in 0..4 {
            d.frame_sized(size, Vec::new());
        }
        let view = d.app.canvas.schematic().expect("the editor canvas");
        view.canvas.viewport.zoom = zoom;
        view.canvas.viewport.center = novo_canvas::Vec2::new(190.0, 90.0);
        d.frame_sized(size, Vec::new());
        let found = names(&mut d);
        assert!(found.len() >= 10, "{size}: {found:?}");
        for (i, (a, ra)) in found.iter().enumerate() {
            for (b, rb) in &found[i + 1..] {
                assert!(
                    !ra.intersects(*rb),
                    "{size}: {a} {ra:?} runs into {b} {rb:?}"
                );
            }
        }
        let view = d.app.canvas.schematic().expect("the editor canvas");
        // The frame's left side stands 10 mm from the edge of the sheet.
        let frame = view
            .canvas
            .viewport
            .world_to_screen(novo_canvas::Vec2::new(10.0, 0.0))
            .x;
        for (name, rect) in &found {
            assert!(
                rect.left() > frame,
                "{size}: {name} {rect:?} stands on the frame at {frame}"
            );
        }
    }
}
