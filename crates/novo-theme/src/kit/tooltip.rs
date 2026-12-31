//! The rich tooltip: a name, the key as a keycap, one line of help and, for
//! the tools whose action is hard to say in words, a small drawn picture
//! (docs/design/design-system.md section 4).
//!
//! The key is always the caller's live key from the keymap: the widget takes
//! it as text and never writes one of its own. Pictures are painted with
//! [`egui::Painter`] from the palette, so they follow dark, light and high
//! contrast and need no image files. Nothing animates.
//!
//! ```ignore
//! Tooltip::new("Connect")
//!     .key(keymap.shortcut_text("tool.connect").as_deref())
//!     .line("Click a pin, then another, to draw a wire")
//!     .picture(pictures::connect)
//!     .show(response);
//! ```

use egui::{Painter, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

use crate::Palette;
use crate::widgets::kbd;

/// Paints a small picture inside `Rect` in the colours of the theme.
pub type Picture = fn(&Painter, Rect, &Palette);

/// The size of a tooltip picture.
pub const PICTURE: Vec2 = Vec2::new(160.0, 64.0);
/// The widest a tooltip's text may get before it wraps.
pub const MAX_WIDTH: f32 = 260.0;

/// What a tooltip says. Build it, then [`Tooltip::show`] it on a response.
#[derive(Clone, Default)]
pub struct Tooltip {
    title: String,
    key: Option<String>,
    line: Option<String>,
    notes: Vec<String>,
    picture: Option<Picture>,
}

impl Tooltip {
    /// A tooltip named `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// The key that does the same, when there is one.
    pub fn key(mut self, key: Option<&str>) -> Self {
        self.key = key.filter(|k| !k.is_empty()).map(str::to_owned);
        self
    }

    /// The one line of help.
    pub fn line(mut self, line: impl Into<String>) -> Self {
        let line = line.into();
        self.line = (!line.is_empty()).then_some(line);
        self
    }

    /// An extra, quieter line: why the control is off, or what
    /// is waiting.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        let note = note.into();
        if !note.is_empty() {
            self.notes.push(note);
        }
        self
    }

    /// The small picture above the help line.
    pub fn picture(mut self, picture: Option<Picture>) -> Self {
        self.picture = picture;
        self
    }

    /// Reads the older one-string form `"Name · Key\nsentence\nnote"`: the
    /// first line is dropped when it only repeats `title` and `key`, the next
    /// line is the help line and any after it are notes.
    pub fn from_text(title: &str, key: Option<&str>, text: &str) -> Self {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty()).peekable();
        let head = match key {
            Some(key) => format!("{title} · {key}"),
            None => title.to_owned(),
        };
        if lines.peek().is_some_and(|l| *l == head || *l == title) {
            lines.next();
        }
        let mut tip = Self::new(title).key(key);
        if let Some(first) = lines.next() {
            tip = tip.line(first);
        }
        for rest in lines {
            tip = tip.note(rest);
        }
        tip
    }

    /// Draws the contents of the tooltip.
    pub fn contents(&self, ui: &mut Ui) {
        let p = Palette::of(ui);
        ui.set_max_width(MAX_WIDTH);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.title).strong().color(p.text_strong));
            if let Some(key) = &self.key {
                kbd(ui, key);
            }
        });
        if let Some(picture) = self.picture {
            let (rect, _) = ui.allocate_exact_size(PICTURE, Sense::hover());
            if ui.is_rect_visible(rect) {
                let painter = ui.painter().with_clip_rect(rect);
                painter.rect_filled(rect, 4, p.sunken);
                painter.rect_stroke(
                    rect,
                    4,
                    Stroke::new(1.0, p.border_subtle),
                    egui::StrokeKind::Inside,
                );
                picture(&painter, rect.shrink(8.0), p);
            }
        }
        if let Some(line) = &self.line {
            ui.label(RichText::new(line).color(p.text_primary));
        }
        for note in &self.notes {
            ui.label(RichText::new(note).color(p.text_secondary));
        }
    }

    /// Shows the tooltip while the pointer rests on `response`, enabled or
    /// not, and while the keyboard (Tab or an arrow key) stands on it.
    pub fn show(self, response: Response) -> Response {
        if keyboard_is_on(&response) && !response.hovered() {
            egui::Tooltip::for_widget(&response).show(|ui| self.contents(ui));
        }
        response.on_hover_ui(move |ui| self.contents(ui))
    }
}

