//! A timing diagram drawn with the egui painter: digital rows in groups, then
//! one row per analog trace, on one time axis. The same layout as the SVG
//! export of [`TimingDiagram`]. Used by the fault studies and the signal
//! recorder.

use eframe::egui;
use novo_sim::timing::{DigitalChannel, Level, TimingDiagram, format_time};
use novo_theme::tokens;

const ROW_H: f32 = 20.0;
const GAP: f32 = 6.0;
const HEAD_H: f32 = 16.0;
const ANALOG_H: f32 = 52.0;
const AXIS_H: f32 = 22.0;

/// Vertical lines drawn over the rows.
#[derive(Default)]
pub(super) struct Marks<'a> {
    /// The two measuring cursors, A and B.
    pub cursors: [Option<f64>; 2],
    /// Where the recording was paused and taken up again.
    pub breaks: &'a [f64],
    /// Where the trigger fired.
    pub triggers: &'a [f64],
}

/// What was drawn, for clicks and hovers.
pub(super) struct Chart {
    pub response: egui::Response,
    pub plot_left: f32,
    pub plot_w: f32,
    pub window: (f64, f64),
    /// The row of each digital channel, label and plot, in channel order.
    pub rows: Vec<egui::Rect>,
}

impl Chart {
    /// The time under the screen position `x`.
    pub fn time_at(&self, x: f32) -> f64 {
        let (t0, t1) = self.window;
        let f = f64::from((x - self.plot_left) / self.plot_w).clamp(0.0, 1.0);
        t0 + f * (t1 - t0)
    }
}

