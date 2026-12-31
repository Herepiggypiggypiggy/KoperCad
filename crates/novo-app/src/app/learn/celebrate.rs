//! The moment a lesson is finished: a panel over the drawing draws the check on the lesson,
//! fills the course's wire on to the next one and counts the course up. It is the course page's
//! tree in small, and a menu: every lesson on it opens with a click or with the arrows and
//! Enter. It stays until it is closed (its cross, Esc, or a press anywhere else, which also
//! does what was pressed), and the finished card stays as it is. With Reduce motion it shows
//! the end picture at once.

use eframe::egui;
use novo_learn::{Entry, Phase, Standing};
use novo_theme::metals::{Metal, metal};

use super::suite::space_pages::{Dot, NODE_R, paint_dot};
use crate::app::NovoApp;

/// Rows of the tree on screen; a longer course shows the part around the finished lesson.
const ROWS: usize = 7;
const ROW: f32 = 40.0;
const WIDTH: f32 = 440.0;
/// Seconds: the check starts, the wire starts on, the next lesson lights up, all is still.
const CHECK_AT: f64 = 0.35;
const WIRE_AT: f64 = 0.95;
const NEXT_AT: f64 = 1.45;
const SETTLED: f64 = 2.1;

/// The celebration of one finished lesson.
pub(in crate::app) struct Cheer {
    lesson: String,
    /// Set by the first picture it is on.
    shown: Option<Shown>,
}

struct Shown {
    started: f64,
    tree: Tree,
    /// The next lesson still has to get the keyboard.
    focus_pending: bool,
    /// Where the panel was last drawn.
    rect: Option<egui::Rect>,
}

/// What the panel draws, read once when it opens.
struct Tree {
    metal: Metal,
    /// The course's code and title; empty for a lesson in no course or path.
    code: String,
    title: String,
    /// The lessons on screen.
    rows: Vec<Row>,
    /// The first lesson of the course after this one and its button, once this course is done.
    next_course: Option<(String, String)>,
    /// The finished lesson and the next one to do, as rows.
    at: usize,
    next: Option<usize>,
    hidden_above: usize,
    hidden_below: usize,
    done: usize,
    total: usize,
}

struct Row {
    id: String,
    title: String,
    done: bool,
}

/// What a frame of the panel was asked to do.
#[derive(Default)]
struct Asked {
    open: Option<String>,
    close: bool,
    rect: Option<egui::Rect>,
}

/// The rows of a course of `n` lessons to show around lesson `at`: two above it where there
/// are two, so what comes next has the room.
fn window(n: usize, at: usize) -> std::ops::Range<usize> {
    let start = at.saturating_sub(2).min(n.saturating_sub(ROWS));
    start..(start + ROWS).min(n)
}

/// How far (0 to 1) a part of the animation is, `t` seconds in, eased out.
fn part(t: f64, from: f64, secs: f64) -> f32 {
    crate::app::motion::ease_out(((t - from) / secs) as f32)
}

/// The first `f` (0 to 1) of a check mark in a circle of radius `r` at `c`.
fn check_points(c: egui::Pos2, r: f32, f: f32) -> Vec<egui::Pos2> {
    let a = c + egui::vec2(-0.48 * r, 0.02 * r);
    let b = c + egui::vec2(-0.12 * r, 0.38 * r);
    let d = c + egui::vec2(0.52 * r, -0.34 * r);
    // The short stroke takes the first third of the time.
    if f <= 0.0 {
        Vec::new()
    } else if f < 0.33 {
        vec![a, a.lerp(b, f / 0.33)]
    } else {
        vec![a, b, b.lerp(d, ((f - 0.33) / 0.67).min(1.0))]
    }
}