/// Whether `response` got the keyboard by a key and no click came since. A
/// control that keeps the focus after a mouse click must not keep its tooltip
/// open.
fn keyboard_is_on(response: &Response) -> bool {
    let ctx = &response.ctx;
    let id = egui::Id::new("tooltip_keyboard_owner");
    let owner = ctx.data(|d| d.get_temp::<egui::Id>(id));
    if ctx.input(|i| i.pointer.any_pressed()) {
        ctx.data_mut(|d| d.remove::<egui::Id>(id));
        return false;
    }
    let by_key = ctx.input(|i| {
        [
            egui::Key::Tab,
            egui::Key::ArrowUp,
            egui::Key::ArrowDown,
            egui::Key::ArrowLeft,
            egui::Key::ArrowRight,
        ]
        .iter()
        .any(|k| i.key_pressed(*k))
    });
    if response.has_focus() && by_key {
        ctx.data_mut(|d| d.insert_temp(id, response.id));
        return true;
    }
    response.has_focus() && owner == Some(response.id)
}

/// The drawn pictures of the tools whose action is a gesture.
pub mod pictures {
    use super::*;
    use egui::{Pos2, pos2, vec2};

    fn at(r: Rect, x: f32, y: f32) -> Pos2 {
        pos2(r.left() + r.width() * x, r.top() + r.height() * y)
    }

    fn pin(painter: &Painter, c: Pos2, p: &Palette) {
        painter.circle_filled(c, 3.0, p.accent);
    }

    fn device(painter: &Painter, centre: Pos2, size: Vec2, color: egui::Color32) {
        painter.rect_stroke(
            Rect::from_center_size(centre, size),
            2,
            Stroke::new(1.5, color),
            egui::StrokeKind::Inside,
        );
    }

    fn arrow(painter: &Painter, tip: Pos2, color: egui::Color32) {
        painter.add(egui::Shape::convex_polygon(
            vec![
                tip,
                tip + vec2(0.0, 13.0),
                tip + vec2(3.5, 9.5),
                tip + vec2(9.0, 9.0),
            ],
            color,
            Stroke::NONE,
        ));
    }

    /// Two devices and the wire drawn from one pin to the other.
    pub fn connect(painter: &Painter, r: Rect, p: &Palette) {
        let size = vec2(24.0, 18.0);
        device(painter, at(r, 0.15, 0.3), size, p.text_secondary);
        device(painter, at(r, 0.85, 0.75), size, p.text_secondary);
        let from = at(r, 0.15, 0.3) + vec2(size.x / 2.0, 0.0);
        let to = at(r, 0.85, 0.75) - vec2(size.x / 2.0, 0.0);
        let mid = (from.x + to.x) / 2.0;
        painter.add(egui::Shape::line(
            vec![from, pos2(mid, from.y), pos2(mid, to.y), to],
            Stroke::new(2.0, p.accent),
        ));
        pin(painter, from, p);
        pin(painter, to, p);
    }

    /// A device that follows the pointer onto the page.
    pub fn place(painter: &Painter, r: Rect, p: &Palette) {
        let size = vec2(30.0, 26.0);
        device(painter, at(r, 0.2, 0.5), size, p.text_tertiary);
        let ghost = at(r, 0.68, 0.45);
        device(painter, ghost, size, p.accent);
        painter.line_segment(
            [at(r, 0.36, 0.5), at(r, 0.52, 0.47)],
            Stroke::new(1.5, p.text_secondary),
        );
        arrow(painter, ghost + vec2(8.0, 6.0), p.text_strong);
    }

    /// Two locations and the cable that runs between them.
    pub fn cable(painter: &Painter, r: Rect, p: &Palette) {
        for (x, color) in [(0.14, p.text_secondary), (0.86, p.text_secondary)] {
            device(painter, at(r, x, 0.5), vec2(30.0, 40.0), color);
        }
        let left = at(r, 0.14, 0.5).x + 15.0;
        let right = at(r, 0.86, 0.5).x - 15.0;
        for dy in [0.3, 0.5, 0.7] {
            let y = at(r, 0.0, dy).y;
            painter.line_segment(
                [pos2(left, y), pos2(right, y)],
                Stroke::new(1.5, p.text_primary),
            );
        }
        painter.add(egui::Shape::ellipse_stroke(
            at(r, 0.5, 0.5),
            vec2(8.0, 20.0),
            Stroke::new(1.5, p.accent),
        ));
    }

