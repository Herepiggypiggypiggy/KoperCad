//! A short description of painted shapes, so a test can tell that a number in the painting
//! changed. After a change on purpose, run with `KOPERCAD_UPDATE_GOLDEN=1` and look at the
//! difference.

use eframe::egui::{self, Color32, Shape};
use std::fmt::Write;

fn n(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn rect(r: egui::Rect) -> String {
    format!(
        "{},{} {}x{}",
        n(r.min.x),
        n(r.min.y),
        n(r.width()),
        n(r.height())
    )
}

fn hex(c: Color32) -> String {
    let [r, g, b, a] = c.to_array();
    format!("{r:02x}{g:02x}{b:02x}{a:02x}")
}

fn one(shape: &Shape, out: &mut String) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| one(s, out)),
        Shape::Rect(r) => writeln!(
            out,
            "rect {} fill {} line {} {} round {} blur {}",
            rect(r.rect),
            hex(r.fill),
            n(r.stroke.width),
            hex(r.stroke.color),
            r.corner_radius.nw,
            n(r.blur_width)
        )
        .unwrap(),
        Shape::Circle(c) => writeln!(
            out,
            "circle {},{} r {} fill {}",
            n(c.center.x),
            n(c.center.y),
            n(c.radius),
            hex(c.fill)
        )
        .unwrap(),
        Shape::Path(p) => writeln!(
            out,
            "path {:?} closed {} fill {} line {}",
            p.points
                .iter()
                .map(|p| (n(p.x), n(p.y)))
                .collect::<Vec<_>>(),
            p.closed,
            hex(p.fill),
            n(p.stroke.width)
        )
        .unwrap(),
        Shape::Text(t) => writeln!(
            out,
            "text {:?} at {},{} {}x{} size {} color {} {}",
            t.galley.text(),
            n(t.pos.x),
            n(t.pos.y),
            n(t.galley.size().x),
            n(t.galley.size().y),
            t.galley
                .job
                .sections
                .first()
                .map_or(0.0, |s| s.format.font_id.size),
            hex(t
                .galley
                .job
                .sections
                .first()
                .map_or(Color32::TRANSPARENT, |s| s.format.color)),
            t.override_text_color.map_or_else(String::new, hex)
        )
        .unwrap(),
        Shape::Mesh(m) => {
            let colors: Vec<String> = m.vertices.iter().map(|v| hex(v.color)).collect();
            writeln!(out, "mesh {} {colors:?}", rect(m.calc_bounds())).unwrap();
        }
        Shape::Noop => {}
        other => writeln!(out, "other {}", rect(other.visual_bounding_rect())).unwrap(),
    }
}

/// Runs `add` in a window of its own and describes what it painted.
pub(super) fn painted(mut add: impl FnMut(&mut egui::Ui)) -> String {
    let ctx = egui::Context::default();
    novo_theme::apply(&ctx);
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 800.0),
        )),
        ..Default::default()
    };
    // The first frame takes the fonts in.
    let mut output = ctx.run_ui(input(), &mut add);
    output.textures_delta.clear();
    let mut output = ctx.run_ui(input(), &mut add);
    output.textures_delta.clear();
    let mut out = String::new();
    for clipped in &output.shapes {
        one(&clipped.shape, &mut out);
    }
    out
}

pub(super) fn check(path: &str, kept: &str, now: &str) {
    if std::env::var_os("KOPERCAD_UPDATE_GOLDEN").is_some() {
        let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
        std::fs::write(&path, now).expect(&path);
        return;
    }
    for (k, (a, b)) in kept.lines().zip(now.lines()).enumerate() {
        assert_eq!(a, b, "{path} line {}", k + 1);
    }
    assert_eq!(kept.lines().count(), now.lines().count(), "{path}");
}
