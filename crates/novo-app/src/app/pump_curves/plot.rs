//! The curves of a pump set and its pipe, with the working points.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};
use novo_examples::pumping::hydraulics::System;
use novo_examples::pumping::pump_set::PumpSet;
use novo_theme::tokens;

/// Points of a drawn curve.
const STEPS: usize = 60;

/// A round step that splits `most` in four to eight parts.
fn tick(most: f64) -> f64 {
    let base = 10f64.powf((most / 5.0).log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * base)
        .find(|t| most / t <= 7.0)
        .unwrap_or(base * 10.0)
}

/// Head against flow: one line per number of pumps at `speed`, the pipe between its two states, a dot
/// where they meet, and `live` as the point the pumps are at now.
pub(super) fn draw(ui: &mut egui::Ui, set: &PumpSet, speed: f64, live: Option<(f64, f64)>) {
    let pal = crate::theme::ui_palette();
    let size = vec2(ui.available_width().max(300.0), 230.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = FontId::proportional(tokens::FONT_SMALL);
    let plot = Rect::from_min_max(rect.min + vec2(38.0, 12.0), rect.max - vec2(12.0, 28.0));
    let all = set.pumps.max(1);
    // Past the point where all pumps meet the easier pipe there is nothing to see.
    let most_q = set
        .working(&set.pipes[1].1, all, 1.0, false)
        .map_or(set.design_flow_m3h * all as f64, |w| w.flow_m3h)
        .max(set.design_flow_m3h)
        * 1.25;
    let most_h = set.h0 * 1.12;
    let at = |q: f64, h: f64| -> Pos2 {
        pos2(
            plot.left() + (q / most_q) as f32 * plot.width(),
            plot.bottom() - (h / most_h) as f32 * plot.height(),
        )
    };
    let text = |at: Pos2, anchor: Align2, words: String, ink: Color32| {
        p.text(at, anchor, words, font.clone(), ink);
    };
    let thin = Stroke::new(1.0, pal.border_subtle);
    let (step_q, step_h) = (tick(most_q), tick(most_h));
    for i in 0..=(most_q / step_q) as usize {
        let q = i as f64 * step_q;
        p.vline(at(q, 0.0).x, plot.y_range(), thin);
        text(
            at(q, 0.0) + vec2(0.0, 2.0),
            Align2::CENTER_TOP,
            format!("{q}"),
            pal.text_secondary,
        );
    }
    for i in 0..=(most_h / step_h) as usize {
        let h = i as f64 * step_h;
        p.hline(plot.x_range(), at(0.0, h).y, thin);
        text(
            at(0.0, h) - vec2(4.0, 0.0),
            Align2::RIGHT_CENTER,
            format!("{h}"),
            pal.text_secondary,
        );
    }
    text(
        plot.left_top() + vec2(3.0, -10.0),
        Align2::LEFT_TOP,
        "Head m".into(),
        pal.text_secondary,
    );
    text(
        pos2(plot.right(), rect.bottom() - 1.0),
        Align2::RIGHT_BOTTOM,
        "Flow m³/h".into(),
        pal.text_secondary,
    );

    let clip = p.with_clip_rect(plot);
    let flows = || (0..=STEPS).map(|i| most_q * i as f64 / STEPS as f64);
    let pipe = |s: &System| -> Vec<Pos2> { flows().map(|q| at(q, s.head(q))).collect() };
    let [hard, easy] = [pipe(&set.pipes[0].1), pipe(&set.pipes[1].1)];
    for (a, b) in hard.windows(2).zip(easy.windows(2)) {
        clip.add(Shape::convex_polygon(
            vec![a[0], a[1], b[1], b[0]],
            pal.warning.gamma_multiply(0.18),
            Stroke::NONE,
        ));
    }
    clip.add(Shape::line(hard, Stroke::new(2.0, pal.warning)));
    clip.add(Shape::line(easy, Stroke::new(1.0, pal.warning)));

    let curve = |n: usize, speed: f64| -> Vec<Pos2> {
        flows()
            .map(|q| (q, set.head(n, speed, q)))
            .filter(|(_, h)| *h >= -0.1 * most_h)
            .map(|(q, h)| at(q, h))
            .collect()
    };
    for n in 1..=all {
        if speed < 0.9995 {
            clip.extend(Shape::dashed_line(
                &curve(n, 1.0),
                Stroke::new(1.0, pal.text_secondary),
                4.0,
                4.0,
            ));
        }
        let width = if n == 1 { 2.0 } else { 1.5 };
        clip.add(Shape::line(curve(n, speed), Stroke::new(width, pal.info)));
    }
    for n in 1..=all {
        if let Some(w) = set.working(&set.pipes[0].1, n, speed, false) {
            let dot = at(w.flow_m3h, w.head_m);
            p.circle(dot, 4.0, pal.info, Stroke::new(1.0, pal.sunken));
            let words = if n == 1 {
                "1 pump".to_owned()
            } else {
                format!("{n} pumps")
            };
            text(
                dot + vec2(6.0, -4.0),
                Align2::LEFT_BOTTOM,
                words,
                pal.text_primary,
            );
        }
    }
    if let Some((q, h)) = live {
        let dot = at(q.min(most_q), h.min(most_h));
        p.circle(dot, 5.0, pal.success, Stroke::new(1.5, pal.text_strong));
        text(
            dot + vec2(8.0, 4.0),
            Align2::LEFT_TOP,
            "now".into(),
            pal.success,
        );
    }
    response.on_hover_text(format!(
        "Blue: the pumps. Yellow: the pipe {} and {}",
        set.pipes[0].0, set.pipes[1].0
    ));
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_axis_gets_a_few_round_steps() {
        for (most, want) in [
            (45.0, 10.0),
            (18.2, 5.0),
            (7.0, 1.0),
            (260.0, 50.0),
            (0.9, 0.2),
        ] {
            let got = super::tick(most);
            assert!((got - want).abs() < 1e-9, "{most}: {got}");
        }
    }
}