    fn elbow(painter: &Painter, r: Rect, p: &Palette, points: &[(f32, f32)]) {
        let at_each: Vec<Pos2> = points.iter().map(|&(x, y)| at(r, x, y)).collect();
        if let (Some(&from), Some(&to)) = (at_each.first(), at_each.last()) {
            pin(painter, from, p);
            pin(painter, to, p);
        }
        painter.add(egui::Shape::line(at_each, Stroke::new(2.0, p.accent)));
    }

    /// A wire that turns at right angles.
    pub fn wire_corners(painter: &Painter, r: Rect, p: &Palette) {
        elbow(
            painter,
            r,
            p,
            &[(0.12, 0.2), (0.55, 0.2), (0.55, 0.8), (0.88, 0.8)],
        );
    }

    /// A wire that runs at any angle.
    pub fn wire_lines(painter: &Painter, r: Rect, p: &Palette) {
        elbow(painter, r, p, &[(0.12, 0.2), (0.5, 0.45), (0.88, 0.8)]);
    }

    /// Two pins that touch, and the wire that joins them by itself.
    pub fn auto_connect(painter: &Painter, r: Rect, p: &Palette) {
        let size = vec2(26.0, 18.0);
        device(painter, at(r, 0.5, 0.2), size, p.text_secondary);
        device(painter, at(r, 0.5, 0.8), size, p.text_secondary);
        let from = at(r, 0.5, 0.2) + vec2(0.0, size.y / 2.0);
        let to = at(r, 0.5, 0.8) - vec2(0.0, size.y / 2.0);
        painter.line_segment([from, to], Stroke::new(2.0, p.accent));
        pin(painter, from, p);
        pin(painter, to, p);
    }

    fn rail_line(painter: &Painter, r: Rect, y: f32, color: egui::Color32) {
        painter.line_segment([at(r, 0.08, y), at(r, 0.92, y)], Stroke::new(2.0, color));
    }

    /// Devices set side by side on two rails.
    pub fn place_all(painter: &Painter, r: Rect, p: &Palette) {
        for (y, count) in [(0.28, 5), (0.76, 3)] {
            rail_line(painter, r, y, p.text_tertiary);
            for i in 0..count {
                let x = 0.18 + 0.15 * i as f32;
                device(painter, at(r, x, y), vec2(18.0, 20.0), p.accent);
            }
        }
    }

    /// Rails between two wiring ducts.
    pub fn rails(painter: &Painter, r: Rect, p: &Palette) {
        for y in [0.08, 0.92] {
            let duct = Rect::from_center_size(at(r, 0.5, y), vec2(r.width() * 0.84, 8.0));
            painter.rect_stroke(
                duct,
                1,
                Stroke::new(1.0, p.text_secondary),
                egui::StrokeKind::Inside,
            );
        }
        rail_line(painter, r, 0.5, p.accent);
    }

    /// Two faces and the distance between them.
    pub fn measure(painter: &Painter, r: Rect, p: &Palette) {
        for x in [0.14, 0.86] {
            device(painter, at(r, x, 0.45), vec2(22.0, 36.0), p.text_secondary);
        }
        let from = at(r, 0.14, 0.45) + vec2(11.0, 0.0);
        let to = at(r, 0.86, 0.45) - vec2(11.0, 0.0);
        painter.line_segment([from, to], Stroke::new(1.5, p.accent));
        for c in [from, to] {
            painter.line_segment(
                [c - vec2(0.0, 6.0), c + vec2(0.0, 6.0)],
                Stroke::new(1.5, p.accent),
            );
        }
        let mid = from + (to - from) / 2.0;
        painter.text(
            mid + vec2(0.0, 12.0),
            egui::Align2::CENTER_CENTER,
            "mm",
            egui::FontId::proportional(11.0),
            p.text_primary,
        );
    }

