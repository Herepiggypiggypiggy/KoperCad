//! The door and depth side panel of the Cabinet canvas (Pro Panel gap
//! analysis, R2): the inside size and door of the enclosure as a form, the
//! depth and door-swing checks as lines, and a top view with the devices'
//! depth and the arc of the open door. All maths is `novo_layout::enclosure`.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, vec2};
use novo_layout::enclosure::{
    DEFAULT_DOOR_ANGLE_DEG, Door, DoorReport, Enclosure, Hinge, MIN_DOOR_GAP_MM,
};
use novo_layout::state::CabinetLayout;
use novo_theme::kit::DragUi as _;
use novo_theme::tokens;

use crate::app::cabinet::Ask;
use crate::theme;

/// What the form starts with when an enclosure has no inside size yet.
const DEFAULT_DEPTH_MM: f64 = 250.0;
const DEFAULT_SETBACK_MM: f64 = 20.0;
/// Height of the top view drawing, in points.
const TOP_VIEW_HEIGHT: f32 = 280.0;

/// The form values, edited freely until Apply.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Draft {
    width: f64,
    height: f64,
    depth: f64,
    setback: f64,
    door: bool,
    hinge: Hinge,
    angle: f64,
    inner: f64,
    front: Option<f64>,
    hinge_side: Option<f64>,
}

impl Draft {
    fn new(enclosure: Option<&Enclosure>, layout: &CabinetLayout) -> Draft {
        match enclosure {
            Some(e) => {
                let door = e.door.unwrap_or_default();
                Draft {
                    width: e.width,
                    height: e.height,
                    depth: e.depth,
                    setback: e.plate_setback,
                    door: e.door.is_some(),
                    hinge: door.hinge,
                    angle: door.max_angle,
                    inner: door.inner_depth,
                    front: e.front_clearance,
                    hinge_side: e.hinge_side_clearance,
                }
            }
            None => Draft {
                width: layout.plate.width,
                height: layout.plate.height,
                depth: DEFAULT_DEPTH_MM,
                setback: DEFAULT_SETBACK_MM,
                door: true,
                hinge: Hinge::Left,
                angle: DEFAULT_DOOR_ANGLE_DEG,
                inner: 0.0,
                front: None,
                hinge_side: None,
            },
        }
    }

    fn enclosure(&self) -> Enclosure {
        Enclosure {
            width: self.width,
            height: self.height,
            depth: self.depth,
            plate_setback: self.setback,
            door: self.door.then_some(Door {
                hinge: self.hinge,
                max_angle: self.angle,
                inner_depth: self.inner,
            }),
            front_clearance: self.front,
            hinge_side_clearance: self.hinge_side,
        }
    }
}

/// The form with the model value it was filled from, to follow undo and
/// changes made elsewhere.
#[derive(Debug, Default)]
pub(in crate::app) struct DoorState {
    draft: Option<Draft>,
    source: Option<Option<Enclosure>>,
    /// The plate size the form last saw: while no enclosure is stored the
    /// inside size is the plate's, so it follows when the plate changes.
    plate: Option<(f64, f64)>,
    /// Scroll the inspector to the form (`"cabinet.door"`) or to Apply
    /// (`"cabinet.door.apply"`) the next time the section is drawn: the
    /// form sits below the plate fields and can start out of view.
    pub(in crate::app) reveal: Option<&'static str>,
    /// Wall thickness stored on the structure, set by the caller each frame.
    pub(in crate::app) stored_wall: Option<f64>,
    /// The wall thickness shown in the form.
    wall: f64,
    wall_source: Option<f64>,
}

fn mm(ui: &mut egui::Ui, value: &mut f64, max: f64) -> egui::Response {
    ui.add_drag(
        egui::DragValue::new(value)
            .speed(5.0)
            .range(0.0..=max)
            .suffix(" mm"),
    )
}

/// A value that may be unknown: a check box and, when known, the number.
fn known(ui: &mut egui::Ui, value: &mut Option<f64>) {
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *value = on.then_some(value.unwrap_or(0.0));
        }
        if let Some(v) = value {
            mm(ui, v, 20_000.0);
        } else {
            ui.weak("unknown");
        }
    });
}

fn paint_color(c: novo_canvas::Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3])
}