impl NovoApp {
    /// The first lesson not done of the course that opens with `first`, or `first` itself.
    fn first_open_lesson(&self, first: &str) -> String {
        let learn = &self.learn;
        let open = learn.catalog.paths.iter().find_map(|p| {
            let mut lessons = learn.catalog.path_lessons(p, learn.show_drafts).peekable();
            lessons.peek().filter(|e| e.lesson.id == first)?;
            lessons.find(|e| learn.progress().standing(&e.lesson) != Standing::Completed)
        });
        open.map_or_else(|| first.to_owned(), |e| e.lesson.id.clone())
    }

    /// The course of a lesson (or, outside the programmes, its learning path) as the panel
    /// draws it.
    fn cheer_tree(&self, id: &str) -> Option<Tree> {
        let learn = &self.learn;
        let lang = learn.lang;
        let drafts = learn.show_drafts;
        let lesson = &learn.catalog.get(id)?.lesson;
        let holds = |wanted: &str| {
            let path = learn.catalog.paths.iter().find(|p| p.id == wanted)?;
            let lessons: Vec<&Entry> = learn.catalog.path_lessons(path, drafts).collect();
            let at = lessons.iter().position(|e| e.lesson.id == id)?;
            Some((path, lessons, at))
        };
        let in_course = learn.catalog.programmes.iter().find_map(|p| {
            p.courses.iter().find_map(|c| {
                let found = holds(c.path.as_deref()?)?;
                Some((metal(&p.id), c.code.clone(), c.title(lang), found))
            })
        });
        let found = in_course.or_else(|| {
            let found = learn.catalog.paths.iter().find_map(|p| holds(&p.id))?;
            Some((metal(""), String::new(), found.0.title(lang), found))
        });
        let done = |e: &Entry| learn.progress().standing(&e.lesson) == Standing::Completed;
        let Some((metal, code, title, (_, lessons, at))) = found else {
            return Some(Tree {
                metal: metal(""),
                code: String::new(),
                title: String::new(),
                rows: vec![Row {
                    id: id.to_owned(),
                    title: lesson.title(lang).to_owned(),
                    done: true,
                }],
                next_course: None,
                at: 0,
                next: None,
                hidden_above: 0,
                hidden_below: 0,
                done: 1,
                total: 1,
            });
        };
        let shown = window(lessons.len(), at);
        // The next one to do: further down the course, or else one left open above.
        let next = (at + 1..lessons.len())
            .chain(0..at)
            .find(|&k| !done(lessons[k]));
        // It is on screen even when it lies outside the rows around the finished one.
        let mut picked: Vec<usize> = shown.clone().collect();
        if let Some(next) = next.filter(|k| !shown.contains(k)) {
            let end = if next < at { 0 } else { picked.len() - 1 };
            picked[end] = next;
        }
        let course_done = lessons.iter().all(|e| done(e));
        Some(Tree {
            metal,
            code,
            title: title.to_owned(),
            rows: picked
                .iter()
                .map(|&k| lessons[k])
                .map(|e| Row {
                    id: e.lesson.id.clone(),
                    title: e.lesson.title(lang).to_owned(),
                    done: done(e),
                })
                .collect(),
            // The next course, whichever lesson finished this one.
            next_course: lessons
                .last()
                .filter(|_| course_done)
                .and_then(|last| self.learn_course_end(&last.lesson.id).1)
                .map(|(first, label)| (self.first_open_lesson(&first), label)),
            at: picked.iter().position(|&k| k == at).unwrap_or(0),
            next: next.and_then(|n| picked.iter().position(|&k| k == n)),
            hidden_above: shown.start,
            hidden_below: lessons.len() - shown.end,
            done: lessons.iter().filter(|e| done(e)).count(),
            total: lessons.len(),
        })
    }

    /// A lesson has just reached its end: its panel opens with the next picture.
    pub(in crate::app) fn learn_cheer(&mut self) {
        self.learn.cheer = self.learn.run.as_ref().map(|run| Cheer {
            lesson: run.lesson().id.clone(),
            shown: None,
        });
    }

