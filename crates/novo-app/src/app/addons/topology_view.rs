//! The drawn fieldbus topology: per line the controller and its devices in cable order, the
//! cable between them with its length, and each device's address and process data. A line that
//! breaks a limit says which, in words, and marks the cable that is too long.

use crate::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, vec2};
use novo_examples::lineup::{Topology, TopologyLine};

const BOX: Vec2 = vec2(132.0, 62.0);
const GAP: f32 = 76.0;
const ROW: f32 = 96.0;

/// Boxes that fit side by side in `width`, the controller included.
fn per_row(width: f32) -> usize {
    (((width + GAP) / (BOX.x + GAP)) as usize).max(2)
}

/// Where box `i` sits, relative to the line's top left corner.
fn at(i: usize, per: usize) -> Pos2 {
    Pos2::new((i % per) as f32 * (BOX.x + GAP), (i / per) as f32 * ROW)
}

/// The cable from the last box of a row (`start`, its bottom) to the first of the next (`end`,
/// its top): down into the gap between the rows, back, and down into the box.
fn wrap_route(start: Pos2, end: Pos2) -> [Pos2; 4] {
    let run = start.y + 18.0;
    [start, Pos2::new(start.x, run), Pos2::new(end.x, run), end]
}

pub(super) fn show(ui: &mut egui::Ui, topology: &Topology) {
    for line in &topology.lines {
        line_view(ui, line);
        ui.add_space(10.0);
    }
    ui.label("Planning limits (estimate); the maker's manual of the devices and cable decides.");
}

fn line_view(ui: &mut egui::Ui, line: &TopologyLine) {
    let total: f64 = line.devices.iter().map(|d| d.cable_m).sum();
    ui.strong(format!(
        "{}: {}, {} devices, {total:.0} m",
        line.name,
        line.kind.title(),
        line.devices.len()
    ));
    let plan = line.plan();
    match &plan {
        Ok(plan) => {
            let lengths: Vec<String> = plan.segment_m.iter().map(|m| format!("{m:.0} m")).collect();
            ui.label(format!(
                "{} segment(s): {}; {} repeater(s) or master(s)",
                plan.segment_m.len(),
                lengths.join(", "),
                plan.repeaters
            ));
        }
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, format!("Over a limit: {e}"));
        }
    }
    let per = per_row(ui.available_width());
    let count = line.devices.len() + 1;
    let height = (count.div_ceil(per) as f32) * ROW;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(area);
    let text = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let stroke = Stroke::new(1.5, weak);
    let small = FontId::proportional(11.0);
    let origin = area.min.to_vec2() + vec2(1.0, 16.0);
    let limit = line.bus_line().cable_limit_m();
    let mut segment = 0;
    for i in 0..count {
        let rect = Rect::from_min_size(at(i, per) + origin, BOX);
        painter.rect_stroke(rect, 4.0, stroke, StrokeKind::Inside);
        let mut lines = Vec::new();
        if i == 0 {
            lines.push("Controller".to_owned());
        } else {
            let device = &line.devices[i - 1];
            lines.push(device.name.clone());
            if let Some(placed) = plan.as_ref().ok().and_then(|p| p.devices.get(i - 1)) {
                lines.push(placed.address.clone());
                segment = placed.segment;
            }
            lines.push(format!(
                "in {} B, out {} B",
                device.in_bytes, device.out_bytes
            ));
            let from = at(i - 1, per) + origin;
            let wraps = i % per == 0;
            // a cable that starts a new row leaves the box before it and runs back between the rows
            let start = if wraps {
                Pos2::new(from.x + BOX.x / 2.0, from.y + BOX.y)
            } else {
                Pos2::new(from.x + BOX.x, rect.center().y)
            };
            let end = if wraps {
                Pos2::new(rect.left() + 24.0, rect.top())
            } else {
                Pos2::new(rect.left(), rect.center().y)
            };
            let long = limit.is_some_and(|m| device.cable_m > m);
            let cable = if long {
                Stroke::new(2.5, ui.visuals().error_fg_color)
            } else {
                Stroke::new(1.5, text)
            };
            if wraps {
                for part in wrap_route(start, end).windows(2) {
                    painter.line_segment([part[0], part[1]], cable);
                }
            } else {
                painter.line_segment([start, end], cable);
            }
            let (label_at, align) = if wraps {
                (
                    Pos2::new(end.x + 6.0, rect.top() - 7.0),
                    Align2::LEFT_CENTER,
                )
            } else {
                (
                    Pos2::new((start.x + end.x) / 2.0, start.y - 8.0),
                    Align2::CENTER_CENTER,
                )
            };
            painter.text(
                label_at,
                align,
                format!("{:.0} m", device.cable_m),
                small.clone(),
                text,
            );
        }
        let mark = if segment > 0 {
            format!("segment {}", segment + 1)
        } else {
            String::new()
        };
        if !mark.is_empty() {
            painter.text(
                rect.right_bottom() + vec2(-4.0, 9.0),
                Align2::RIGHT_CENTER,
                mark,
                small.clone(),
                weak,
            );
        }
        for (row, what) in lines.iter().enumerate() {
            painter.with_clip_rect(rect).text(
                rect.center_top() + vec2(0.0, 12.0 + 17.0 * row as f32),
                Align2::CENTER_CENTER,
                what,
                small.clone(),
                if row == 0 { text } else { weak },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_window_still_fits_two_boxes_a_row() {
        assert_eq!(per_row(100.0), 2);
        assert_eq!(per_row(700.0), 3);
        assert_eq!(at(3, 3), Pos2::new(0.0, ROW));
    }

    #[test]
    fn a_wrapped_cable_leaves_the_box_before_it() {
        // box 3 starts the second row; box 2, before it, is the last of the first
        let before = at(2, 3) + vec2(BOX.x / 2.0, BOX.y);
        let into = at(3, 3) + vec2(24.0, 0.0);
        let route = wrap_route(before, into);
        assert_eq!(route[0], before);
        assert_eq!(route[3], into);
        for p in &route[1..3] {
            assert!(
                p.y > before.y && p.y < into.y,
                "{p:?} is not between the rows"
            );
        }
    }
}
