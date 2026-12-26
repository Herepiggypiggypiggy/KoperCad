//! The Simulate progress bar and the residual sparkline.

use eframe::egui;
use novo_cfd::{Fidelity, Progress};
use novo_theme::tokens as t;

/// Residual the bar counts as "done" for a level that has not flagged
/// convergence yet.
const TARGET: f64 = 1e-4;
/// Most residuals kept for the sparkline.
const KEEP: usize = 400;

/// Adds the worst residual of `p` to the sparkline history (log10).
pub(in crate::app) fn push(history: &mut Vec<f64>, p: &Progress) {
    let r = p.residuals.max();
    if r.is_finite() && r > 0.0 {
        history.push(r.log10());
        if history.len() > KEEP {
            history.remove(0);
        }
    }
}

/// How far the whole run is, 0 to 1: finished levels count in full, the
/// running one by how far its residual has fallen towards [`TARGET`].
pub(in crate::app) fn fraction(levels: &[Fidelity], p: &Progress) -> f32 {
    let n = levels.len().max(1) as f64;
    let at = levels.iter().position(|f| *f == p.fidelity).unwrap_or(0) as f64;
    let within = if p.converged {
        1.0
    } else {
        let r = p.residuals.max();
        let by_residual = if r.is_finite() && r > 0.0 {
            (-r.log10() / -TARGET.log10()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        // A level ends at the latest at its wall-clock budget, so the time spent is a floor for
        // how far it is: a residual that sits still for a minute no longer reads as 7 %. Held
        // under 0.97 because a level that is not steady yet may also end early or exactly then.
        by_residual.max(by_time(p.fidelity, p.elapsed_s))
    };
    (((at + within) / n) as f32).clamp(0.0, 1.0)
}

/// The share of a level's wall-clock budget spent, at most 0.97; 0 where the level has no budget.
fn by_time(fidelity: Fidelity, elapsed_s: f64) -> f64 {
    novo_cfd::cabinet::Tuning::default()
        .level(fidelity)
        .and_then(|l| l.max_wall)
        .map_or(0.0, |w| (elapsed_s / w.as_secs_f64().max(1.0)).clamp(0.0, 0.97))
}

pub(in crate::app) fn label(p: &Progress, secs: f64) -> String {
    label_at(p.fidelity, p.iteration, secs)
}

/// The same line for a level that has not reported yet (iteration 0).
pub(in crate::app) fn label_at(fidelity: Fidelity, iteration: usize, secs: f64) -> String {
    format!("{} · it {iteration} · {secs:.0} s", fidelity.label())
}

/// Before the first iteration reports: the solver names the stage it is in
/// (planning the grid, meshing, building the flow model).
pub(in crate::app) fn preparing_label(phase: &str, secs: f64) -> String {
    if phase.is_empty() {
        format!("setting up · {secs:.0} s")
    } else {
        format!("{} · {secs:.0} s", phase.to_lowercase())
    }
}

/// Points of the sparkline in a `w` by `h` box: oldest left, lowest
/// residual at the bottom.
pub(in crate::app) fn spark_points(history: &[f64], w: f32, h: f32) -> Vec<(f32, f32)> {
    if history.len() < 2 {
        return Vec::new();
    }
    let hi = history.iter().cloned().fold(f64::MIN, f64::max);
    let lo = history.iter().cloned().fold(f64::MAX, f64::min);
    let span = (hi - lo).max(1e-9);
    let last = (history.len() - 1) as f32;
    history
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let y = ((v - lo) / span) as f32;
            (w * i as f32 / last, h * (1.0 - y))
        })
        .collect()
}

pub(in crate::app) fn sparkline(ui: &mut egui::Ui, history: &[f64]) {
    let size = egui::vec2(90.0, 16.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pts: Vec<egui::Pos2> = spark_points(history, size.x, size.y)
        .into_iter()
        .map(|(x, y)| rect.min + egui::vec2(x, y))
        .collect();
    if pts.len() >= 2 {
        ui.painter().add(egui::Shape::line(
            pts,
            egui::Stroke::new(1.2, t::TEXT_MUTED),
        ));
    }
    resp.on_hover_text("Residual of the running level (log scale); falling means converging");
}
