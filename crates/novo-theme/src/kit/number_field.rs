//! NumberField: drag to change, type to set, Esc reverts, the unit sits
//! outside the editable text, an invalid value is outlined and says why.

use std::ops::RangeInclusive;

use egui::text::{CCursor, CCursorRange};
use egui::{Color32, DragValue, Frame, Margin, Response, RichText, Stroke, TextEdit, Ui, Widget};

use crate::{Palette, radius, space};

/// Why `value` is not acceptable for `range`, if it is not. The same words
/// are the outline's tooltip.
pub fn number_message(value: f64, range: &RangeInclusive<f64>, unit: &str) -> Option<String> {
    let unit = if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    if !value.is_finite() {
        Some("Not a number".to_owned())
    } else if value < *range.start() {
        Some(format!("At least {}{unit}", range.start()))
    } else if value > *range.end() {
        Some(format!("At most {}{unit}", range.end()))
    } else {
        None
    }
}

/// A number with its unit: `ui.add(NumberField::new(&mut v).unit("mm"))`.
pub struct NumberField<'a> {
    value: &'a mut f64,
    unit: &'a str,
    range: RangeInclusive<f64>,
    step: f64,
    decimals: usize,
    width: f32,
    error: Option<String>,
    saved_on_leaving: Option<egui::Id>,
}

impl<'a> NumberField<'a> {
    pub fn new(value: &'a mut f64) -> Self {
        Self {
            value,
            unit: "",
            range: f64::NEG_INFINITY..=f64::INFINITY,
            step: 0.1,
            decimals: 2,
            width: 96.0,
            error: None,
            saved_on_leaving: None,
        }
    }

    /// The unit, shown after the number and never inside the text being edited.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// Smallest and largest accepted value, from the model.
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }

    /// How much one point of dragging changes the value.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Most digits after the point that are shown.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// For a box that builds its number from the model every frame and saves it only once it is
    /// done with ([`number_committed`]): what was typed or dragged is kept until then, or the
    /// model's old number would overwrite it (PW-C-151). `owner` names the object the number
    /// belongs to, so that a number typed for one object never lands on another.
    pub fn saved_on_leaving(mut self, owner: impl egui::AsId) -> Self {
        self.saved_on_leaving = Some(egui::Id::new(owner));
        self
    }

    /// A reason from the model that the value is not acceptable; it outlines
    /// the field and becomes its tooltip.
    pub fn error(mut self, error: Option<String>) -> Self {
        self.error = error;
        self
    }
}