impl DoorState {
    /// Brings the form up to date with the layout: refilled when the stored
    /// enclosure changed, and following the plate while none is stored.
    fn sync(&mut self, layout: &CabinetLayout) {
        let plate = (layout.plate.width, layout.plate.height);
        if let (None, Some(old), Some(draft)) = (&layout.enclosure, self.plate, self.draft.as_mut())
            && old != plate
            && (draft.width, draft.height) == old
        {
            (draft.width, draft.height) = plate;
        }
        self.plate = Some(plate);
        if self.source.as_ref() != Some(&layout.enclosure) || self.draft.is_none() {
            self.draft = Some(Draft::new(layout.enclosure.as_ref(), layout));
            self.source = Some(layout.enclosure);
        }
    }

    /// The panel for the shown layout. Returns the enclosure to store when
    /// Apply was pressed.
    pub(in crate::app) fn show(
        &mut self,
        ui: &mut egui::Ui,
        layout: &CabinetLayout,
        tag_of: &impl Fn(u64) -> String,
    ) -> Option<Ask> {
        self.sync(layout);
        if self.wall_source != self.stored_wall || self.wall <= 0.0 {
            self.wall = self
                .stored_wall
                .unwrap_or(novo_thermal::bridge::DEFAULT_WALL_MM);
            self.wall_source = self.stored_wall;
        }
        let draft = self.draft.as_mut()?;
        let mut ask = None;
        let mut wall_ask = None;
        let top = ui.cursor().left_top();

        if layout.enclosure.is_none() {
            ui.weak("Not stored");
            crate::app::window_help::add(
                ui.ctx(),
                "Not stored yet: the inside size follows the plate until you apply it.",
            );
        }
        crate::app::window_help::add(
            ui.ctx(),
            "Depth and door swing are checked against these. The plate is taken as centred.",
        );
        // Apply sits above the fields: at 1366x768 a button below the form
        // was out of sight and nothing was stored.
        let changed = layout.enclosure != Some(draft.enclosure());
        let valid = draft.width > 0.0 && draft.height > 0.0 && draft.depth > 0.0;
        let apply = ui
            .add_enabled(changed && valid, egui::Button::new("Apply"))
            .on_disabled_hover_text(if valid {
                "Nothing changed"
            } else {
                "Width, height and depth are needed"
            });
        crate::app::cabinet::bar::note_ctx(ui.ctx(), "cabinet.door.apply", "Apply", &apply);
        if apply.clicked() {
            ask = Some(Ask::SetEnclosure(draft.enclosure()));
        }
        // What is wrong stands above the fields: below the form it was off the card at
        // 1366x768 (R2B32-4).
        if let (Some(e), Some(report)) = (layout.enclosure.as_ref(), layout.door_report()) {
            for (bad, text) in sentences(e, &report, tag_of) {
                if bad {
                    line(ui, bad, text);
                }
            }
        }
        ui.add_space(4.0);
        let grid = egui::Grid::new("cabinet_door_form")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Inside width");
                mm(ui, &mut draft.width, 10_000.0);
                ui.end_row();
                ui.label("Inside height");
                mm(ui, &mut draft.height, 10_000.0);
                ui.end_row();
                ui.label("Inside depth");
                let depth = mm(ui, &mut draft.depth, 5_000.0);
                crate::app::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "cabinet.door.depth",
                    "Inside depth",
                    &depth,
                );
                ui.end_row();
                ui.label("Wall thickness");
                let wall = ui.add_drag(
                    egui::DragValue::new(&mut self.wall)
                        .speed(0.5)
                        .range(0.5..=50.0)
                        .suffix(" mm"),
                );
                if wall.drag_stopped() || (wall.lost_focus() && wall.changed()) {
                    wall_ask = Some(self.wall);
                }
                ui.end_row();
                ui.label("Plate setback");
                mm(ui, &mut draft.setback, 1_000.0);
                ui.end_row();
                ui.label("Door");
                ui.checkbox(&mut draft.door, "has a door");
                ui.end_row();
                if draft.door {
                    ui.label("Hinge");
                    egui::ComboBox::from_id_salt("cabinet_hinge")
                        .selected_text(draft.hinge.as_str())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut draft.hinge, Hinge::Left, "left");
                            ui.selectable_value(&mut draft.hinge, Hinge::Right, "right");
                        });
                    ui.end_row();
                    ui.label("Opens to");
                    ui.add_drag(
                        egui::DragValue::new(&mut draft.angle)
                            .speed(1.0)
                            .range(0.0..=180.0)
                            .suffix(" °"),
                    );
                    ui.end_row();
                    ui.label("On the door");
                    mm(ui, &mut draft.inner, 500.0);
                    ui.end_row();
                    ui.label("Free in front");
                    known(ui, &mut draft.front);
                    ui.end_row();
                    ui.label("Free at hinge");
                    known(ui, &mut draft.hinge_side);
                    ui.end_row();
                }
            });
        if ask.is_none() {
            ask = wall_ask.map(Ask::SetWall);
        }
        let grid_bottom = grid.response.rect.right_bottom();
        match self.reveal.take() {
            Some("cabinet.door.apply") => {
                ui.scroll_to_rect(apply.rect, Some(egui::Align::Center));
            }
            Some(_) => {
                let form = Rect::from_min_max(top, grid_bottom);
                ui.scroll_to_rect(form, Some(egui::Align::Min));
            }
            None => {}
        }
        ui.separator();

        match (layout.enclosure.as_ref(), layout.door_report()) {
            (Some(e), Some(report)) => {
                report_lines(ui, e, &report, tag_of);
                if let Some(swing) = layout.swing_report() {
                    for (bad, text) in swing_sentences(&swing, tag_of) {
                        line(ui, bad, text);
                    }
                }
                for text in &layout.opening_problems {
                    line(ui, true, text.clone());
                }
                ui.add_space(6.0);
                top_view(ui, e, layout, &report, tag_of);
            }
            _ => {
                for text in &layout.opening_problems {
                    line(ui, true, text.clone());
                }
                crate::app::window_help::add(
                    ui.ctx(),
                    "Set the inside size to see the top view and the checks.",
                );
            }
        }
        let card =
            egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top()));
        crate::app::cabinet::bar::note_rect_in(ui, "cabinet.door", "Door and depth", card, false);
        ask
    }
}