/// Draws `d` for the time `window` (the whole run when `None`) across the
/// width of `ui`. `label_w` is the room for the row names.
pub(super) fn draw(
    ui: &mut egui::Ui,
    d: &TimingDiagram,
    window: Option<(f64, f64)>,
    label_w: f32,
    marks: &Marks<'_>,
    sense: egui::Sense,
) -> Chart {
    let palette = crate::theme::ui_palette();
    let (t0, t1) = window.unwrap_or((0.0, d.duration));
    let t1 = if t1 > t0 { t1 } else { t0 + 1.0 };
    let mut groups: Vec<(&str, Vec<(usize, &DigitalChannel)>)> = Vec::new();
    for (i, c) in d.channels.iter().enumerate() {
        match groups.iter_mut().find(|g| g.0 == c.group) {
            Some(g) => g.1.push((i, c)),
            None => groups.push((&c.group, vec![(i, c)])),
        }
    }
    let height = AXIS_H
        + groups.len() as f32 * HEAD_H
        + d.channels.len() as f32 * (ROW_H + GAP)
        + d.analog.len() as f32 * (ANALOG_H + GAP);
    let width = ui.available_width().max(400.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, palette.panel);
    let plot_left = rect.left() + label_w;
    let plot_w = (rect.width() - label_w - 10.0).max(50.0);
    let x = |t: f64| plot_left + ((t - t0) / (t1 - t0)) as f32 * plot_w;
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let mut rows = vec![egui::Rect::NOTHING; d.channels.len()];
    // Time axis.
    let step = nice_step((t1 - t0) / 8.0);
    let mut tick = (t0 / step).ceil() * step;
    while tick <= t1 + step * 1e-9 {
        let px = x(tick);
        painter.line_segment(
            [
                egui::pos2(px, rect.top() + 18.0),
                egui::pos2(px, rect.bottom()),
            ],
            egui::Stroke::new(1.0, palette.border_subtle),
        );
        painter.text(
            egui::pos2(px, rect.top() + 3.0),
            egui::Align2::CENTER_TOP,
            format_time(tick),
            font.clone(),
            palette.text_secondary,
        );
        tick += step;
    }
    let mut y = rect.top() + AXIS_H;
    for (group, channels) in &groups {
        painter.text(
            egui::pos2(rect.left() + 6.0, y),
            egui::Align2::LEFT_TOP,
            *group,
            font.clone(),
            palette.text_tertiary,
        );
        y += HEAD_H;
        for &(index, c) in channels {
            rows[index] = egui::Rect::from_min_size(
                egui::pos2(rect.left(), y),
                egui::vec2(rect.width(), ROW_H),
            );
            painter.text(
                egui::pos2(plot_left - 8.0, y + ROW_H * 0.5),
                egui::Align2::RIGHT_CENTER,
                &c.name,
                font.clone(),
                palette.text_primary,
            );
            let (hi, lo) = (y + 3.0, y + ROW_H - 3.0);
            let mut prev: Option<f32> = None;
            let mut line: Vec<egui::Pos2> = Vec::new();
            let alarmed = c.edges.iter().any(|e| e.1 == Level::Alarm);
            for (a, b, level) in c.segments(d.duration) {
                if b <= t0 || a >= t1 {
                    continue;
                }
                let (a, b) = (a.max(t0), b.min(t1));
                let ly = if level == Level::Low { lo } else { hi };
                if let Some(py) = prev
                    && py != ly
                {
                    line.push(egui::pos2(x(a), py));
                }
                line.push(egui::pos2(x(a), ly));
                line.push(egui::pos2(x(b), ly));
                prev = Some(ly);
                let fill = match level {
                    Level::Low => None,
                    Level::High => Some(palette.success.gamma_multiply(0.16)),
                    Level::Alarm => Some(palette.error.gamma_multiply(0.25)),
                };
                if let Some(fill) = fill {
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(x(a), hi),
                            egui::pos2(x(b).max(x(a) + 1.0), lo),
                        ),
                        0.0,
                        fill,
                    );
                }
            }
            let color = if alarmed {
                palette.error
            } else {
                palette.success
            };
            painter.add(egui::Shape::line(line, egui::Stroke::new(1.5, color)));
            y += ROW_H + GAP;
        }
    }
    for tr in &d.analog {
        let w = in_window(tr, t0, t1);
        let w = w.decimate((plot_w as usize).max(16) * 2);
        let (mut lo_v, mut hi_v) = (w.min().unwrap_or(0.0), w.max().unwrap_or(1.0));
        // A trace that starts from nothing is read from zero.
        lo_v = lo_v.min(0.0);
        if hi_v - lo_v < 1e-12 {
            hi_v = lo_v + 1.0;
        }
        painter.text(
            egui::pos2(plot_left - 8.0, y + 2.0),
            egui::Align2::RIGHT_TOP,
            &tr.name,
            font.clone(),
            palette.text_primary,
        );
        painter.text(
            egui::pos2(plot_left - 8.0, y + 16.0),
            egui::Align2::RIGHT_TOP,
            format!("peak {hi_v:.1} {}", tr.unit),
            font.clone(),
            palette.text_tertiary,
        );
        let plot =
            egui::Rect::from_min_size(egui::pos2(plot_left, y), egui::vec2(plot_w, ANALOG_H));
        painter.rect_stroke(
            plot,
            0.0,
            egui::Stroke::new(1.0, palette.border_subtle),
            egui::StrokeKind::Inside,
        );
        let pts: Vec<egui::Pos2> =
            w.t.iter()
                .zip(&w.v)
                .map(|(&t, &v)| {
                    egui::pos2(
                        x(t),
                        y + ANALOG_H - ((v - lo_v) / (hi_v - lo_v)) as f32 * ANALOG_H,
                    )
                })
                .collect();
        painter.add(egui::Shape::line(pts, egui::Stroke::new(1.2, palette.info)));
        y += ANALOG_H + GAP;
    }
    let vertical = |t: f64, stroke: egui::Stroke, label: &str| {
        if t < t0 || t > t1 {
            return;
        }
        let px = x(t);
        painter.line_segment(
            [
                egui::pos2(px, rect.top() + 18.0),
                egui::pos2(px, rect.bottom()),
            ],
            stroke,
        );
        painter.text(
            egui::pos2(px + 3.0, rect.top() + 18.0),
            egui::Align2::LEFT_TOP,
            label,
            font.clone(),
            stroke.color,
        );
    };
    for &t in marks.breaks {
        vertical(t, egui::Stroke::new(1.0, palette.text_tertiary), "paused");
    }
    for &t in marks.triggers {
        vertical(t, egui::Stroke::new(1.5, palette.warning), "T");
    }
    for (t, name) in marks.cursors.iter().zip(["A", "B"]) {
        if let Some(t) = *t {
            vertical(t, egui::Stroke::new(1.5, palette.info), name);
        }
    }
    Chart {
        response,
        plot_left,
        plot_w,
        window: (t0, t1),
        rows,
    }
}

/// The part of a trace between `t0` and `t1`; nothing is drawn after its last
/// sample, where the recording (or this motor's current) ends.
fn in_window(tr: &novo_sim::trace::Trace, t0: f64, t1: f64) -> novo_sim::trace::Trace {
    let mut w = novo_sim::trace::Trace::new(tr.name.clone(), tr.unit.clone());
    let t1 = tr.t.last().map_or(t0, |&last| t1.min(last));
    if t1 < t0 {
        return w;
    }
    if let Some(v) = tr.value_at(t0) {
        w.push(t0, v);
    }
    for (&t, &v) in tr.t.iter().zip(&tr.v) {
        if t > t0 && t < t1 {
            w.push(t, v);
        }
    }
    if let Some(v) = tr.value_at(t1) {
        w.push(t1, v);
    }
    w
}

fn nice_step(raw: f64) -> f64 {
    let raw = raw.max(1e-9);
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    mag * if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_current_line_stops_where_its_samples_stop() {
        let mut tr = novo_sim::trace::Trace::new("M1", "A");
        tr.push(0.0, 5.0);
        tr.push(6.0, 5.0);
        assert_eq!(in_window(&tr, 0.0, 20.0).t, [0.0, 6.0]);
        assert!(in_window(&tr, 8.0, 20.0).t.is_empty());
    }
}