impl Widget for NumberField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui);
        let message = self
            .error
            .clone()
            .or_else(|| number_message(*self.value, &self.range, self.unit));
        let outline = if message.is_some() {
            p.error
        } else {
            p.border_control
        };
        let height = ui.spacing().interact_size.y;
        let frame = Frame::new()
            .fill(p.sunken)
            .stroke(Stroke::new(1.0, outline))
            .corner_radius(radius::CONTROL)
            .inner_margin(Margin::symmetric(space::M as i8, 0));
        let given = *self.value;
        let inner = frame.show(ui, |ui| {
            ui.set_width(self.width);
            ui.set_min_height(height - 2.0);
            // Not `horizontal_centered`: it takes all the height there is (PW-A-025).
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                let widgets = &mut ui.visuals_mut().widgets;
                for w in [
                    &mut widgets.inactive,
                    &mut widgets.hovered,
                    &mut widgets.active,
                    &mut widgets.open,
                ] {
                    w.weak_bg_fill = Color32::TRANSPARENT;
                    w.bg_fill = Color32::TRANSPARENT;
                    w.bg_stroke = Stroke::NONE;
                }
                ui.style_mut().override_text_style = Some(egui::TextStyle::Monospace);
                let held = self
                    .saved_on_leaving
                    .map(|owner| ui.next_auto_id().with(("held", owner)));
                let waiting = held.and_then(|h| ui.data(|d| d.get_temp::<(f64, f64)>(h)));
                // Escape gives the edit up: the caller's own number stays.
                let given_up = ui.input(|i| i.key_pressed(egui::Key::Escape));
                if let Some((was, typed)) = waiting
                    && was == given
                    && !given_up
                {
                    *self.value = typed;
                }
                let drag = ui.add(
                    DragValue::new(&mut *self.value)
                        .range(self.range.clone())
                        .clamp_existing_to_range(false)
                        .speed(self.step)
                        .max_decimals(self.decimals),
                );
                if let Some(held) = held {
                    if (drag.has_focus() || drag.dragged()) && !given_up {
                        // The first number stays what the caller handed in when the edit began.
                        let was = waiting.map_or(given, |(was, _)| was);
                        ui.data_mut(|d| d.insert_temp(held, (was, *self.value)));
                    } else {
                        ui.data_mut(|d| d.remove::<(f64, f64)>(held));
                    }
                }
                if !self.unit.is_empty() {
                    ui.label(RichText::new(self.unit).color(p.text_secondary));
                }
                drag
            })
            .inner
        });
        let drag = inner.inner;
        reselect_on_click(ui.ctx(), &drag);
        let mut response = inner.response;
        // The frame is the field: a click on its padding or on the unit starts typing too,
        // not only a click on the digits (the scenarios 614391 and 614392 click the unit side).
        // Also while it is being typed in: a second or third click beside the digits left the
        // caret at the end, and typing appended (ledger row B7-47, "20.05").
        // `rect_contains_pointer` and not the bare position: a list lying over the field takes
        // its own clicks, and picking an entry put the cursor in the field behind (B7-1107).
        let on_frame_only = ui.input(|i| i.pointer.primary_released())
            && ui.rect_contains_pointer(response.rect)
            && !drag.contains_pointer()
            && !drag.dragged()
            && !drag.drag_stopped();
        if on_frame_only && ui.is_enabled() {
            drag.request_focus();
            select_all(ui.ctx(), drag.id);
        }
        if drag.changed() {
            response.mark_changed();
        }
        let done = drag.drag_stopped() || drag.lost_focus();
        ui.data_mut(|d| d.insert_temp(response.id.with("committed"), done));
        if drag.has_focus() || drag.dragged() {
            ui.painter().rect_stroke(
                response.rect,
                radius::CONTROL,
                Stroke::new(if p.high_contrast { 2.5 } else { 1.5 }, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        match message {
            Some(m) => response.on_hover_text(m),
            None => response,
        }
    }
}

/// A click into a number field that is already being typed in selects the
/// whole value again. It put the caret between the digits, so that typing
/// "100" over 250 after two slow clicks gave 250100, clamped to the maximum
/// (ledger row R2B32-5). A plain drag value gets the same through [`DragUi`].
fn reselect_on_click(ctx: &egui::Context, drag: &Response) {
    if drag.clicked() && drag.has_focus() {
        select_all(ctx, drag.id);
    }
}

fn select_all(ctx: &egui::Context, id: egui::Id) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(0),
        CCursor::new(usize::MAX),
    )));
    state.store(ctx, id);
}

