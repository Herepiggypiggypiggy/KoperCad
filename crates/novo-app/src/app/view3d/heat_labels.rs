//! Pinned labels on the hot devices of a finished heat result in the 3D
//! view: tag, surface temperature and the margin to the tightest limit, the
//! same reading as the badges of the 2D heat view. They sit on the front of
//! the device and follow the camera. Model values from the solver, not
//! measurements (the strip's Probe and the Heat panel say so).

use eframe::egui;
use glam::Vec3;
use novo_cfd::CfdSnapshot;
use novo_thermal::Status;
use novo_view3d::Scene;
use novo_view3d::scene::ItemKind;
use novo_view3d::widget::View3d;

use crate::app::heat::spots::Row;

/// Most labels pinned at once: the devices nearest or over their limit.
pub(in crate::app) const MOST: usize = 6;

/// What one label says.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Label {
    pub id: u64,
    pub text: String,
    pub status: Status,
}

fn text(r: &Row) -> String {
    // The margin may be to the air around the device, not to the surface
    // temperature printed beside it: say so.
    let limit = if r.air_limit { "air limit" } else { "limit" };
    match r.margin_k {
        // A margin, not a temperature rise: say which side of the limit it is.
        // Over its limit by less than the label's rounding still reads as over.
        Some(m) if m < 0.0 && m > -0.5 => {
            format!("{}  {:.0} °C · just over limit", r.tag, r.surface_c)
        }
        Some(m) if m.abs() < 0.5 => format!("{}  {:.0} °C · at its limit", r.tag, r.surface_c),
        Some(m) if m < 0.0 => format!("{}  {:.0} °C · {:.0} K over", r.tag, r.surface_c, -m),
        Some(m) => format!("{}  {:.0} °C · {m:.0} K under {limit}", r.tag, r.surface_c),
        None => format!("{}  {:.0} °C", r.tag, r.surface_c),
    }
}

/// The labels of a result, worst first: over their limit, then marginal,
/// then the hottest. Devices that give off no heat get none.
pub(in crate::app) fn labels(snap: &CfdSnapshot, tag_of: &dyn Fn(u64) -> String) -> Vec<Label> {
    crate::app::heat::spots::rows(snap, tag_of, MOST)
        .iter()
        .map(|r| Label {
            id: r.id,
            text: text(r),
            status: r.status,
        })
        .collect()
}

/// The triangle a status leads with: `Some(true)` red, `Some(false)` yellow.
fn cue(status: Status) -> Option<bool> {
    match status {
        Status::Over => Some(true),
        Status::Marginal => Some(false),
        Status::Ok | Status::NoLimit => None,
    }
}

/// Draws the labels over the 3D view. `dim` greys them while the result is
/// out of date or a new run is under way.
pub(in crate::app) fn paint(
    ui: &egui::Ui,
    view: &View3d,
    rect: egui::Rect,
    scene: &Scene,
    labels: &[Label],
    dim: bool,
) {
    let pal = crate::theme::ui_palette();
    let font = egui::FontId::proportional(12.0);
    let painter = ui.painter().with_clip_rect(rect);
    let mut placed: Vec<egui::Rect> = Vec::new();
    for l in labels {
        let Some(item) = scene
            .items
            .iter()
            .find(|i| i.id.kind == ItemKind::Device && i.id.raw == l.id)
        else {
            continue;
        };
        // The front face (the side away from the plate), in the middle.
        let front = scene
            .world_matrix(item)
            .transform_point3(Vec3::new(0.0, 0.0, item.size.z));
        let Some(at) = view.project(rect, scene, front) else {
            continue;
        };
        let colour = if dim {
            pal.text_secondary
        } else {
            match l.status {
                Status::Over => pal.error,
                Status::Marginal => pal.warning,
                Status::Ok => pal.success,
                Status::NoLimit => pal.text_secondary,
            }
        };
        let galley = painter.layout_no_wrap(l.text.clone(), font.clone(), pal.text_primary);
        // The colour is never the only cue: a device over its limit (red) or
        // marginal (yellow) leads with the problem triangle.
        let cue = if dim { None } else { cue(l.status) };
        let lead = if cue.is_some() {
            crate::app::view3d::flags::SIZE + 4.0
        } else {
            0.0
        };
        let size = galley.size() + egui::vec2(12.0 + lead, 6.0);
        let chip = free_spot(egui::Rect::from_center_size(at, size), &placed, rect);
        placed.push(chip);
        painter.rect(
            chip,
            4.0,
            pal.raised.gamma_multiply(0.92),
            egui::Stroke::new(1.5, colour),
            egui::StrokeKind::Inside,
        );
        if let Some(red) = cue {
            novo_theme::widgets::flag_triangle(
                &painter,
                egui::pos2(
                    chip.min.x + 6.0 + crate::app::view3d::flags::SIZE * 0.5,
                    chip.center().y,
                ),
                crate::app::view3d::flags::SIZE,
                red,
                false,
                pal,
            );
        }
        painter.galley(
            chip.min + egui::vec2(6.0 + lead, 3.0),
            galley,
            pal.text_primary,
        );
    }
    note_chips(ui.ctx(), placed);
}

/// Where a label goes: labels of devices that lie close together step down
/// instead of covering each other, and step up where the view ends below.
fn free_spot(chip: egui::Rect, placed: &[egui::Rect], view: egui::Rect) -> egui::Rect {
    let step = egui::vec2(0.0, chip.height() + 2.0);
    let free = |c: egui::Rect| !placed.iter().any(|p| p.intersects(c));
    let down = std::iter::successors(Some(chip), |c| Some(c.translate(step)))
        .take_while(|c| *c == chip || c.max.y <= view.max.y);
    let up = std::iter::successors(Some(chip.translate(-step)), |c| Some(c.translate(-step)))
        .take_while(|c| c.min.y >= view.min.y);
    down.chain(up).find(|c| free(*c)).unwrap_or(chip)
}

