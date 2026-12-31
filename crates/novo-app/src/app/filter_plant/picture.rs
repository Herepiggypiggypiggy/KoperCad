//! The plant in section, and the pressure drop over time.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};

use super::{Bound, Drive, TREND_MIN, Watch, tokens};

/// A pipe through these points; blue while water runs in it.
fn pipe(p: &egui::Painter, points: &[Pos2], runs: bool) {
    let pal = crate::theme::ui_palette();
    let (width, ink) = if runs {
        (4.0, pal.info)
    } else {
        (3.0, pal.border_strong)
    };
    p.add(egui::Shape::line(points.to_vec(), Stroke::new(width, ink)));
}

/// A valve on a pipe: two triangles, filled while it is open.
fn valve(p: &egui::Painter, at: Pos2, upright: bool, open: f64) {
    let pal = crate::theme::ui_palette();
    let ink = if open > 0.0 {
        pal.success
    } else {
        pal.text_secondary
    };
    let fill = if open > 0.95 { ink } else { pal.sunken };
    let turn = |x: f32, y: f32| at + if upright { vec2(y, x) } else { vec2(x, y) };
    for side in [-1.0, 1.0] {
        p.add(egui::Shape::convex_polygon(
            vec![at, turn(side * 9.0, -6.0), turn(side * 9.0, 6.0)],
            fill,
            Stroke::new(1.5, ink),
        ));
    }
}