/// `ui.add_drag(...)` in place of `ui.add(...)` for a drag value that is not
/// a [`NumberField`], so a click into it replaces the value here too.
pub trait DragUi {
    fn add_drag(&mut self, drag: DragValue<'_>) -> Response;
}

impl DragUi for Ui {
    fn add_drag(&mut self, drag: DragValue<'_>) -> Response {
        let response = self.add(drag);
        reselect_on_click(self.ctx(), &response);
        response
    }
}

/// Whether the user finished editing the [`NumberField`] that gave `response`
/// this frame (let go of a drag or left the text). For values that are saved
/// once, as one undo step, instead of on every change.
pub fn number_committed(ui: &Ui, response: &Response) -> bool {
    ui.data(|d| d.get_temp::<bool>(response.id.with("committed")))
        .unwrap_or(false)
}

/// A whole-number field: [`NumberField`] over an integer, no decimals, step 1.
/// `value` keeps its own type (`u8`, `u32`, `i64`...) and stays inside `range`.
pub fn integer_field<T>(
    ui: &mut Ui,
    value: &mut T,
    unit: &str,
    range: RangeInclusive<T>,
) -> Response
where
    T: Copy + Into<i64> + TryFrom<i64>,
{
    integer_field_sized(ui, value, unit, range, None)
}

/// [`integer_field`] with a chosen width in points (`None` keeps the default).
pub fn integer_field_sized<T>(
    ui: &mut Ui,
    value: &mut T,
    unit: &str,
    range: RangeInclusive<T>,
    width: Option<f32>,
) -> Response
where
    T: Copy + Into<i64> + TryFrom<i64>,
{
    let mut v: f64 = (*value).into() as f64;
    let (lo, hi) = ((*range.start()).into() as f64, (*range.end()).into() as f64);
    let mut field = NumberField::new(&mut v)
        .unit(unit)
        .range(lo..=hi)
        .step(1.0)
        .decimals(0);
    if let Some(w) = width {
        field = field.width(w);
    }
    let response = ui.add(field);
    if response.changed() {
        let rounded = v.round().clamp(lo, hi) as i64;
        if let Ok(t) = T::try_from(rounded) {
            *value = t;
        }
    }
    response
}

/// A whole-number field over a `usize` (counts, rows, columns), inside `range`.
pub fn count_field(
    ui: &mut Ui,
    value: &mut usize,
    unit: &str,
    range: RangeInclusive<usize>,
) -> Response {
    let mut v = *value as f64;
    let (lo, hi) = (*range.start() as f64, *range.end() as f64);
    let response = ui.add(
        NumberField::new(&mut v)
            .unit(unit)
            .range(lo..=hi)
            .step(1.0)
            .decimals(0),
    );
    if response.changed() {
        *value = v.round().clamp(lo, hi) as usize;
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_names_the_bound_that_was_broken_with_the_unit() {
        let r = 1.0..=10.0;
        assert_eq!(number_message(5.0, &r, "mm"), None);
        assert_eq!(number_message(1.0, &r, "mm"), None);
        assert_eq!(number_message(10.0, &r, "mm"), None);
        assert_eq!(
            number_message(0.5, &r, "mm").as_deref(),
            Some("At least 1 mm")
        );
        assert_eq!(number_message(11.0, &r, "").as_deref(), Some("At most 10"));
        assert!(number_message(f64::NAN, &r, "mm").is_some());
    }

    #[test]
    fn an_integer_field_keeps_its_type_and_value_without_input() {
        let mut percent: u32 = 100;
        let mut margin: u8 = 10;
        super::super::headless(crate::ThemeChoice::Dark, |ui| {
            assert!(!integer_field(ui, &mut percent, "%", 10..=400).changed());
            assert!(!integer_field(ui, &mut margin, "mm", 0..=40).changed());
        });
        assert_eq!((percent, margin), (100, 10));
    }

    /// Types 75 into a box that saves on leaving, over 50, ending with `key`. With `switch`, the
    /// box shows another object, also at 50, from the frame that key is pressed. Returns both.
    fn type_and_leave(key: egui::Key, switch: bool) -> [f64; 2] {
        let ctx = egui::Context::default();
        crate::apply_with(&ctx, crate::ThemeChoice::Dark, crate::Density::ALL[0]);
        let mut models = [50.0, 50.0];
        let mut field = egui::Rect::NOTHING;
        let mut frame = |events: Vec<egui::Event>, field: &mut egui::Rect, shown: usize| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let mut value = models[shown];
                let r = ui.add(
                    NumberField::new(&mut value)
                        .decimals(0)
                        .saved_on_leaving(shown),
                );
                *field = r.rect;
                if number_committed(ui, &r) && value != models[shown] {
                    models[shown] = value;
                }
            });
            out.textures_delta.clear();
        };
        frame(vec![], &mut field, 0);
        frame(vec![], &mut field, 0);
        let pos = field.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)], &mut field, 0);
        frame(vec![button(true)], &mut field, 0);
        frame(vec![button(false)], &mut field, 0);
        frame(vec![], &mut field, 0);
        for typed in ["7", "5"] {
            frame(vec![egui::Event::Text(typed.to_owned())], &mut field, 0);
            frame(vec![], &mut field, 0);
        }
        let shown = usize::from(switch);
        if !switch {
            frame(
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                &mut field,
                shown,
            );
        }
        if switch {
            // Leaving by a click on a list that shows the other object.
            let away = field.center() + egui::vec2(0.0, 200.0);
            let click = |pressed| egui::Event::PointerButton {
                pos: away,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(away)], &mut field, 0);
            frame(vec![click(true)], &mut field, shown);
            frame(vec![click(false)], &mut field, shown);
        }
        frame(vec![], &mut field, shown);
        frame(vec![], &mut field, shown);
        models
    }

    /// The floor plan and frame boxes build their number from the model every frame and save it
    /// only when the field is done with. What was typed has to survive until then (PW-C-151).
    #[test]
    fn a_number_saved_on_leaving_keeps_what_was_typed() {
        assert_eq!(type_and_leave(egui::Key::Enter, false), [75.0, 50.0]);
    }

    #[test]
    fn escape_leaves_the_number_as_it_was() {
        assert_eq!(type_and_leave(egui::Key::Escape, false), [50.0, 50.0]);
    }

    #[test]
    fn a_number_typed_for_one_object_never_lands_on_another() {
        assert_eq!(type_and_leave(egui::Key::Enter, true)[1], 50.0);
    }

    /// Picking from a list that lies over a field must not start typing in the field.
    #[test]
    fn a_click_on_something_lying_over_the_field_leaves_the_field_alone() {
        let ctx = egui::Context::default();
        crate::apply_with(&ctx, crate::ThemeChoice::Dark, crate::Density::ALL[0]);
        let mut v = 6.0;
        let mut field = egui::Rect::NOTHING;
        let mut frame = |events: Vec<egui::Event>, field: &mut egui::Rect| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                *field = ui.add(NumberField::new(&mut v).unit("kW")).rect;
                egui::Area::new(egui::Id::new("list"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(field.min)
                    .show(ui.ctx(), |ui| {
                        let _ = ui.add_sized(field.size(), egui::Button::new("Star-delta"));
                    });
            });
            out.textures_delta.clear();
        };
        frame(vec![], &mut field);
        frame(vec![], &mut field);
        let pos = egui::pos2(field.right() - 6.0, field.center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)], &mut field);
        frame(vec![button(true)], &mut field);
        frame(vec![button(false)], &mut field);
        frame(vec![], &mut field);
        assert_eq!(ctx.memory(|m| m.focused()), None);
    }

    #[test]
    fn a_click_on_the_unit_side_of_the_field_starts_typing() {
        let ctx = egui::Context::default();
        crate::apply_with(&ctx, crate::ThemeChoice::Dark, crate::Density::ALL[0]);
        let mut v = 35.0;
        let frame = |ctx: &egui::Context, events: Vec<egui::Event>, v: &mut f64| -> egui::Rect {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut rect = egui::Rect::NOTHING;
            let mut out = ctx.run_ui(input, |ui| {
                rect = ui
                    .add(NumberField::new(v).unit("°C").range(-20.0..=60.0))
                    .rect;
            });
            out.textures_delta.clear();
            rect
        };
        let rect = frame(&ctx, vec![], &mut v);
        // Near the right edge: the unit label and the padding, not the digits.
        let pos = egui::pos2(rect.right() - 6.0, rect.center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, vec![egui::Event::PointerMoved(pos)], &mut v);
        frame(&ctx, vec![button(true)], &mut v);
        frame(&ctx, vec![button(false)], &mut v);
        frame(&ctx, vec![], &mut v);
        assert!(
            ctx.memory(|m| m.focused()).is_some(),
            "the click focused nothing"
        );
        // Typing now replaces the text and Enter commits it.
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
            &mut v,
        );
        frame(&ctx, vec![egui::Event::Text("45".into())], &mut v);
        frame(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut v,
        );
        frame(&ctx, vec![], &mut v);
        assert_eq!(v, 45.0);
    }

    /// Ledger row R2B32-5: two slow clicks (not a double click) and then
    /// typing "100" appended to the old value and gave the maximum.
    #[test]
    fn a_second_click_in_the_field_still_replaces_the_whole_value() {
        let ctx = egui::Context::default();
        crate::apply_with(&ctx, crate::ThemeChoice::Dark, crate::Density::ALL[0]);
        let mut v = 250.0;
        let mut time = 0.0;
        // 0.2 s a frame: each click is a click, the two are no double click.
        let mut frame = |events: Vec<egui::Event>, v: &mut f64| -> egui::Rect {
            time += 0.2;
            let input = egui::RawInput {
                events,
                time: Some(time),
                ..Default::default()
            };
            let mut rect = egui::Rect::NOTHING;
            let mut out = ctx.run_ui(input, |ui| {
                rect = ui
                    .add(NumberField::new(v).unit("mm").range(0.0..=5000.0))
                    .rect;
            });
            out.textures_delta.clear();
            rect
        };
        let rect = frame(vec![], &mut v);
        let pos = egui::pos2(rect.left() + 14.0, rect.center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)], &mut v);
        for _ in 0..2 {
            frame(vec![button(true)], &mut v);
            frame(vec![button(false)], &mut v);
            frame(vec![], &mut v);
        }
        frame(vec![egui::Event::Text("100".into())], &mut v);
        frame(
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut v,
        );
        frame(vec![], &mut v);
        assert_eq!(v, 100.0);
    }

    /// Ledger row B7-47: a quick triple click and typing gave "20.05".
    #[test]
    fn a_triple_click_in_the_field_replaces_the_whole_value() {
        for x in [14.0, 40.0, 80.0] {
            let ctx = egui::Context::default();
            crate::apply_with(&ctx, crate::ThemeChoice::Dark, crate::Density::ALL[0]);
            let mut v = 20.0;
            let mut time = 0.0;
            let mut frame = |events: Vec<egui::Event>, v: &mut f64| -> egui::Rect {
                time += 0.02;
                let input = egui::RawInput {
                    events,
                    time: Some(time),
                    ..Default::default()
                };
                let mut rect = egui::Rect::NOTHING;
                let mut out = ctx.run_ui(input, |ui| {
                    rect = ui
                        .add(NumberField::new(v).range(0.0..=100.0).decimals(4))
                        .rect;
                });
                out.textures_delta.clear();
                rect
            };
            let rect = frame(vec![], &mut v);
            let pos = egui::pos2(rect.left() + x, rect.center().y);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos)], &mut v);
            for _ in 0..3 {
                frame(vec![button(true)], &mut v);
                frame(vec![button(false)], &mut v);
                frame(vec![], &mut v);
            }
            frame(vec![egui::Event::Text("5".into())], &mut v);
            frame(
                vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                &mut v,
            );
            frame(vec![], &mut v);
            assert_eq!(v, 5.0, "clicked at {x}");
        }
    }

    #[test]
    fn an_unbounded_field_accepts_any_finite_number() {
        let r = f64::NEG_INFINITY..=f64::INFINITY;
        assert_eq!(number_message(-1.0e9, &r, "A"), None);
        assert!(number_message(f64::INFINITY, &r, "A").is_some());
    }

    #[test]
    fn the_field_lays_out_and_leaves_the_value_alone_without_input() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            let mut v = 12.5;
            super::super::headless(theme, |ui| {
                let r = ui.add(NumberField::new(&mut v).unit("mm").range(0.0..=100.0));
                assert!(!r.changed());
                assert!(r.rect.width() >= 96.0);
            });
            assert_eq!(v, 12.5);
        }
    }
}

#[cfg(test)]
mod height_tests {
    use super::NumberField;

    #[test]
    fn a_number_field_in_a_tall_panel_is_one_row_high() {
        let ctx = egui::Context::default();
        crate::style::apply(&ctx);
        let mut value = 0.0;
        let mut height = (0.0, 0.0);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let r = ui.add(NumberField::new(&mut value).unit("ohm"));
            height = (r.rect.height(), ui.spacing().interact_size.y);
        });
        out.textures_delta.clear();
        assert!(height.0 <= height.1 + 4.0, "{height:?}");
    }
}