fn chips_id() -> egui::Id {
    egui::Id::new("view3d_heat_label_chips")
}

/// Remembers where this frame's labels sit, so the problem triangles (drawn by
/// `flags`) can stay off their text.
fn note_chips(ctx: &egui::Context, chips: Vec<egui::Rect>) {
    let frame = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(chips_id(), (frame, chips)));
}

/// The label chips drawn in the last frame or two; empty when none were.
pub(in crate::app) fn recent_chips(ctx: &egui::Context) -> Vec<egui::Rect> {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, Vec<egui::Rect>)>(chips_id()))
        .filter(|(frame, _)| now.saturating_sub(*frame) <= 2)
        .map(|(_, chips)| chips)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::heat::three_d_tests::snapshot;
    use novo_layout::Rect;
    use novo_thermal::DeviceResult;

    fn dev(id: u64, surface: f64, loss: f64, status: Status, margin: Option<f64>) -> DeviceResult {
        DeviceResult {
            id,
            footprint: Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            loss_w: loss,
            surface_c: surface,
            air_c: surface - 5.0,
            h_w_m2k: 8.0,
            plate_share: 0.2,
            surface_band_c: (surface, surface),
            air_band_c: (surface, surface),
            rated_max_ambient_c: None,
            rated_max_surface_c: None,
            margin_k: margin,
            margin_pessimistic_k: margin,
            status,
        }
    }

    fn tag(id: u64) -> String {
        format!("-F{id}")
    }

    #[test]
    fn labels_at_the_foot_of_the_view_step_up_instead_of_covering_each_other() {
        let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
        let chip = egui::Rect::from_min_size(egui::pos2(10.0, 275.0), egui::vec2(100.0, 20.0));
        let mut placed: Vec<egui::Rect> = Vec::new();
        for _ in 0..4 {
            let spot = free_spot(chip, &placed, view);
            assert!(placed.iter().all(|p| !p.intersects(spot)), "{spot:?}");
            assert!(view.contains_rect(spot), "{spot:?}");
            placed.push(spot);
        }
        assert_eq!(placed[1].min.y, 253.0);
    }

    #[test]
    fn a_label_reads_like_the_2d_badge_with_the_margin_signed() {
        let mut s = snapshot();
        s.devices = vec![
            dev(1, 57.0, 5.0, Status::Ok, Some(8.0)),
            dev(2, 91.0, 5.0, Status::Over, Some(-3.0)),
            dev(3, 40.0, 5.0, Status::NoLimit, None),
            dev(4, 60.0, 5.0, Status::Ok, Some(0.2)),
            dev(5, 70.0, 5.0, Status::Over, Some(-0.2)),
        ];
        let l = labels(&s, &tag);
        // Under half a kelvin neither side is claimed.
        assert!(l.iter().any(|l| l.text == "-F4  60 °C · at its limit"));
        assert_eq!(l[0].text, "-F2  91 °C · 3 K over");
        assert_eq!(l[0].status, Status::Over);
        assert!(l.iter().any(|l| l.text == "-F1  57 °C · 8 K under limit"));
        assert!(l.iter().any(|l| l.text == "-F3  40 °C"));
        // Just over still says over, in the Over colour.
        let over = l.iter().find(|l| l.text == "-F5  70 °C · just over limit");
        assert_eq!(over.map(|l| l.status), Some(Status::Over));
    }

    #[test]
    fn a_margin_to_the_air_limit_says_so_beside_the_surface_temperature() {
        let mut s = snapshot();
        let mut d = dev(1, 52.0, 5.0, Status::Ok, Some(13.0));
        // Air 47 C against a rated ambient of 60 C: 13 K, whatever the surface does.
        d.rated_max_ambient_c = Some(60.0);
        s.devices = vec![d];
        let l = labels(&s, &tag);
        assert_eq!(l[0].text, "-F1  52 °C · 13 K under air limit");
        // A tighter surface limit takes the margin back to "limit".
        let mut d = dev(1, 52.0, 5.0, Status::Ok, Some(3.0));
        d.rated_max_ambient_c = Some(60.0);
        d.rated_max_surface_c = Some(55.0);
        s.devices = vec![d];
        assert_eq!(labels(&s, &tag)[0].text, "-F1  52 °C · 3 K under limit");
    }

    #[test]
    fn over_is_red_marginal_is_yellow_and_the_rest_have_no_triangle() {
        assert_eq!(cue(Status::Over), Some(true));
        assert_eq!(cue(Status::Marginal), Some(false));
        assert_eq!(cue(Status::Ok), None);
        assert_eq!(cue(Status::NoLimit), None);
    }

    #[test]
    fn only_the_worst_few_devices_are_pinned_and_idle_ones_never() {
        let mut s = snapshot();
        s.devices = (1..=10)
            .map(|i| dev(i, 40.0 + i as f64, 5.0, Status::Ok, Some(30.0)))
            .collect();
        s.devices.push(dev(99, 120.0, 0.0, Status::Ok, None));
        let l = labels(&s, &tag);
        assert_eq!(l.len(), MOST);
        assert!(l.iter().all(|x| x.id != 99));
        assert_eq!(l[0].id, 10, "the hottest comes first within a status");
    }
}
