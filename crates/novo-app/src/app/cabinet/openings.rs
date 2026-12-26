//! Wiring openings on the plate canvas: the hole or slot a wire passes
//! through, drawn where it is, with its keep-out ring. Before this they only
//! existed as a rule (nothing may cover them) and in the drill table, so
//! nobody could see where they were.

use eframe::egui;
use novo_canvas::Viewport;
use novo_layout::openings::{Opening, OpeningShape, is_plate};

/// Draws the openings that belong to the surface on show (`surface` is the
/// main plate's name or another surface's). A pass-through also marks where
/// it comes out on a plate that is on show.
pub(in crate::app) fn draw(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &Viewport,
    openings: &[Opening],
    (surface, devices): (&str, &[novo_layout::Rect]),
    palette: &novo_theme::Palette,
    pointer: Option<egui::Pos2>,
) -> Option<String> {
    let mut hovered = None;
    let to_screen = |x: f64, y: f64| {
        let s = view.world_to_screen(novo_canvas::vec2(x as f32, y as f32));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let colour = crate::theme::ui_palette().info;
    let ring = egui::Stroke::new(1.0, colour.gamma_multiply(0.45));
    let edge = egui::Stroke::new(1.5, colour);
    let faces: Vec<egui::Rect> = devices
        .iter()
        .map(|d| egui::Rect::from_two_pos(to_screen(d.x, d.y), to_screen(d.x + d.w, d.y + d.h)))
        .collect();
    let mut shape_at = |shape: OpeningShape, x: f64, y: f64, keep: f64, name: &str| {
        let (hx, hy) = match shape {
            OpeningShape::Round { dia } => (dia / 2.0, dia / 2.0),
            OpeningShape::Rect { w, h } => (w / 2.0, h / 2.0),
        };
        let keep_area = egui::Rect::from_two_pos(
            to_screen(x - hx - keep, y - hy - keep),
            to_screen(x + hx + keep, y + hy + keep),
        );
        painter.rect_stroke(keep_area, 2.0, ring, egui::StrokeKind::Outside);
        let area = egui::Rect::from_two_pos(to_screen(x - hx, y - hy), to_screen(x + hx, y + hy));
        match shape {
            OpeningShape::Round { .. } => {
                let r = area.width().min(area.height()) / 2.0;
                painter.circle_filled(area.center(), r, colour.gamma_multiply(0.18));
                painter.circle_stroke(area.center(), r, edge);
            }
            OpeningShape::Rect { .. } => {
                painter.rect_filled(area, 1.0, colour.gamma_multiply(0.18));
                painter.rect_stroke(area, 1.0, edge, egui::StrokeKind::Inside);
            }
        }
        if pointer.is_some_and(|p| keep_area.contains(p)) {
            let what = match shape {
                OpeningShape::Round { dia } => format!("round {dia:.0} mm"),
                OpeningShape::Rect { w, h } => format!("{w:.0} x {h:.0} mm"),
            };
            hovered = Some(format!(
                "Opening {name}: {what}. The outer ring ({keep:.0} mm) is a planning clearance, not a measured one."
            ));
        }
        if keep_area.width() > 28.0 {
            let text = painter.layout_no_wrap(
                name.to_string(),
                egui::FontId::proportional(10.0),
                palette.text_tertiary,
            );
            let spot = name_spot(keep_area, text.size(), &faces);
            painter.galley(spot.min, text, palette.text_tertiary);
        }
    };
    for o in openings {
        if o.surface == surface
            || (is_plate(&o.surface) && is_plate(surface) && o.surface == surface)
        {
            shape_at(o.shape, o.x, o.y, o.keep, &o.name);
        }
        if let Some(exit) = &o.exit
            && exit.surface == surface
            && !behind(o.shape, (exit.x, exit.y), devices)
        {
            shape_at(o.shape, exit.x, exit.y, o.keep, &o.name);
        }
    }
    hovered
}

/// Where an opening's name goes: above its ring, or below it when a device
/// stands where the name would be (door buttons right above the passage).
fn name_spot(ring: egui::Rect, size: egui::Vec2, devices: &[egui::Rect]) -> egui::Rect {
    let x = ring.center().x - size.x / 2.0;
    let above = egui::Rect::from_min_size(egui::pos2(x, ring.min.y - 2.0 - size.y), size);
    let below = egui::Rect::from_min_size(egui::pos2(x, ring.max.y + 2.0), size);
    let free = |r: egui::Rect| !devices.iter().any(|d| d.intersects(r));
    if !free(above) && free(below) {
        below
    } else {
        above
    }
}

/// Where the loom of a pass-through lands is behind the face of this surface:
/// under a device mounted there it is out of sight, not drawn over it.
fn behind(shape: OpeningShape, at: (f64, f64), devices: &[novo_layout::Rect]) -> bool {
    let (w, h) = match shape {
        OpeningShape::Round { dia } => (dia, dia),
        OpeningShape::Rect { w, h } => (w, h),
    };
    let hole = novo_layout::Rect {
        x: at.0 - w / 2.0,
        y: at.1 - h / 2.0,
        w,
        h,
    };
    devices.iter().any(|d| d.overlaps(&hole))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_moves_below_the_ring_when_a_device_stands_above_it() {
        let ring = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(60.0, 60.0));
        let size = egui::vec2(70.0, 12.0);
        let button = egui::Rect::from_min_size(egui::pos2(90.0, 60.0), egui::vec2(40.0, 39.0));
        assert!(name_spot(ring, size, &[]).max.y < ring.min.y);
        assert!(name_spot(ring, size, &[button]).min.y > ring.max.y);
    }

    #[test]
    fn a_loom_landing_under_a_door_lamp_is_not_drawn_over_it() {
        let lamp = novo_layout::Rect {
            x: 100.0,
            y: 100.0,
            w: 30.0,
            h: 30.0,
        };
        let hole = OpeningShape::Round { dia: 40.0 };
        assert!(behind(hole, (115.0, 115.0), &[lamp]));
        assert!(!behind(hole, (115.0, 400.0), &[lamp]));
    }
}