fn line(ui: &mut egui::Ui, bad: bool, text: String) {
    // Results stay on the card, problems in the error colour and fine ones
    // weak; only explanations go behind the "?".
    let style = theme::cabinet_style();
    let color = if bad {
        paint_color(style.error)
    } else {
        ui.visuals().weak_text_color()
    };
    ui.label(egui::RichText::new(text).color(color));
}

/// The report as sentences, problems first.
pub(in crate::app) fn sentences(
    e: &Enclosure,
    report: &DoorReport,
    tag_of: &impl Fn(u64) -> String,
) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    if report.plate_too_big {
        out.push((true, "The mounting plate is bigger than the inside.".into()));
    }
    for (id, over) in &report.too_deep {
        out.push((
            true,
            format!(
                "{} is {over:.0} mm too deep: the door cannot close.",
                tag_of(*id)
            ),
        ));
    }
    for (id, gap) in &report.tight {
        out.push((
            true,
            format!(
                "{} leaves {gap:.0} mm to the door (at least {MIN_DOOR_GAP_MM:.0} mm).",
                tag_of(*id)
            ),
        ));
    }
    if let Some(swing) = report.swing {
        let need = format!("The open door needs {:.0} mm in front", swing.front);
        match (report.front_short, e.front_clearance) {
            (Some(short), Some(free)) => out.push((
                true,
                format!("{need}, {free:.0} mm are free ({short:.0} mm short)."),
            )),
            _ => out.push((false, format!("{need}."))),
        }
        if swing.hinge_side > 0.0 {
            let need = format!("It also needs {:.0} mm beside the hinge", swing.hinge_side);
            match (report.hinge_side_short, e.hinge_side_clearance) {
                (Some(short), Some(free)) => out.push((
                    true,
                    format!("{need}, {free:.0} mm are free ({short:.0} mm short)."),
                )),
                _ => out.push((false, format!("{need}."))),
            }
        }
    }
    if !report.unknown_depth.is_empty() {
        out.push((
            false,
            format!(
                "{} no depth in their part and {} not checked.",
                if report.unknown_depth.len() == 1 {
                    "1 placed device has".to_owned()
                } else {
                    format!("{} placed devices have", report.unknown_depth.len())
                },
                if report.unknown_depth.len() == 1 {
                    "is"
                } else {
                    "are"
                }
            ),
        ));
    }
    if report.is_clean() && report.unknown_depth.is_empty() {
        out.push((
            false,
            format!(
                "Every placed device fits behind the door ({:.0} mm usable depth).",
                e.usable_depth()
            ),
        ));
    }
    out
}