    /// A box cut by a plane, with the cut side open.
    pub fn section(painter: &Painter, r: Rect, p: &Palette) {
        let body = Rect::from_center_size(at(r, 0.5, 0.5), vec2(r.width() * 0.5, r.height() * 0.8));
        let cut = body.left() + body.width() * 0.55;
        painter.rect_stroke(
            Rect::from_min_max(body.min, egui::pos2(cut, body.bottom())),
            2,
            Stroke::new(1.5, p.text_secondary),
            egui::StrokeKind::Inside,
        );
        painter.extend(egui::Shape::dashed_line(
            &[
                egui::pos2(cut, body.top()),
                body.right_top(),
                body.right_bottom(),
                egui::pos2(cut, body.bottom()),
            ],
            Stroke::new(1.0, p.text_tertiary),
            4.0,
            3.0,
        ));
        painter.line_segment(
            [egui::pos2(cut, r.top()), egui::pos2(cut, r.bottom())],
            Stroke::new(2.0, p.accent),
        );
    }

    /// A word typed beside the parts it names.
    pub fn text(painter: &Painter, r: Rect, p: &Palette) {
        device(painter, at(r, 0.18, 0.5), vec2(28.0, 34.0), p.text_tertiary);
        painter.text(
            at(r, 0.42, 0.5),
            egui::Align2::LEFT_CENTER,
            "-K1 Aa",
            egui::FontId::proportional(18.0),
            p.text_primary,
        );
        let x = at(r, 0.42, 0.5).x - 4.0;
        painter.line_segment(
            [pos2(x, at(r, 0.0, 0.25).y), pos2(x, at(r, 0.0, 0.75).y)],
            Stroke::new(2.0, p.accent),
        );
    }

    /// A coil and its contact in another place, tied together.
    pub fn link(painter: &Painter, r: Rect, p: &Palette) {
        let size = vec2(26.0, 20.0);
        device(painter, at(r, 0.15, 0.5), size, p.text_secondary);
        for x in [0.79, 0.91] {
            let c = at(r, x, 0.5);
            painter.line_segment(
                [c - vec2(0.0, 12.0), c + vec2(0.0, 12.0)],
                Stroke::new(1.5, p.text_secondary),
            );
        }
        painter.extend(egui::Shape::dashed_line(
            &[at(r, 0.27, 0.5), at(r, 0.75, 0.5)],
            Stroke::new(1.5, p.accent),
            5.0,
            4.0,
        ));
    }

    /// A device dragged a step, with the arrow it follows.
    pub fn move_item(painter: &Painter, r: Rect, p: &Palette) {
        rail_line(painter, r, 0.6, p.text_tertiary);
        let size = vec2(24.0, 28.0);
        device(painter, at(r, 0.22, 0.6), size, p.text_tertiary);
        let to = at(r, 0.72, 0.6);
        device(painter, to, size, p.accent);
        painter.line_segment(
            [at(r, 0.36, 0.6), at(r, 0.58, 0.6)],
            Stroke::new(2.0, p.accent),
        );
        arrow(painter, to + vec2(6.0, 4.0), p.text_strong);
    }

    /// Uneven boxes pulled to one edge.
    pub fn align(painter: &Painter, r: Rect, p: &Palette) {
        let left = at(r, 0.3, 0.0).x;
        painter.line_segment(
            [pos2(left, r.top()), pos2(left, r.bottom())],
            Stroke::new(1.5, p.accent),
        );
        for (y, width) in [(0.18, 60.0), (0.5, 36.0), (0.82, 48.0)] {
            let c = pos2(left + width / 2.0, at(r, 0.0, y).y);
            device(painter, c, vec2(width, 14.0), p.text_secondary);
        }
    }

    /// A cabinet with the warm spot over one device.
    pub fn heat(painter: &Painter, r: Rect, p: &Palette) {
        let body = Rect::from_center_size(at(r, 0.5, 0.5), vec2(r.width() * 0.6, r.height() * 0.9));
        painter.rect_stroke(
            body,
            2,
            Stroke::new(1.5, p.text_secondary),
            egui::StrokeKind::Inside,
        );
        let hot = at(r, 0.4, 0.62);
        for (radius, strength) in [(24.0, 0.15), (15.0, 0.3), (7.0, 0.8)] {
            painter.circle_filled(hot, radius, p.error.gamma_multiply(strength));
        }
        device(
            painter,
            at(r, 0.66, 0.45),
            vec2(18.0, 20.0),
            p.text_tertiary,
        );
    }

