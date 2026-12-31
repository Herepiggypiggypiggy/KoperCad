//! The parts of a device you can work or watch on the cabinet plate and door:
//! a breaker's lever, a push button's cap, an emergency stop, a selector and a
//! pilot lamp's lens, drawn on the device's footprint in the live view.

use std::collections::BTreeMap;

use eframe::egui;
use novo_core::{Project, SymbolId};

use super::{LiveView, Operator};
use crate::app::NovoApp;

/// What the pointer did on the plate's controls in one frame.
#[derive(Default)]
pub(in crate::app) struct PlateInput {
    pressed: Option<(SymbolId, usize)>,
    clicked: Option<(SymbolId, usize, bool)>,
}

/// The kind of control a device carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ControlKind {
    Lever,
    Button,
    EStop,
    Selector,
}

impl ControlKind {
    fn of(op: &Operator) -> Self {
        match op.kind {
            "breaker" => Self::Lever,
            "push button" => Self::Button,
            "emergency stop" => Self::EStop,
            _ => Self::Selector,
        }
    }
}

/// Where the control sits on a device drawn in `at`: under its tag, sized to
/// the device. `None` when the device is too small to hold one.
pub(in crate::app) fn control_rect(at: egui::Rect) -> Option<egui::Rect> {
    let side = (at.width() * 0.6).min(at.height() * 0.3).min(44.0);
    (side >= 9.0).then(|| {
        egui::Rect::from_center_size(
            egui::pos2(at.center().x, at.top() + at.height() * 0.73),
            egui::Vec2::splat(side),
        )
    })
}

/// The colour of a pilot lamp's lens, from the name the drawing gives it.
fn lens_colour(name: &str) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match name {
        "red" => p.error,
        "green" => p.success,
        "yellow" | "amber" | "orange" => p.warning,
        "blue" => p.info,
        _ => p.text_strong,
    }
}

fn paint_lever(painter: &egui::Painter, at: egui::Rect, off: bool, tripped: bool) {
    let p = crate::theme::ui_palette();
    let slot = at.shrink2(egui::vec2(at.width() * 0.22, 0.0));
    painter.rect_filled(slot, 3.0, p.sunken);
    painter.rect_stroke(
        slot,
        3.0,
        egui::Stroke::new(1.0, p.border_control),
        egui::StrokeKind::Inside,
    );
    // Up is on, down is off; a tripped handle stands in the middle.
    let h = slot.height() * 0.45;
    let top = if tripped {
        slot.center().y - h * 0.5
    } else if off {
        slot.bottom() - h - 2.0
    } else {
        slot.top() + 2.0
    };
    let handle = egui::Rect::from_min_size(
        egui::pos2(slot.left() + 2.0, top),
        egui::vec2(slot.width() - 4.0, h),
    );
    let colour = if tripped {
        p.error
    } else if off {
        p.text_tertiary
    } else {
        p.text_strong
    };
    painter.rect_filled(handle, 2.0, colour);
}

fn paint_button(painter: &egui::Painter, at: egui::Rect, cap: egui::Color32, pressed: bool) {
    let p = crate::theme::ui_palette();
    let c = at.center();
    let r = at.width() * 0.5;
    painter.circle_filled(c, r, p.sunken);
    painter.circle_stroke(c, r, egui::Stroke::new(1.5, p.border_control));
    // Pressed in: the cap sinks, so it is smaller, darker and ringed.
    let inner = if pressed { r * 0.58 } else { r * 0.76 };
    let colour = if pressed {
        cap.gamma_multiply(0.6)
    } else {
        cap
    };
    painter.circle_filled(c, inner, colour);
    if pressed {
        painter.circle_stroke(c, r * 0.8, egui::Stroke::new(1.5, p.accent));
    }
}

fn paint_selector(painter: &egui::Painter, at: egui::Rect, operated: bool) {
    let p = crate::theme::ui_palette();
    let c = at.center();
    let r = at.width() * 0.5;
    painter.circle_filled(c, r, p.sunken);
    painter.circle_stroke(c, r, egui::Stroke::new(1.5, p.border_control));
    let angle = if operated { 45.0_f32 } else { -45.0 }.to_radians();
    let dir = egui::vec2(angle.sin(), -angle.cos()) * r * 0.85;
    let colour = if operated { p.success } else { p.text_strong };
    painter.line_segment([c - dir * 0.6, c + dir], egui::Stroke::new(3.5, colour));
}

