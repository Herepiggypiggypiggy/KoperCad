//! The key for the Heat layer in the 3D view: the temperature scale with
//! units, and what each other heat layer on screen means.

use eframe::egui;
use novo_heatview::range::{self, Range};
use novo_theme::heat;

use crate::app::heat::flow::FlowMode;
use crate::app::heat::three_d::Heat3d;

const BAR_LEN: f32 = 150.0;
const BAR_H: f32 = 10.0;
/// Room under the bar for the degree labels, and either side for the end ones.
const LABEL_H: f32 = 16.0;
const TICK_PAD: f32 = 12.0;
const STEPS: usize = 48;
/// Least room between two degree labels on the bar: a three-digit label at the
/// small font is about 20 px wide.
const TICK_GAP: f32 = 26.0;

/// The lines of text under the scale, one per layer that needs explaining.
pub(crate) fn notes(h: &Heat3d, range: Range, top_speed: f32, top_flux: f32) -> Vec<String> {
    let mut out = Vec::new();
    if h.slice && h.flow.mode != FlowMode::SpeedMap {
        out.push(String::from(
            "Slice: darker squares are device bodies the plane cuts, at their own temperature",
        ));
    }
    if h.iso {
        let level = range.lo + f64::from(h.iso_at) * (range.hi - range.lo);
        out.push(format!("Shell: air at {level:.0} °C"));
    }
    if let Some(note) = crate::app::heat::flow::note(&h.flow, top_speed) {
        out.push(note);
    }
    if h.cloud {
        out.push(String::from(
            "Cloud: air at ambient is clear; colour and opacity run from ambient to the hot end of the air (its own scale, above). Hotter air turns white-hot and more solid. Same density from every side; a model, not a measurement",
        ));
    }
    if h.heat_flow.draws_air() || h.heat_flow.draws_map() {
        out.push(format!(
            "Heat flow (orange): up to {top_flux:.0} W/m², the heat the air carries away, no radiation"
        ));
    }
    if h.heat_flow.draws_solids() {
        out.push(String::from(
            "Arrows in solids: heat conducted through plate, rails and devices (-k grad T), longer is more",
        ));
    }
    if h.cloud && h.cloud_moves {
        out.push(String::from(
            "Moving cloud: the solved air flow carries the heat from cold air (a model, not a second solve)",
        ));
    }
    if h.devices {
        out.push(String::from("Device bodies: air in front, same scale"));
    }
    out
}

/// Is there anything coloured by temperature on screen.
pub(crate) fn wanted(h: &Heat3d) -> bool {
    (h.slice && h.flow.mode != FlowMode::SpeedMap) || h.iso || h.devices || h.cloud
}

/// Draws the key inside the Heat strip above the view: a colour bar with
/// degree ticks, then one note per active layer. It sits in the strip's own
/// row (wrapping with it), so it can never cover a panel.
pub(crate) fn strip(
    ui: &mut egui::Ui,
    h: &Heat3d,
    range: Range,
    cloud_range: Range,
    wall_range: Option<Range>,
    top_speed: f32,
    top_flux: f32,
) {
    let notes = notes(h, range, top_speed, top_flux);
    if !wanted(h) && notes.is_empty() && h.flow.mode == FlowMode::Off && wall_range.is_none() {
        return;
    }
    // Own rows under the controls: a note that wrapped beside the bar broke
    // off at the strip's left edge on a 1366 px screen.
    ui.end_row();
    // The two colour bars share a row when the strip is wide enough (it wraps
    // them when not): the strip takes less of a small window.
    // The cloud has its own key, so it alone does not need the shared one.
    if (h.slice && h.flow.mode != FlowMode::SpeedMap) || h.iso || h.devices {
        scale(ui, range, "°C  Temperature");
    }
    if let Some(walls) = wall_range {
        // The walls' own scale, fitted to the wall temperatures.
        let side = if h.outside {
            "Walls outside"
        } else {
            "Walls inside"
        };
        scale(ui, walls, &format!("°C  {side} (estimate)"));
    }
    if h.cloud {
        // The cloud's own scale: ambient to the hot end of the air.
        scale(ui, cloud_range, "°C  Cloud (air)");
    }
    if h.flow.mode != FlowMode::Off {
        crate::app::heat::flow::legend(ui, &h.flow, top_speed);
    }
    if (h.heat_flow.draws_air() || h.heat_flow.draws_map()) && top_flux > 0.0 {
        crate::app::heat::flow::flux_legend(ui, top_flux);
    }
    if wanted(h) || h.flow.mode != FlowMode::Off || h.cloud || h.carry || wall_range.is_some() {
        ui.end_row();
    }
}

/// The "?" of the Heat strip: what each active layer means, one paragraph per
/// layer. The strip itself shows only the colour keys.
pub(crate) fn help(
    ui: &mut egui::Ui,
    h: &Heat3d,
    range: Range,
    top_speed: f32,
    top_flux: f32,
    extra: &[&str],
) {
    let mut notes = notes(h, range, top_speed, top_flux);
    notes.extend(extra.iter().map(|e| (*e).to_owned()));
    if !notes.is_empty() {
        crate::app::window_help::mark(ui, &notes.join("\n\n"));
    }
}