/// The door swing sweep as sentences: one per touch, or one line saying the
/// devices on the door clear everything. Nothing when no device is on the door.
pub(in crate::app) fn swing_sentences(
    report: &novo_layout::swing::SwingReport,
    tag_of: &impl Fn(u64) -> String,
) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = report
        .hits
        .iter()
        .map(|h| (true, h.message(tag_of)))
        .collect();
    for id in &report.unknown_depth {
        out.push((
            false,
            format!(
                "{} on the door has no depth and was not swept.",
                tag_of(*id)
            ),
        ));
    }
    if report.swept > 0 && !report.unchecked_plate.is_empty() {
        out.push((
            false,
            format!(
                "Not checked against the door devices: {} on the plate without a depth.",
                report.unchecked_plate.len()
            ),
        ));
    }
    if report.hits.is_empty() && report.swept > 0 && report.unchecked_plate.is_empty() {
        out.push((
            false,
            format!(
                "Devices on the door clear everything up to {:.0} degrees.",
                report.max_angle_deg
            ),
        ));
    }
    out
}

fn report_lines(
    ui: &mut egui::Ui,
    e: &Enclosure,
    report: &DoorReport,
    tag_of: &impl Fn(u64) -> String,
) {
    // The problems are said above the form; here what is fine.
    for (bad, text) in sentences(e, report, tag_of) {
        if !bad {
            line(ui, bad, text);
        }
    }
}