fn paint_lamp(painter: &egui::Painter, at: egui::Rect, colour: egui::Color32, lit: bool) {
    let p = crate::theme::ui_palette();
    let c = at.center();
    let r = at.width() * 0.45;
    if lit {
        // The glow round a lit lens.
        for (grow, a) in [(1.9, 0.10), (1.55, 0.18), (1.25, 0.30)] {
            painter.circle_filled(c, r * grow, colour.gamma_multiply(a));
        }
        painter.circle_filled(c, r, colour);
        painter.circle_filled(
            c - egui::vec2(r, r) * 0.3,
            r * 0.25,
            p.text_strong.gamma_multiply(0.7),
        );
    } else {
        painter.circle_filled(c, r, colour.gamma_multiply(0.22));
    }
    painter.circle_stroke(c, r, egui::Stroke::new(1.5, p.border_control));
}

impl LiveView {
    /// Draws the controls of the devices shown at `places` (device id and
    /// screen rectangle) and takes what the pointer does on them.
    pub(in crate::app) fn plate_controls(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        places: &[(u64, egui::Rect)],
    ) {
        let poles = self
            .solved_parts()
            .map_or_else(|| self.poles.clone(), |(_, poles)| poles);
        let operators = self.cabinet.operators(project, &poles);
        let by_device: BTreeMap<u64, &Operator> = operators
            .iter()
            .filter_map(|op| {
                let device = project.symbol(op.symbol).and_then(|s| s.device())?;
                Some((device.raw(), op))
            })
            .collect();
        let mut input = PlateInput::default();
        for &(id, at) in places {
            let Some(rect) = control_rect(at) else {
                continue;
            };
            let painter = ui.painter_at(ui.clip_rect());
            if let Some((colour, lit)) = self.cabinet.parts.lamps.get(&id) {
                paint_lamp(&painter, rect, lens_colour(colour), *lit);
                continue;
            }
            let Some(op) = by_device.get(&id) else {
                continue;
            };
            let tripped = self.tripped_guard(project, op.symbol).is_some();
            // Above the canvas, so a press on the control works it instead
            // of dragging the device.
            let response = ui.interact(
                rect,
                egui::Id::new(("live_plate_control", id)),
                egui::Sense::click_and_drag(),
            );
            match ControlKind::of(op) {
                ControlKind::Lever => paint_lever(&painter, rect, op.active, tripped),
                ControlKind::Button => {
                    let cap = project
                        .symbol(op.symbol)
                        .and_then(|s| novo_sim::lamp_color(project, s))
                        .map_or(crate::theme::ui_palette().text_secondary, |c| {
                            lens_colour(&c)
                        });
                    paint_button(&painter, rect, cap, op.active);
                }
                ControlKind::EStop => {
                    paint_button(&painter, rect, crate::theme::ui_palette().error, op.active);
                }
                ControlKind::Selector => paint_selector(&painter, rect, op.active),
            }
            if response.hovered() {
                painter.rect_stroke(
                    rect.expand(3.0),
                    4.0,
                    egui::Stroke::new(1.5, crate::theme::ui_palette().accent),
                    egui::StrokeKind::Outside,
                );
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let action = if tripped {
                "Reset and switch on"
            } else {
                op.action
            };
            let response = response.on_hover_text(format!(
                "{} · {} · {}\n{action}",
                op.label,
                op.kind,
                if tripped { "tripped" } else { op.state },
            ));
            if op.momentary {
                if response.is_pointer_button_down_on() || response.clicked() {
                    input.pressed = Some((op.symbol, 0));
                }
            } else if response.clicked() {
                input.clicked = Some((op.symbol, 0, true));
            }
        }
        self.cabinet.input = input;
    }
}

impl NovoApp {
    /// Works what the pointer did on the plate's controls. Called after the
    /// cabinet or 3D view is drawn, once per view.
    pub(in crate::app) fn live_plate_apply(&mut self, ctx: &egui::Context) {
        if !self.wb.live.on {
            return;
        }
        let input = std::mem::take(&mut self.wb.live.cabinet.input);
        // Also with nothing pressed: a button held on the plate is let go
        // here when no Live card is on screen to do it.
        self.live_hold(ctx, input.pressed, &std::collections::BTreeSet::new(), true);
        if let Some((symbol, group, together)) = input.clicked {
            self.live_pole_clicked(symbol, group, together);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_fits_under_the_tag_and_small_devices_have_none() {
        let device = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(60.0, 120.0));
        let c = control_rect(device).unwrap();
        assert!(device.contains_rect(c));
        assert!(c.top() > device.center().y, "under the tag in the middle");
        let tiny = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(12.0, 20.0));
        assert_eq!(control_rect(tiny), None);
    }
}