/// The colour bar with degree ticks.
fn scale(ui: &mut egui::Ui, range: Range, title: &str) {
    // Bar and title are one widget, so a wrapping row never puts a title under
    // the next bar.
    let galley = ui.painter().layout_no_wrap(
        title.to_owned(),
        egui::TextStyle::Small.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    let bar_width = BAR_LEN + 2.0 * TICK_PAD;
    let gap = ui.spacing().item_spacing.x;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(bar_width + gap + galley.size().x, BAR_H + LABEL_H),
        egui::Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title));
    response
        .on_hover_text("Air temperature in °C; the slice, shell and device colours use this scale");
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.min.x + TICK_PAD, rect.min.y),
        egui::vec2(BAR_LEN, BAR_H),
    );
    let painter = ui.painter();
    let step = BAR_LEN / STEPS as f32;
    for i in 0..STEPS {
        let [r, g, b] = heat::ramp((i as f32 + 0.5) / STEPS as f32);
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(bar.min.x + i as f32 * step, bar.min.y),
                egui::vec2(step + 0.5, BAR_H),
            ),
            0.0,
            // ui-lint: allow colour-literal (a colour computed from the heat ramp or a result value)
            egui::Color32::from_rgb(r, g, b),
        );
    }
    for (frac, v) in tick_marks(range) {
        let x = bar.min.x + frac * BAR_LEN;
        painter.line_segment(
            [egui::pos2(x, bar.max.y), egui::pos2(x, bar.max.y + 3.0)],
            egui::Stroke::new(1.0, crate::theme::ui_palette().text_secondary),
        );
        painter.text(
            egui::pos2(x, bar.max.y + 4.0),
            egui::Align2::CENTER_TOP,
            format!("{v:.0}"),
            egui::FontId::proportional(10.0),
            crate::theme::ui_palette().text_secondary,
        );
    }
    let at = egui::pos2(
        rect.min.x + bar_width + gap,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(at, galley, ui.visuals().text_color());
}

/// The ticks of the scale as (position 0 to 1 along the bar, degrees), only
/// those that fit on the bar. A wide range (a 285 °C cabinet) takes round
/// steps of 20, 50 or 100 degrees so the labels never print over each other.
pub(crate) fn tick_marks(range: Range) -> Vec<(f32, f64)> {
    let span = range.hi - range.lo;
    let mut ticks = range::ticks(range);
    if span.is_finite() && span > 0.0 {
        let base = if span < 30.0 { 5.0 } else { 10.0 };
        let room = |step: f64| step / span * f64::from(BAR_LEN) >= f64::from(TICK_GAP);
        if let Some(step) = [base, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0]
            .into_iter()
            .find(|&s| s >= base && room(s))
        {
            ticks = range::levels(range, step);
        }
    }
    ticks
        .into_iter()
        .map(|v| (range.t(v), v))
        .filter(|(f, _)| (0.0..=1.0).contains(f))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_layers_on_screen_get_a_note() {
        let range = Range { lo: 20.0, hi: 60.0 };
        let off = Heat3d {
            slice: false,
            iso: false,
            lines: false,
            devices: false,
            ..Heat3d::default()
        };
        assert!(notes(&off, range, 0.4, 0.0).is_empty());
        let mut all = Heat3d {
            slice: true,
            iso: true,
            iso_at: 0.5,
            devices: true,
            ..off
        };
        all.set_flow(FlowMode::Streamlines);
        let n = notes(&all, range, 0.5, 0.0);
        assert_eq!(n.len(), 4);
        assert!(n[0].contains("Slice") && n[0].contains("device bodies"));
        assert!(n[1].contains("40 °C"));
        assert!(n[2].contains("0.5 m/s") && n[2].contains("model"));
    }

    #[test]
    fn cloud_and_heat_flow_each_get_a_note_that_says_what_they_leave_out() {
        let h = Heat3d {
            slice: false,
            cloud: true,
            carry: true,
            heat_flow: crate::app::heat::modes::HeatFlowMode::Air,
            ..Heat3d::default()
        };
        let n = notes(&h, Range { lo: 20.0, hi: 60.0 }, 0.0, 850.0);
        assert_eq!(n.len(), 2);
        assert!(n[0].contains("Cloud"));
        assert!(n[1].contains("850 W/m²") && n[1].contains("no radiation"));
        assert!(wanted(&h));
    }

    #[test]
    fn ticks_stay_on_the_bar_and_rise_with_temperature() {
        let t = tick_marks(Range { lo: 20.0, hi: 60.0 });
        assert!(t.len() >= 2);
        assert!(t.iter().all(|(f, _)| (0.0..=1.0).contains(f)));
        assert!(t.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1));
    }

    #[test]
    fn a_hot_range_keeps_its_labels_apart() {
        for hi in [60.0, 120.0, 200.0, 285.0, 600.0] {
            let t = tick_marks(Range { lo: 20.0, hi });
            assert!(t.len() >= 2, "hi {hi}");
            assert!(
                t.windows(2)
                    .all(|w| (w[1].0 - w[0].0) * BAR_LEN >= TICK_GAP - 0.01),
                "hi {hi}: {t:?}"
            );
        }
    }

    #[test]
    fn nothing_coloured_means_no_key() {
        let mut h = Heat3d {
            slice: false,
            iso: false,
            devices: false,
            ..Heat3d::default()
        };
        h.set_flow(FlowMode::Streamlines);
        assert!(!wanted(&h));
        // A speed map replaces the temperature slice, so no temperature key.
        let mut map = Heat3d::default();
        assert!(wanted(&map));
        map.set_flow(FlowMode::SpeedMap);
        assert!(!wanted(&map));
    }
}