    /// Current in a wire and the lamp it lights.
    pub fn live(painter: &Painter, r: Rect, p: &Palette) {
        let lamp = at(r, 0.82, 0.5);
        painter.line_segment(
            [at(r, 0.08, 0.5), lamp - vec2(13.0, 0.0)],
            Stroke::new(2.5, p.error),
        );
        pin(painter, at(r, 0.08, 0.5), p);
        painter.circle_filled(lamp, 13.0, p.warning.gamma_multiply(0.5));
        painter.circle_stroke(lamp, 13.0, Stroke::new(1.5, p.text_primary));
        for d in [vec2(1.0, 1.0), vec2(1.0, -1.0)] {
            let half = d * 9.0;
            painter.line_segment([lamp - half, lamp + half], Stroke::new(1.5, p.text_primary));
        }
    }

    /// A box dragged over devices; the ones inside are marked.
    pub fn box_select(painter: &Painter, r: Rect, p: &Palette) {
        let size = vec2(20.0, 16.0);
        for (x, y, inside) in [(0.22, 0.35, true), (0.45, 0.65, true), (0.85, 0.4, false)] {
            let color = if inside { p.accent } else { p.text_tertiary };
            device(painter, at(r, x, y), size, color);
        }
        let area = Rect::from_min_max(at(r, 0.08, 0.08), at(r, 0.62, 0.95));
        painter.rect_filled(area, 0, p.accent.gamma_multiply(0.15));
        for (a, b) in [
            (area.left_top(), area.right_top()),
            (area.right_top(), area.right_bottom()),
            (area.right_bottom(), area.left_bottom()),
            (area.left_bottom(), area.left_top()),
        ] {
            painter.extend(egui::Shape::dashed_line(
                &[a, b],
                Stroke::new(1.0, p.accent),
                4.0,
                3.0,
            ));
        }
        arrow(painter, area.right_bottom(), p.text_strong);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_text_form_keeps_the_sentence_and_the_reason_apart() {
        let tip = Tooltip::from_text(
            "Cable",
            Some("C"),
            "Cable · C\nDraw a cable across wires\nOpen a page first",
        );
        assert_eq!(tip.line.as_deref(), Some("Draw a cable across wires"));
        assert_eq!(tip.notes, ["Open a page first"]);
        assert_eq!(tip.key.as_deref(), Some("C"));
    }

    #[test]
    fn a_first_line_that_says_something_else_is_the_help_line() {
        let tip = Tooltip::from_text("Expand", None, "Expand the rail: names and keys");
        assert_eq!(tip.line.as_deref(), Some("Expand the rail: names and keys"));
        assert!(tip.notes.is_empty());
    }

    /// Whether a frame painted `needle` anywhere.
    fn painted(out: &egui::FullOutput, needle: &str) -> bool {
        out.shapes.iter().any(|s| match &s.shape {
            egui::Shape::Text(t) => t.galley.text().contains(needle),
            _ => false,
        })
    }

    #[test]
    fn a_control_reached_with_tab_shows_its_tooltip() {
        let ctx = egui::Context::default();
        crate::apply(&ctx);
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let button = ui.button("Connect");
                Tooltip::new("Connect").line("Draw a wire").show(button);
            });
            out.textures_delta.clear();
            out
        };
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(!painted(&frame(Vec::new()), "Draw a wire"));
        frame(vec![tab]);
        frame(Vec::new());
        assert!(painted(&frame(Vec::new()), "Draw a wire"));
    }

    #[test]
    fn every_picture_and_the_contents_lay_out_in_every_theme() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            for picture in [
                pictures::connect,
                pictures::place,
                pictures::cable,
                pictures::box_select,
                pictures::wire_corners,
                pictures::wire_lines,
                pictures::auto_connect,
                pictures::place_all,
                pictures::rails,
                pictures::measure,
                pictures::section,
                pictures::text,
                pictures::link,
                pictures::move_item,
                pictures::align,
                pictures::heat,
                pictures::live,
            ] {
                let tip = Tooltip::new("Connect")
                    .key(Some("W"))
                    .line("Click a pin, then another")
                    .note("No page is open")
                    .picture(Some(picture));
                let out = crate::kit::headless(theme, |ui| tip.contents(ui));
                assert!(!out.shapes.is_empty());
            }
        }
    }
}