/// The plant: raw water in from the top left, clean water out at the bottom right; the backwash
/// comes from the bottom left and leaves to the drain at the top right.
pub(super) fn plant(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let f = &b.plant;
    let size = vec2(ui.available_width().max(320.0), 180.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let say = |at: Pos2, align: Align2, words: String, ink: Color32| {
        p.text(at, align, words, font.clone(), ink);
    };
    let area = rect.shrink(8.0);
    let x = |share: f32| area.left() + share * area.width();
    let (top, bottom) = (area.top() + 26.0, area.bottom() - 30.0);
    let vessel = Rect::from_min_max(pos2(x(0.36), top - 12.0), pos2(x(0.56), bottom + 12.0));
    let middle = vessel.center().x;

    let washing = f.wash_m3h > 0.0;
    let down = f.flow_m3h > 0.0;
    let service = down && !f.rinsing;
    // The pipes first, so valves and vessels stand on them.
    pipe(&p, &[pos2(x(0.0), top), pos2(vessel.left(), top)], down);
    pipe(&p, &[pos2(vessel.right(), top), pos2(x(1.0), top)], washing);
    pipe(
        &p,
        &[pos2(x(0.0), bottom), pos2(vessel.left(), bottom)],
        washing,
    );
    let branch = x(0.63);
    pipe(
        &p,
        &[pos2(vessel.right(), bottom), pos2(branch, bottom)],
        down,
    );
    pipe(&p, &[pos2(branch, bottom), pos2(x(1.0), bottom)], service);
    pipe(&p, &[pos2(branch, bottom), pos2(branch, top)], f.rinsing);
    if f.rinsing {
        pipe(&p, &[pos2(branch, top), pos2(x(1.0), top)], true);
    }

    // The vessel with its bed: browner with dirt, higher while the backwash lifts it.
    let lifted = washing && f.is_lifted();
    p.rect_filled(vessel, 10.0, pal.panel);
    if down || washing {
        p.rect_filled(vessel, 10.0, pal.info.gamma_multiply(0.25));
    }
    let bed_top = vessel.bottom() - vessel.height() * if lifted { 0.78 } else { 0.62 };
    let bed = Rect::from_min_max(
        pos2(vessel.left(), bed_top),
        pos2(vessel.right(), vessel.bottom()),
    );
    let load = f.load().clamp(0.0, 1.0) as f32;
    let thin = if lifted { 0.6 } else { 1.0 };
    p.rect_filled(
        bed,
        10.0,
        pal.warning.gamma_multiply((0.18 + 0.5 * load) * thin),
    );
    p.rect_stroke(
        vessel,
        10.0,
        Stroke::new(2.0, pal.border_strong),
        egui::StrokeKind::Inside,
    );
    say(
        pos2(middle, vessel.top() + 5.0),
        Align2::CENTER_TOP,
        format!("{:.1} kPa", f.drop_kpa),
        if f.holds(Watch::FilterDirty) {
            pal.warning
        } else {
            pal.text_strong
        },
    );
    say(
        bed.center(),
        Align2::CENTER_CENTER,
        if lifted {
            "bed lifted".to_owned()
        } else {
            format!("{:.0} % full", f.load() * 100.0)
        },
        pal.text_strong,
    );

    // The valves, each with its tag and how far it is open.
    let state = |drive: Drive, i: usize| {
        let open = f.valves[i];
        let ink = if open > 0.0 {
            pal.success
        } else {
            pal.text_primary
        };
        (format!("{} {:.0} %", b.tag(drive), open * 100.0), ink)
    };
    let raw = pos2(x(0.22), top);
    valve(&p, raw, false, f.valves[0]);
    let (words, ink) = state(Drive::RawValve, 0);
    say(raw + vec2(0.0, 9.0), Align2::CENTER_TOP, words, ink);
    let wash = pos2(x(0.26), bottom);
    valve(&p, wash, false, f.valves[1]);
    let (words, ink) = state(Drive::WashValve, 1);
    say(wash + vec2(0.0, -9.0), Align2::CENTER_BOTTOM, words, ink);
    let rinse = pos2(branch, (top + bottom) / 2.0);
    valve(&p, rinse, true, f.valves[2]);
    let (words, ink) = state(Drive::RinseValve, 2);
    say(rinse + vec2(10.0, 0.0), Align2::LEFT_CENTER, words, ink);

    // The backwash pump, on its pipe.
    let pump = pos2(x(0.09), bottom);
    let ink = if washing {
        pal.success
    } else {
        pal.text_secondary
    };
    p.circle(pump, 9.0, pal.panel, Stroke::new(1.5, ink));
    p.add(egui::Shape::convex_polygon(
        vec![
            pump + vec2(-4.0, -6.0),
            pump + vec2(8.0, 0.0),
            pump + vec2(-4.0, 6.0),
        ],
        ink,
        Stroke::NONE,
    ));
    say(
        pump + vec2(0.0, -12.0),
        Align2::CENTER_BOTTOM,
        b.tag(Drive::WashPump).to_owned(),
        pal.text_primary,
    );

    // The UV reactor in the clean water, and the dosing tank above it.
    if f.spec.uv {
        let lamp = Rect::from_center_size(pos2(x(0.93), bottom), vec2(46.0, 20.0));
        let ready = f.holds(Watch::UvReady);
        let ink = if ready {
            pal.success
        } else if f.lamp_s > 0.0 {
            pal.warning
        } else {
            pal.text_secondary
        };
        p.rect(
            lamp,
            4.0,
            pal.panel,
            Stroke::new(1.5, ink),
            egui::StrokeKind::Inside,
        );
        say(
            lamp.center(),
            Align2::CENTER_CENTER,
            b.tag(Drive::UvLamp).to_owned(),
            ink,
        );
        let words = if ready {
            "UV ready"
        } else if f.lamp_s > 0.0 {
            "UV warms up"
        } else {
            "UV off"
        };
        say(
            // The lamp sits at the right edge: centred, "UV warms up" lost its last letter.
            pos2(lamp.right(), lamp.top() - 2.0),
            Align2::RIGHT_BOTTOM,
            words.to_owned(),
            ink,
        );
    }
    if !f.spec.dosing_lph.is_empty() {
        let tank = Rect::from_min_max(pos2(x(0.8), top + 14.0), pos2(x(0.98), top + 54.0));
        let inlet = x(0.83);
        pipe(
            &p,
            &[pos2(inlet, tank.bottom()), pos2(inlet, bottom)],
            f.dosing_lph.iter().any(|q| *q > 0.0),
        );
        say(
            pos2(inlet + 6.0, tank.bottom() + 4.0),
            Align2::LEFT_TOP,
            format!("{} {}", b.tag(Drive::Dosing1), b.tag(Drive::Dosing2)),
            pal.text_primary,
        );
        let share = (f.tank_l / f.spec.tank_l).clamp(0.0, 1.0) as f32;
        let level = tank.bottom() - share * tank.height();
        p.rect_filled(
            Rect::from_min_max(pos2(tank.left(), level), tank.max),
            0.0,
            pal.info.gamma_multiply(0.45),
        );
        p.rect_stroke(
            tank,
            0.0,
            Stroke::new(1.5, pal.border_strong),
            egui::StrokeKind::Inside,
        );
        let empty = !f.holds(Watch::TankLevel);
        say(
            tank.center(),
            Align2::CENTER_CENTER,
            format!("{:.0} l", f.tank_l),
            if empty { pal.warning } else { pal.text_strong },
        );
    }

    let dim = pal.text_secondary;
    say(area.left_top(), Align2::LEFT_TOP, "Raw water".into(), dim);
    say(area.right_top(), Align2::RIGHT_TOP, "Drain".into(), dim);
    say(
        area.left_bottom(),
        Align2::LEFT_BOTTOM,
        "Backwash water".into(),
        dim,
    );
    say(
        area.right_bottom(),
        Align2::RIGHT_BOTTOM,
        "Clean water".into(),
        dim,
    );
    response.on_hover_text(format!(
        "Sand filter of {:.2} m² with {:.1} m of {} mm sand. The bar in the vessel is the bed; its \
colour deepens with the dirt it holds.",
        f.spec.area_m2, f.spec.bed_m, f.spec.grain_mm
    ));
}

/// The pressure drop over time, with what the switch is set to.
pub(super) fn trend(ui: &mut egui::Ui, b: &Bound) {
    let pal = crate::theme::ui_palette();
    let size = vec2(ui.available_width().max(320.0), 64.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, pal.sunken);
    let font = egui::FontId::proportional(tokens::FONT_SMALL);
    let mut plot = rect.shrink(6.0);
    plot.max.x -= 74.0;
    let dirty = b.plant.spec.dirty_kpa;
    let y =
        |kpa: f64| plot.bottom() - (kpa / (1.25 * dirty)).clamp(0.0, 1.0) as f32 * plot.height();
    p.hline(
        plot.x_range(),
        y(dirty),
        Stroke::new(1.0, pal.warning.gamma_multiply(0.6)),
    );
    p.text(
        pos2(plot.right() + 4.0, y(dirty)),
        Align2::LEFT_CENTER,
        format!("dirty {dirty:.0} kPa"),
        font.clone(),
        pal.warning,
    );
    p.add(b.trend.line((b.plant.time_s, b.plant.drop_kpa), plot, y));
    p.text(
        rect.right_bottom() - vec2(6.0, 2.0),
        Align2::RIGHT_BOTTOM,
        format!("last {TREND_MIN:.0} min"),
        font,
        pal.text_secondary,
    );
}
