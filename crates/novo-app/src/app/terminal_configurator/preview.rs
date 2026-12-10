//! The configurator's live picture: the block as it will read on the strip,
//! drawn from the draft itself so every edit shows at once. One painter for
//! the four shapes; it never needs the symbol library.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use novo_core::{BlockShape, TerminalBlockDef};
use novo_terminals::configurator::Draft;

/// The colour a level is drawn in: its own, else a neutral grey.
pub(super) fn level_colour(colour: Option<[u8; 3]>, fallback: Color32) -> Color32 {
    // A level's colour is the person's data, not a theme colour.
    // ui-lint: allow colour-literal
    colour.map_or(fallback, |[r, g, b]| Color32::from_rgb(r, g, b))
}

/// Where the clamps of the picture sit, for tests: one list per level, the
/// feed first (none for a chain), then the outputs left to right.
pub(super) fn clamp_points(def: &TerminalBlockDef, rect: Rect) -> Vec<Vec<Pos2>> {
    let n = def.levels.len().max(1);
    let widest = def
        .levels
        .iter()
        .map(|l| usize::from(l.outputs) + usize::from(def.shape != BlockShape::Chain))
        .max()
        .unwrap_or(1)
        .max(1);
    // Room at the left for the level labels.
    let margin = if def.levels.iter().any(|l| !l.label.is_empty()) {
        30.0
    } else {
        12.0
    };
    let pitch = (rect.width() - margin - 12.0) / widest as f32;
    let row_h = rect.height() / n as f32;
    def.levels
        .iter()
        .enumerate()
        .map(|(row, l)| {
            let y = rect.top() + row_h * (row as f32 + 0.5);
            let with_feed = def.shape != BlockShape::Chain;
            let count = usize::from(l.outputs) + usize::from(with_feed);
            (0..count)
                .map(|i| Pos2::new(rect.left() + margin + pitch * (i as f32 + 0.5), y))
                .collect()
        })
        .collect()
}

pub(super) fn paint(
    painter: &egui::Painter,
    rect: Rect,
    draft: &Draft,
    ink: Color32,
    weak: Color32,
    fill: Color32,
) {
    let def = &draft.def;
    let rows = clamp_points(def, rect);
    let row_h = rect.height() / def.levels.len().max(1) as f32;
    let radius = (row_h * 0.22).clamp(3.0, 7.0);
    for (level, points) in def.levels.iter().zip(&rows) {
        let colour = level_colour(level.colour, ink);
        let stroke = Stroke::new(1.6, colour);
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            continue;
        };
        let y = first.y;
        // The level's body, tinted when it has a colour.
        let band = Rect::from_min_max(
            Pos2::new(rect.left() + 4.0, y - row_h * 0.42),
            Pos2::new(rect.right() - 4.0, y + row_h * 0.42),
        );
        painter.rect_filled(band, 3.0, fill);
        if level.colour.is_some() {
            painter.rect_filled(
                Rect::from_min_size(band.min, Vec2::new(5.0, band.height())),
                2.0,
                colour,
            );
        }
        painter.rect_stroke(band, 3.0, Stroke::new(1.0, weak), egui::StrokeKind::Inside);
        match def.shape {
            BlockShape::Chain => {
                // One continuous line, open clamps, one bridge mark in the middle.
                painter.line_segment([*first, *last], stroke);
                for p in points {
                    painter.circle(*p, radius, fill, stroke);
                }
                let mid = (first.x + last.x) / 2.0;
                for dx in [-3.5, 3.5] {
                    painter.circle_filled(Pos2::new(mid + dx, y - radius * 1.8), 2.2, colour);
                }
            }
            _ => {
                // Feed at the left, outputs on the bus bar.
                painter.line_segment([*first, *last], stroke);
                for (i, p) in points.iter().enumerate() {
                    painter.circle(*p, radius, fill, stroke);
                    if i == 0 {
                        painter.circle_filled(*p, radius * 0.5, colour);
                    }
                }
            }
        }
        if !level.label.is_empty() {
            painter.text(
                Pos2::new(band.left() + 9.0, y),
                egui::Align2::LEFT_CENTER,
                &level.label,
                egui::FontId::proportional(11.0),
                weak,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_terminals::configurator::{PRESETS, Preset};

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(260.0, 200.0))
    }

    #[test]
    fn every_clamp_is_inside_the_picture_for_every_preset() {
        for p in PRESETS {
            let def = p.def();
            let pts = clamp_points(&def, rect());
            assert_eq!(pts.len(), def.levels.len());
            for (l, row) in def.levels.iter().zip(&pts) {
                let feed = usize::from(def.shape != BlockShape::Chain);
                assert_eq!(row.len(), usize::from(l.outputs) + feed, "{}", p.name());
                assert!(row.iter().all(|q| rect().contains(*q)), "{}", p.name());
            }
        }
    }

    #[test]
    fn the_widest_block_still_fits() {
        let mut d = Draft::from_preset(Preset::Comb(7));
        d.set_outputs(0, 16, false);
        let pts = clamp_points(&d.def, rect());
        assert_eq!(pts[0].len(), 17);
        let gap = pts[0][1].x - pts[0][0].x;
        assert!(gap >= 10.0, "{gap}");
    }

    #[test]
    fn painting_never_panics() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for p in PRESETS {
                paint(
                    ui.painter(),
                    rect(),
                    &Draft::from_preset(p),
                    Color32::WHITE,
                    Color32::GRAY,
                    Color32::BLACK,
                );
            }
        });
        out.textures_delta.clear();
    }
}