/// Top view: back wall at the top, the door at the bottom, the plate, the
/// devices as bars as deep as their parts, and the arc of the open door.
/// Devices above each other fall on the same spot seen from the top, so the
/// ones with a problem are drawn last and named below the door.
fn top_view(
    ui: &mut egui::Ui,
    e: &Enclosure,
    layout: &CabinetLayout,
    report: &DoorReport,
    tag_of: &impl Fn(u64) -> String,
) {
    let style = theme::cabinet_style();
    let (error, warning) = (paint_color(style.error), paint_color(style.warning));
    let arc = e.arc(24);
    let (mut x0, mut x1) = (0.0f64, e.width);
    let mut y1 = e.depth;
    for (x, z) in &arc {
        x0 = x0.min(*x);
        x1 = x1.max(*x);
        y1 = y1.max(*z);
    }
    y1 = y1.max(e.depth + e.front_clearance.unwrap_or(0.0));
    let pad = 12.0;
    let width = ui.available_width();
    let (response, painter) =
        ui.allocate_painter(vec2(width, TOP_VIEW_HEIGHT), egui::Sense::hover());
    let mut area = response.rect.shrink(pad);
    // A line of its own for the word at the back wall.
    area.min.y += tokens::FONT_SMALL;
    let (sx, sy) = (
        f64::from(area.width()) / (x1 - x0),
        f64::from(area.height()) / y1,
    );
    let scale = sx.min(sy);
    let at = |x: f64, z: f64| -> Pos2 {
        Pos2::new(
            area.min.x + ((x - x0) * scale) as f32,
            area.min.y + (z * scale) as f32,
        )
    };
    let weak = ui.visuals().weak_text_color();
    let text = ui.visuals().text_color();
    let rect = |x: f64, z: f64, w: f64, d: f64| Rect::from_two_pos(at(x, z), at(x + w, z + d));

    // The inside, and the wall behind.
    painter.rect_stroke(
        rect(0.0, 0.0, e.width, e.depth),
        0.0,
        Stroke::new(1.0, weak),
        egui::StrokeKind::Inside,
    );
    painter.text(
        at(0.0, 0.0) + vec2(0.0, -2.0),
        egui::Align2::LEFT_BOTTOM,
        "back",
        egui::FontId::proportional(tokens::FONT_SMALL),
        weak,
    );

    // The plate and the devices on it.
    let left = e.plate_left(&layout.plate);
    painter.line_segment(
        [
            at(left, e.plate_setback),
            at(left + layout.plate.width, e.plate_setback),
        ],
        Stroke::new(2.0, text),
    );
    let usable = e.usable_depth();
    let severity = |id: u64| {
        if report.too_deep.iter().any(|(d, _)| *d == id) {
            2
        } else {
            u8::from(report.tight.iter().any(|(d, _)| *d == id))
        }
    };
    let mut drawn: Vec<_> = layout.placements.iter().collect();
    drawn.sort_by_key(|p| severity(p.id));
    // The bars to name: left edge to right edge on the screen, and colour.
    let mut named = Vec::new();
    for p in drawn {
        let f = p.footprint();
        let depth = layout.depths.get(&p.id).copied();
        let color = if report.too_deep.iter().any(|(id, _)| *id == p.id) {
            error
        } else if report.tight.iter().any(|(id, _)| *id == p.id) {
            warning
        } else {
            text
        };
        match depth {
            Some(d) => {
                let r = rect(left + f.x, e.plate_setback, f.w, d.min(usable + 40.0));
                painter.rect_filled(r, 0.0, color.gamma_multiply(0.25));
                if severity(p.id) > 0 {
                    named.push((tag_of(p.id), r, color));
                }
                // Not by colour alone: too deep is a thick outline, tight a
                // dashed one.
                if report.too_deep.iter().any(|(id, _)| *id == p.id) {
                    painter.rect_stroke(r, 0.0, Stroke::new(3.0, color), egui::StrokeKind::Inside);
                } else if report.tight.iter().any(|(id, _)| *id == p.id) {
                    painter.extend(Shape::dashed_line(
                        &[
                            r.left_top(),
                            r.right_top(),
                            r.right_bottom(),
                            r.left_bottom(),
                            r.left_top(),
                        ],
                        Stroke::new(1.5, color),
                        4.0,
                        3.0,
                    ));
                } else {
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
                }
            }
            None => {
                // No depth known: a stub, so the device is still seen.
                let r = rect(left + f.x, e.plate_setback, f.w, 3.0);
                painter.rect_filled(r, 0.0, weak);
            }
        }
    }

    // The names go under the door line, each a row further down when the one
    // before it is in the way.
    named.sort_by(|a, b| a.1.center().x.total_cmp(&b.1.center().x));
    let under = at(0.0, e.depth).y + 6.0;
    let mut taken: Vec<Rect> = Vec::new();
    for (tag, bar, color) in named {
        let galley =
            painter.layout_no_wrap(tag, egui::FontId::proportional(tokens::FONT_SMALL), color);
        let x = (bar.center().x - galley.size().x / 2.0).clamp(
            response.rect.left(),
            response.rect.right() - galley.size().x,
        );
        let mut spot = Rect::from_min_size(Pos2::new(x, under), galley.size());
        while taken.iter().any(|t| t.expand(2.0).intersects(spot)) {
            spot = spot.translate(vec2(0.0, spot.height() + 2.0));
        }
        painter.line_segment(
            [bar.center_bottom(), spot.center_top()],
            Stroke::new(1.0, color),
        );
        painter.rect_filled(spot, 0.0, ui.visuals().panel_fill);
        painter.galley(spot.min, galley, color);
        taken.push(spot);
    }

    // The door: closed, the arc of its free edge, and open.
    let Some(door) = e.door else {
        return;
    };
    painter.line_segment(
        [at(0.0, e.depth), at(e.width, e.depth)],
        Stroke::new(3.0, text),
    );
    let points: Vec<Pos2> = arc.iter().map(|(x, z)| at(*x, *z)).collect();
    let hx = match door.hinge {
        Hinge::Left => 0.0,
        Hinge::Right => e.width,
    };
    painter.extend(Shape::dashed_line(
        &points,
        Stroke::new(1.0, weak),
        4.0,
        3.0,
    ));
    if let Some(tip) = points.last() {
        painter.line_segment([at(hx, e.depth), *tip], Stroke::new(2.0, weak));
    }
    painter.circle_filled(at(hx, e.depth), 3.0, text);

    // Free room in front, if known.
    if let Some(free) = e.front_clearance {
        let color = if report.front_short.is_some() {
            error
        } else {
            weak
        };
        let y = e.depth + free;
        painter.extend(Shape::dashed_line(
            &[at(x0, y), at(x1, y)],
            Stroke::new(1.0, color),
            3.0,
            3.0,
        ));
        painter.text(
            at(x0, y) + vec2(2.0, -2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("free {free:.0} mm"),
            egui::FontId::proportional(tokens::FONT_SMALL),
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_layout::Plate;

    fn layout(width: f64, height: f64) -> CabinetLayout {
        CabinetLayout::new(Plate {
            width,
            height,
            margin: 10.0,
        })
    }

    #[test]
    fn the_inside_size_follows_the_plate_until_an_enclosure_is_stored() {
        let mut state = DoorState::default();
        state.sync(&layout(600.0, 800.0));
        state.sync(&layout(1000.0, 1200.0));
        let draft = state.draft.as_ref().unwrap();
        assert_eq!((draft.width, draft.height), (1000.0, 1200.0));
    }

    #[test]
    fn a_size_typed_into_the_form_is_not_overwritten_by_a_plate_change() {
        let mut state = DoorState::default();
        state.sync(&layout(600.0, 800.0));
        state.draft.as_mut().unwrap().width = 700.0;
        state.sync(&layout(1000.0, 1200.0));
        let draft = state.draft.as_ref().unwrap();
        assert_eq!((draft.width, draft.height), (700.0, 800.0));
    }
}