    /// Esc with the panel on screen closes it. Read before the other keys, so it does not also
    /// switch the live view off.
    pub(in crate::app) fn learn_cheer_escape(&mut self, ctx: &egui::Context) {
        if self.learn.cheer.as_ref().is_some_and(|c| c.shown.is_some())
            && !self.modal_open()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.learn.cheer = None;
        }
    }

    /// Draws the panel of the lesson just finished, over the drawing.
    pub(in crate::app) fn learn_draw_cheer(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        let Some(mut cheer) = self.learn.cheer.take() else {
            return;
        };
        // Gone with the lesson: restarted, walked back into, or another one opened. And not
        // for an end that completes nothing (a graded lesson with a skipped step).
        let still = self.learn.run.as_ref().is_some_and(|run| {
            run.lesson().id == cheer.lesson
                && run.phase() == Phase::Finished
                && self.learn.progress().standing(run.lesson()) == Standing::Completed
                && !(run.lesson().kind.is_graded() && !run.skipped().is_empty())
        });
        if !still {
            return;
        }
        // A question of the program is answered first; the panel waits for it.
        if cheer.shown.is_none() && ctx.memory(|m| m.top_modal_layer().is_some()) {
            self.learn.cheer = Some(cheer);
            return;
        }
        let now = ctx.input(|i| i.time);
        let fresh = cheer.shown.is_none();
        if fresh {
            let Some(tree) = self.cheer_tree(&cheer.lesson) else {
                return;
            };
            cheer.shown = Some(Shown {
                started: now,
                tree,
                focus_pending: true,
                rect: None,
            });
        }
        let Some(shown) = cheer.shown.as_mut() else {
            return;
        };
        // A press elsewhere puts it away and does what was pressed; so does a window that
        // opens over it (the command palette, a question).
        let elsewhere = shown.rect.is_some_and(|rect| {
            ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p))
            })
        });
        if elsewhere || (!fresh && self.modal_open()) {
            return;
        }
        let calm = self.settings.reduce_motion || crate::control::still_pictures();
        let t = if calm { SETTLED } else { now - shown.started };
        let fade = if calm { 1.0 } else { part(t, 0.0, 0.25) };
        // Not while a key is held: its repeat would start the next lesson at once.
        let take_focus = shown.focus_pending && ctx.input(|i| i.keys_down.is_empty());
        if take_focus {
            shown.focus_pending = false;
        }
        let asked = self.paint_cheer(ctx, canvas, &shown.tree, t, fade, take_focus);
        if shown.focus_pending {
            ctx.request_repaint();
        }
        if let Some(id) = asked.open {
            self.start_lesson(&id);
            return;
        }
        if asked.close {
            return;
        }
        shown.rect = asked.rect;
        if !calm && t < SETTLED {
            ctx.request_repaint();
        }
        self.learn.cheer = Some(cheer);
    }

    fn paint_cheer(
        &self,
        ctx: &egui::Context,
        canvas: egui::Rect,
        tree: &Tree,
        t: f64,
        fade: f32,
        take_focus: bool,
    ) -> Asked {
        let learn = &self.learn;
        let m = &tree.metal;
        let finished = tree.total > 0 && tree.done == tree.total && !tree.title.is_empty();
        let heading = learn.say("cheer_title");
        let counted = |done: usize| {
            learn.say_with(
                "cheer_count",
                &[
                    ("done", &done.to_string()),
                    ("total", &tree.total.to_string()),
                ],
            )
        };
        let count = counted(tree.done);
        let before = counted(tree.done.saturating_sub(1));
        let course_done = learn.say_with("course_done", &[("title", &tree.title)]);
        let above = u8::from(tree.hidden_above > 0) as f32;
        let below = u8::from(tree.hidden_below > 0) as f32;
        let tree_h = ROW * tree.rows.len() as f32 + 20.0 * (above + below);
        let course_h = if tree.next_course.is_some() { ROW } else { 0.0 };
        let height = 92.0 + tree_h + course_h + 58.0;
        // It rises a little as it appears.
        let at = canvas.center() + egui::vec2(0.0, 14.0 * (1.0 - part(t, 0.0, 0.3)));
        egui::Area::new(egui::Id::new("lesson_cheer"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(at)
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(WIDTH, height), egui::Sense::hover());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Label,
                        true,
                        format!("{heading}: {count}"),
                    )
                });
                let mut asked = Asked {
                    rect: Some(rect),
                    ..Asked::default()
                };
                let painter = ui.painter_at(rect.expand(24.0));
                painter.rect(
                    rect,
                    egui::CornerRadius::same(10),
                    m.panel,
                    egui::Stroke::new(1.0, m.edge),
                    egui::StrokeKind::Inside,
                );
                let left = rect.left() + 28.0;
                let line = |y: f32, text: &str, size: f32, color: egui::Color32| {
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        text.to_owned(),
                        egui::FontId::proportional(size),
                        color,
                    );
                    job.wrap = egui::text::TextWrapping::truncate_at_width(WIDTH - 56.0);
                    let galley = painter.layout_job(job);
                    painter.galley(egui::pos2(left, y), galley, color);
                };
                line(rect.top() + 20.0, &heading, 24.0, m.ink);
                let course = format!("{} {}", tree.code, tree.title);
                line(rect.top() + 54.0, course.trim(), 13.0, m.accent_light);
                let cross = egui::Rect::from_center_size(
                    egui::pos2(rect.right() - 26.0, rect.top() + 26.0),
                    egui::vec2(28.0, 28.0),
                );
                let close = ui.interact(cross, ui.id().with("close"), egui::Sense::click());
                let name = learn.say("cheer_close");
                close.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name)
                });
                if close.hovered() || close.has_focus() {
                    painter.rect_filled(cross, 6.0, m.dim);
                }
                for (a, b) in [
                    (egui::vec2(-5.0, -5.0), egui::vec2(5.0, 5.0)),
                    (egui::vec2(-5.0, 5.0), egui::vec2(5.0, -5.0)),
                ] {
                    painter.line_segment(
                        [cross.center() + a, cross.center() + b],
                        egui::Stroke::new(2.0, m.text),
                    );
                }
                // Space is the drawing's: it opens the command field and, held, pans. A row
                // that has the keyboard must not take it for a press.
                if ui.input(|i| i.key_pressed(egui::Key::Space))
                    && let Some(id) = ui.memory(egui::Memory::focused)
                {
                    ui.memory_mut(|m| m.surrender_focus(id));
                }
                // The menu's controls from top to bottom, for the arrows.
                let mut order = vec![close.id];
                let close = close.on_hover_text(name);
                asked.close = close.clicked();
                // One lesson of the menu: its whole row is the button. The word on the right
                // says what a click does; it stays on the lesson to do next.
                let choice = |ui: &mut egui::Ui,
                              row: egui::Rect,
                              id: &str,
                              verb: &str,
                              title: &str,
                              marked: bool| {
                    let response =
                        ui.interact(row, ui.id().with(("row", id)), egui::Sense::click());
                    let name = format!("{verb}: {title}");
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name)
                    });
                    let lit = response.hovered() || response.has_focus();
                    if lit {
                        painter.rect(
                            row,
                            egui::CornerRadius::same(6),
                            m.accent.gamma_multiply(0.14),
                            egui::Stroke::new(if response.has_focus() { 2.0 } else { 1.0 }, m.edge),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if lit || marked {
                        painter.text(
                            egui::pos2(row.right() - 10.0, row.center().y),
                            egui::Align2::RIGHT_CENTER,
                            format!("{verb} {}", novo_theme::icons::ARROW_RIGHT),
                            egui::FontId::proportional(13.0),
                            m.accent_light,
                        );
                    }
                    response.on_hover_cursor(egui::CursorIcon::PointingHand)
                };
                let row_rect = |y: f32| {
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 14.0, y - ROW / 2.0 + 2.0),
                        egui::pos2(rect.right() - 14.0, y + ROW / 2.0 - 2.0),
                    )
                };

                let x = left + NODE_R + 2.0;
                let mut top = rect.top() + 86.0;
                if tree.hidden_above > 0 {
                    let n = tree.hidden_above.to_string();
                    line(
                        top,
                        &learn.say_with("cheer_above", &[("n", &n)]),
                        12.0,
                        m.text,
                    );
                    top += 20.0;
                }
                let y = |k: usize| top + ROW * (k as f32 + 0.5);
                let wire = |from: f32, to: f32, color: egui::Color32| {
                    painter.line_segment(
                        [egui::pos2(x, from), egui::pos2(x, to)],
                        egui::Stroke::new(3.0, color),
                    );
                };
                let last = tree.rows.len().saturating_sub(1);
                wire(y(0), y(last), m.dim);
                wire(y(0), y(tree.at), m.accent);
                // The wire runs on to the lesson to do next.
                if let Some(next) = tree.next.filter(|&n| n > tree.at) {
                    let f = part(t, WIRE_AT, 0.5);
                    wire(y(tree.at), egui::lerp(y(tree.at)..=y(next), f), m.accent);
                }
                for (k, row) in tree.rows.iter().enumerate() {
                    let (title, done) = (&row.title, row.done);
                    let c = egui::pos2(x, y(k));
                    let fresh = k == tree.at;
                    let next = tree.next == Some(k) && t >= NEXT_AT;
                    let verb = learn.say(if done {
                        "cheer_again"
                    } else if tree.next == Some(k) {
                        "cheer_start"
                    } else {
                        "cheer_open"
                    });
                    let response = choice(
                        ui,
                        row_rect(c.y),
                        &row.id,
                        &verb,
                        title,
                        tree.next == Some(k),
                    );
                    // Enter goes on to the next lesson, unless something is being typed.
                    if take_focus && tree.next == Some(k) && !ui.ctx().text_edit_focused() {
                        response.request_focus();
                    }
                    order.push(response.id);
                    if response.clicked() {
                        asked.open = Some(row.id.clone());
                    }
                    // The title makes room for the word where there is one.
                    let worded = tree.next == Some(k) || response.hovered() || response.has_focus();
                    let end = rect.right() - if worded { 90.0 } else { 20.0 };
                    let pop = if fresh { part(t, CHECK_AT, 0.3) } else { 1.0 };
                    let dot = if fresh && pop < 1.0 {
                        Dot::Current
                    } else if done {
                        Dot::Done
                    } else if next {
                        Dot::Current
                    } else {
                        Dot::Todo
                    };
                    paint_dot(&painter, c, m, dot, false);
                    if fresh && pop > 0.0 && pop < 1.0 {
                        painter.circle_filled(c, NODE_R * pop, m.accent);
                    }
                    if done {
                        let f = if fresh {
                            part(t, CHECK_AT + 0.15, 0.4)
                        } else {
                            1.0
                        };
                        let points = check_points(c, NODE_R, f);
                        if points.len() > 1 {
                            painter.add(egui::Shape::line(
                                points,
                                egui::Stroke::new(3.0, m.on_accent),
                            ));
                        }
                    }
                    // A ring runs out from the new check.
                    if fresh {
                        let f = part(t, CHECK_AT + 0.45, 0.8);
                        if f > 0.0 && f < 1.0 {
                            painter.circle_stroke(
                                c,
                                NODE_R + 22.0 * f,
                                egui::Stroke::new(2.0, m.accent_light.gamma_multiply(1.0 - f)),
                            );
                        }
                    }
                    let ink = if fresh || next { m.ink } else { m.text };
                    line_at(
                        &painter,
                        egui::pos2(x + NODE_R + 16.0, c.y),
                        title,
                        ink,
                        end,
                    );
                }
                if tree.hidden_below > 0 {
                    let n = tree.hidden_below.to_string();
                    let at = top + ROW * tree.rows.len() as f32 + 2.0;
                    line(
                        at,
                        &learn.say_with("cheer_below", &[("n", &n)]),
                        12.0,
                        m.text,
                    );
                }

                if let Some((id, label)) = &tree.next_course {
                    let at = rect.bottom() - 58.0 - ROW / 2.0;
                    let verb = learn.say("cheer_start");
                    let response = choice(ui, row_rect(at), id, &verb, label, true);
                    line_at(
                        &painter,
                        egui::pos2(left, at),
                        label,
                        m.ink,
                        rect.right() - 90.0,
                    );
                    if take_focus && tree.next.is_none() && !ui.ctx().text_edit_focused() {
                        response.request_focus();
                    }
                    order.push(response.id);
                    if response.clicked() {
                        asked.open = Some(id.clone());
                    }
                }

                let foot = rect.bottom() - 46.0;
                // The count goes up as the bar does.
                let text = if t < WIRE_AT {
                    &before
                } else if finished && t >= NEXT_AT {
                    &course_done
                } else {
                    &count
                };
                line(foot, text, 14.0, m.ink);
                let bar = egui::Rect::from_min_size(
                    egui::pos2(left, foot + 24.0),
                    egui::vec2(WIDTH - 56.0, 6.0),
                );
                painter.rect_filled(bar, 3.0, m.dim);
                let total = tree.total.max(1) as f32;
                let now = tree.done as f32 - 1.0 + part(t, WIRE_AT, 0.6);
                let mut full = bar;
                full.set_width(bar.width() * (now / total).clamp(0.0, 1.0));
                painter.rect_filled(full, 3.0, m.accent);
                keep_arrows(ui, &order);
                asked
            })
            .inner
    }
}

/// With the keyboard on the menu, up and down move inside it and the other arrows do
/// nothing; egui would otherwise move to whatever control of the window lies that way.
fn keep_arrows(ui: &egui::Ui, order: &[egui::Id]) {
    let focused = ui.memory(|m| m.focused());
    let Some(at) = order.iter().position(|id| Some(*id) == focused) else {
        return;
    };
    let (up, down) = ui.input_mut(|i| {
        let mut pressed = |key| i.consume_key(egui::Modifiers::NONE, key);
        (pressed(egui::Key::ArrowUp), pressed(egui::Key::ArrowDown))
    });
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            order[at],
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
        if up {
            m.request_focus(order[at.saturating_sub(1)]);
        } else if down {
            m.request_focus(order[(at + 1).min(order.len() - 1)]);
        }
    });
}

/// A lesson's title on its row, cut at the panel's edge.
fn line_at(painter: &egui::Painter, at: egui::Pos2, text: &str, color: egui::Color32, end: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::FontId::proportional(15.0),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(end - at.x);
    let galley = painter.layout_job(job);
    painter.galley(at - egui::vec2(0.0, galley.size().y / 2.0), galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_course_shows_the_rows_around_the_finished_lesson() {
        assert_eq!(window(4, 0), 0..4);
        assert_eq!(window(20, 0), 0..7);
        assert_eq!(window(20, 9), 7..14);
        assert_eq!(window(20, 19), 13..20);
    }

    #[test]
    fn the_check_is_drawn_stroke_by_stroke() {
        let c = egui::pos2(0.0, 0.0);
        assert!(check_points(c, 15.0, 0.0).is_empty());
        assert_eq!(check_points(c, 15.0, 0.2).len(), 2);
        let full = check_points(c, 15.0, 1.0);
        assert_eq!(full.len(), 3);
        // Down to the low point, then up past where it started.
        assert!(full[1].y > full[0].y && full[2].y < full[0].y);
    }
}
