//! The Level and Course pages of the Learn space (see `space.rs`).

use eframe::egui;
use novo_learn::lesson::Level;
use novo_learn::programme::CourseStanding;
use novo_learn::{Entry, Standing};
use novo_theme::metals::Metal;

use super::space::{layout, rows};
use super::{Section, Start, level_key};
use crate::app::NovoApp;

const PATH_W: f32 = 560.0;
const NODE_R: f32 = 15.0;

/// A circle of the path in one of its states.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dot {
    Done,
    Current,
    Todo,
    Planned,
}

/// Text on one line, cut with an ellipsis at `max_w`.
fn clipped(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    size: f32,
    color: egui::Color32,
    max_w: f32,
) {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(egui::FontId::proportional(size), color),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_w.max(20.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let galley = painter.layout_job(job);
    let rect = anchor.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, color);
}

fn paint_dot(painter: &egui::Painter, c: egui::Pos2, m: &Metal, dot: Dot, selected: bool) {
    match dot {
        Dot::Done => {
            painter.circle_filled(c, NODE_R, m.accent);
        }
        Dot::Current => {
            if m.glows {
                for (r, a) in [(NODE_R + 9.0, 22u8), (NODE_R + 5.0, 40)] {
                    painter.circle_filled(c, r, m.accent.gamma_multiply(a as f32 / 255.0));
                }
            } else {
                painter.circle_filled(c, NODE_R + 6.0, m.accent.gamma_multiply(0.18));
            }
            painter.circle_filled(c, NODE_R, m.panel);
            painter.circle_stroke(c, NODE_R, egui::Stroke::new(3.0, m.accent));
        }
        Dot::Todo => {
            painter.circle_filled(c, NODE_R, m.ground);
            painter.circle_stroke(c, NODE_R, egui::Stroke::new(3.0, m.dim));
        }
        Dot::Planned => {
            painter.circle_filled(c, NODE_R, m.ground);
            painter.circle_stroke(
                c,
                NODE_R,
                egui::Stroke::new(2.0, m.dim.gamma_multiply(0.55)),
            );
        }
    }
    if selected {
        painter.circle_stroke(
            c,
            NODE_R + 5.0,
            egui::Stroke::new(1.5, m.accent_light.gamma_multiply(0.8)),
        );
    }
}

fn dot_ink(m: &Metal, dot: Dot) -> egui::Color32 {
    match dot {
        Dot::Done => m.on_accent,
        Dot::Current => m.ink,
        Dot::Todo => m.text,
        Dot::Planned => m.text.gamma_multiply(0.6),
    }
}

fn wire_stroke(painter: &egui::Painter, pts: Vec<egui::Pos2>, m: &Metal) {
    if m.glows {
        painter.add(egui::Shape::line(
            pts.clone(),
            egui::Stroke::new(9.0, m.accent.gamma_multiply(0.16)),
        ));
    }
    painter.add(egui::Shape::line(pts, egui::Stroke::new(3.0, m.accent)));
}

impl NovoApp {
    pub(super) fn space_level(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        m: &Metal,
        start: &mut Start,
    ) {
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let Some(programme) = self.learn.catalog.programme(id).cloned() else {
            return;
        };
        let standing =
            self.learn
                .catalog
                .programme_standing(self.learn.progress(), &programme, drafts);
        let current = programme
            .courses
            .iter()
            .zip(&standing.courses)
            .position(|(_, s)| !s.planned && !s.complete());
        let selected = self
            .learn
            .space_sel
            .filter(|i| *i < programme.courses.len())
            .or(current)
            .unwrap_or(0);
        let done: usize = standing.courses.iter().map(|c| c.done).sum();
        let total: usize = standing.courses.iter().map(|c| c.total).sum();
        // The symbol, the name and what the level is.
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(m.symbol)
                    .size(56.0)
                    .color(m.accent_light),
            );
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(programme.title(lang))
                        .size(26.0)
                        .strong()
                        .color(m.ink),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {}{}",
                        self.learn.say(&format!("space_sub_{}", m.id)),
                        self.learn
                            .say_with("space_level_n", &[("n", &m.level.to_string())]),
                        if total > 0 {
                            format!(
                                " · {}",
                                self.learn.say_with(
                                    "space_lessons_done",
                                    &[("done", &done.to_string()), ("total", &total.to_string())],
                                )
                            )
                        } else {
                            String::new()
                        },
                    ))
                    .color(m.text),
                );
            });
        });
        ui.add_space(6.0);
        let height = ui.available_height().max(200.0);
        let rows = rows(&programme.courses);
        let lay = layout(&rows);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(PATH_W, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("space_path")
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let (area, _) = ui.allocate_exact_size(
                                egui::vec2(PATH_W, lay.height),
                                egui::Sense::hover(),
                            );
                            let off = area.min.to_vec2();
                            let painter = ui.painter_at(area);
                            for w in &lay.wires {
                                wire_stroke(&painter, w.iter().map(|p| *p + off).collect(), m);
                            }
                            for j in &lay.junctions {
                                painter.circle_filled(*j + off, 5.0, m.accent);
                            }
                            let mut pick = None;
                            let mut open = None;
                            for (i, pos) in &lay.nodes {
                                let c = *pos + off;
                                let course = &programme.courses[*i];
                                let st = &standing.courses[*i];
                                let dot = node_state(st, current == Some(*i));
                                let lane = course.lane.is_some();
                                let name = course.title(lang);
                                let hit = if lane {
                                    egui::Rect::from_center_size(c, egui::Vec2::splat(40.0))
                                } else {
                                    egui::Rect::from_min_max(
                                        c - egui::vec2(20.0, 20.0),
                                        c + egui::vec2(260.0, 20.0),
                                    )
                                };
                                let r = ui.interact(
                                    hit,
                                    ui.id().with(("space_node", *i)),
                                    egui::Sense::click(),
                                );
                                r.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        name.to_owned(),
                                    )
                                });
                                let sel = *i == selected;
                                paint_dot(&painter, c, m, dot, sel);
                                painter.text(
                                    c,
                                    egui::Align2::CENTER_CENTER,
                                    (i + 1).to_string(),
                                    egui::FontId::proportional(13.0),
                                    dot_ink(m, dot),
                                );
                                if !lane {
                                    clipped(
                                        &painter,
                                        c + egui::vec2(28.0, 0.0),
                                        egui::Align2::LEFT_CENTER,
                                        name,
                                        14.0,
                                        if sel || dot == Dot::Current {
                                            m.ink
                                        } else {
                                            m.text
                                        },
                                        area.right() - c.x - 36.0,
                                    );
                                } else if r.hovered() || sel {
                                    lane_tag(&painter, c, name, m, c.x < super_trunk(area));
                                }
                                if r.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if r.clicked() {
                                    pick = Some(*i);
                                }
                                if r.double_clicked() {
                                    open = Some(*i);
                                }
                            }
                            // The capstone ring ends the path.
                            let c = lay.capstone + off;
                            let cap = programme.capstone.clone();
                            let cap_title = cap
                                .as_deref()
                                .and_then(|id| self.learn.catalog.get(id))
                                .map(|e| e.lesson.title(lang).to_owned())
                                .unwrap_or_else(|| self.learn.say("programme_capstone"));
                            if m.glows {
                                painter.circle_filled(c, 34.0, m.accent.gamma_multiply(0.14));
                            }
                            painter.circle_stroke(c, 22.0, egui::Stroke::new(3.0, m.accent));
                            clipped(
                                &painter,
                                c + egui::vec2(36.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                &cap_title,
                                15.0,
                                m.text,
                                area.right() - c.x - 44.0,
                            );
                            let hit = egui::Rect::from_min_max(
                                c - egui::vec2(24.0, 24.0),
                                c + egui::vec2(260.0, 24.0),
                            );
                            let r = ui.interact(
                                hit,
                                ui.id().with("space_capstone"),
                                egui::Sense::click(),
                            );
                            if r.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if r.clicked()
                                && let Some(id) = cap
                            {
                                let running = self.learn.running() == Some(id.as_str());
                                *start = Some((id, running));
                            }
                            if let Some(i) = pick {
                                self.learn.space_sel = Some(i);
                            }
                            if let Some(i) = open
                                && let Some(path) = &programme.courses[i].path
                            {
                                self.learn.only_path = Some(path.clone());
                            }
                        });
                },
            );
            ui.add_space(8.0);
            let width = ui.available_width().min(640.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.course_panel(
                        ui,
                        m,
                        &programme.courses[selected],
                        &standing.courses[selected],
                        selected,
                        programme.courses.len(),
                        height,
                        start,
                    );
                },
            );
        });
        let _ = Section::Home;
    }

    /// The panel beside the path: the picked course, its lessons, Open course.
    #[allow(clippy::too_many_arguments)]
    fn course_panel(
        &mut self,
        ui: &mut egui::Ui,
        m: &Metal,
        course: &novo_learn::programme::Course,
        standing: &CourseStanding,
        index: usize,
        count: usize,
        height: f32,
        start: &mut Start,
    ) {
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let lessons: Vec<Entry> = course
            .path
            .as_deref()
            .and_then(|id| self.learn.catalog.paths.iter().find(|p| p.id == id))
            .map(|p| {
                self.learn
                    .catalog
                    .path_lessons(p, drafts)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let minutes: u32 = lessons.iter().map(|e| e.lesson.minutes).sum();
        let mut open: Option<String> = None;
        egui::Frame::new()
            .fill(m.panel)
            .stroke(egui::Stroke::new(1.0, m.edge))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(26))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(height - 56.0);
                ui.label(
                    egui::RichText::new(self.learn.say_with(
                        "space_course_of",
                        &[
                            ("n", &(index + 1).to_string()),
                            ("total", &count.to_string()),
                        ],
                    ))
                    .monospace()
                    .size(12.0)
                    .color(m.accent_light),
                );
                ui.label(
                    egui::RichText::new(course.title(lang))
                        .size(28.0)
                        .strong()
                        .color(m.ink),
                );
                if standing.planned {
                    ui.label(egui::RichText::new(self.learn.say("course_planned")).color(m.text));
                } else {
                    ui.label(
                        egui::RichText::new(self.learn.say_with(
                            "space_course_size",
                            &[
                                ("n", &lessons.len().to_string()),
                                ("min", &minutes.to_string()),
                            ],
                        ))
                        .color(m.text),
                    );
                }
                ui.add_space(14.0);
                let list_h = (ui.available_height() - 64.0).max(80.0);
                egui::ScrollArea::vertical()
                    .id_salt("space_course_lessons")
                    .max_height(list_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for e in &lessons {
                            let st = self.learn.progress().standing(&e.lesson);
                            let (rect, r) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 36.0),
                                egui::Sense::click(),
                            );
                            let painter = ui.painter();
                            let round = egui::CornerRadius::same(5);
                            painter.rect_stroke(
                                rect,
                                round,
                                egui::Stroke::new(1.0, if r.hovered() { m.accent } else { m.edge }),
                                egui::StrokeKind::Inside,
                            );
                            let c = rect.left_center() + egui::vec2(18.0, 0.0);
                            match st {
                                Standing::Completed => {
                                    painter.circle_filled(c, 5.0, m.accent);
                                }
                                Standing::InProgress { .. } => {
                                    painter.circle_stroke(c, 5.0, egui::Stroke::new(2.0, m.accent));
                                    painter.circle_filled(c, 2.0, m.accent);
                                }
                                _ => {
                                    painter.circle_stroke(c, 5.0, egui::Stroke::new(2.0, m.dim));
                                }
                            }
                            painter.text(
                                rect.left_center() + egui::vec2(36.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                e.lesson.title(lang),
                                egui::FontId::proportional(13.5),
                                m.text,
                            );
                            painter.text(
                                rect.right_center() - egui::vec2(14.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                self.learn.say_with(
                                    "space_minutes",
                                    &[("n", &e.lesson.minutes.to_string())],
                                ),
                                egui::FontId::proportional(11.5),
                                m.dim.gamma_multiply(1.6),
                            );
                            if r.clicked() {
                                let running = self.learn.running() == Some(e.lesson.id.as_str());
                                *start = Some((e.lesson.id.clone(), running));
                            }
                            ui.add_space(4.0);
                        }
                    });
                if let Some(path) = &course.path {
                    ui.add_space(12.0);
                    let r = ui.add(
                        egui::Button::new(
                            egui::RichText::new(self.learn.say("space_open_course"))
                                .strong()
                                .color(m.on_accent),
                        )
                        .fill(m.accent)
                        .min_size(egui::vec2(150.0, 34.0)),
                    );
                    if r.clicked() {
                        open = Some(path.clone());
                    }
                }
            });
        if let Some(path) = open {
            self.learn.only_path = Some(path);
        }
    }

    pub(super) fn space_course(
        &mut self,
        ui: &mut egui::Ui,
        path_id: &str,
        m: &Metal,
        start: &mut Start,
    ) {
        let lang = self.learn.lang;
        let drafts = self.learn.show_drafts;
        let Some(path) = self
            .learn
            .catalog
            .paths
            .iter()
            .find(|p| p.id == path_id)
            .cloned()
        else {
            return;
        };
        let lessons: Vec<Entry> = self
            .learn
            .catalog
            .path_lessons(&path, drafts)
            .cloned()
            .collect();
        let sum = self
            .learn
            .catalog
            .path_summary(self.learn.progress(), &path, drafts);
        let code = self
            .learn
            .catalog
            .programmes
            .iter()
            .flat_map(|p| &p.courses)
            .find(|c| c.path.as_deref() == Some(path_id))
            .map(|c| c.code.clone());
        let current = self
            .learn
            .catalog
            .path_next(self.learn.progress(), &path, drafts)
            .map(|e| e.lesson.id.clone());
        let current_ix = current
            .as_ref()
            .and_then(|id| lessons.iter().position(|e| e.lesson.id == *id));
        let selected = self
            .learn
            .space_lesson
            .as_ref()
            .and_then(|id| lessons.iter().position(|e| e.lesson.id == *id))
            .or(current_ix)
            .unwrap_or(0);
        let height = ui.available_height().max(240.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(PATH_W - 80.0, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    if let Some(code) = &code {
                        ui.label(
                            egui::RichText::new(code)
                                .monospace()
                                .size(12.0)
                                .color(m.accent_light),
                        );
                    }
                    ui.label(
                        egui::RichText::new(path.title(lang))
                            .size(34.0)
                            .strong()
                            .color(m.ink),
                    );
                    ui.label(
                        egui::RichText::new(self.learn.say_with(
                            "space_course_size",
                            &[
                                ("n", &sum.total.to_string()),
                                ("min", &sum.minutes.to_string()),
                            ],
                        ))
                        .color(m.text),
                    );
                    ui.add_space(16.0);
                    egui::ScrollArea::vertical()
                        .id_salt("space_wire")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let n = lessons.len().max(1);
                            let (area, _) = ui.allocate_exact_size(
                                egui::vec2(PATH_W - 100.0, 50.0 * n as f32 + 16.0),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter_at(area);
                            let x = area.left() + 24.0;
                            let y = |k: usize| area.top() + 24.0 + 50.0 * k as f32;
                            if lessons.len() > 1 {
                                painter.line_segment(
                                    [egui::pos2(x, y(0)), egui::pos2(x, y(lessons.len() - 1))],
                                    egui::Stroke::new(3.0, m.dim),
                                );
                                let upto = current_ix.unwrap_or(lessons.len() - 1);
                                painter.line_segment(
                                    [egui::pos2(x, y(0)), egui::pos2(x, y(upto))],
                                    egui::Stroke::new(3.0, m.accent),
                                );
                            }
                            for (k, e) in lessons.iter().enumerate() {
                                let c = egui::pos2(x, y(k));
                                let done = self.learn.progress().standing(&e.lesson)
                                    == Standing::Completed;
                                let dot = if done {
                                    Dot::Done
                                } else if current_ix == Some(k) {
                                    Dot::Current
                                } else {
                                    Dot::Todo
                                };
                                let hit = egui::Rect::from_min_max(
                                    c - egui::vec2(20.0, 22.0),
                                    egui::pos2(area.right(), c.y + 22.0),
                                );
                                let r = ui.interact(
                                    hit,
                                    ui.id().with(("space_lesson", k)),
                                    egui::Sense::click(),
                                );
                                r.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        e.lesson.title(lang).to_owned(),
                                    )
                                });
                                paint_dot(&painter, c, m, dot, k == selected);
                                painter.text(
                                    c + egui::vec2(34.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    e.lesson.title(lang),
                                    egui::FontId::proportional(15.0),
                                    if k == selected { m.ink } else { m.text },
                                );
                                if r.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if r.clicked() {
                                    self.learn.space_lesson = Some(e.lesson.id.clone());
                                }
                                if r.double_clicked() {
                                    let running =
                                        self.learn.running() == Some(e.lesson.id.as_str());
                                    *start = Some((e.lesson.id.clone(), running));
                                }
                            }
                        });
                },
            );
            ui.add_space(8.0);
            let width = ui.available_width().min(640.0);
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let Some(entry) = lessons.get(selected) else {
                        return;
                    };
                    let status = self.learn.progress().standing(&entry.lesson);
                    egui::Frame::new()
                        .fill(m.panel)
                        .stroke(egui::Stroke::new(1.0, m.edge))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(28))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(height - 60.0);
                            let key = if current_ix == Some(selected) {
                                "space_next_lesson"
                            } else {
                                "space_lesson_n"
                            };
                            ui.label(
                                egui::RichText::new(
                                    self.learn
                                        .say_with(key, &[("n", &(selected + 1).to_string())]),
                                )
                                .monospace()
                                .size(12.0)
                                .color(m.accent_light),
                            );
                            ui.label(
                                egui::RichText::new(entry.lesson.title(lang))
                                    .size(30.0)
                                    .strong()
                                    .color(m.ink),
                            );
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(entry.lesson.summary(lang)).color(m.text));
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                for tag in [
                                    self.learn.say(level_key(entry.lesson.level)),
                                    self.learn.say_with(
                                        "space_minutes",
                                        &[("n", &entry.lesson.minutes.to_string())],
                                    ),
                                ] {
                                    egui::Frame::new()
                                        .stroke(egui::Stroke::new(1.0, m.edge))
                                        .corner_radius(egui::CornerRadius::same(4))
                                        .inner_margin(egui::Margin::symmetric(10, 4))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(tag).size(12.0).color(m.text),
                                            );
                                        });
                                }
                            });
                            ui.add_space(24.0);
                            let label = match status {
                                Standing::InProgress { .. } => self.learn.say("continue"),
                                Standing::Completed => self.learn.say("space_again"),
                                _ => self.learn.say("start"),
                            };
                            let r = ui.add(
                                egui::Button::new(
                                    egui::RichText::new(label.to_string())
                                        .strong()
                                        .color(m.on_accent),
                                )
                                .fill(m.accent)
                                .min_size(egui::vec2(130.0, 38.0)),
                            );
                            if r.clicked() {
                                let running =
                                    self.learn.running() == Some(entry.lesson.id.as_str());
                                *start = Some((entry.lesson.id.clone(), running));
                            }
                        });
                },
            );
        });
        let _ = Level::Beginner;
    }
}

fn node_state(st: &CourseStanding, current: bool) -> Dot {
    if st.planned {
        Dot::Planned
    } else if st.complete() {
        Dot::Done
    } else if current {
        Dot::Current
    } else {
        Dot::Todo
    }
}

/// The path area's trunk, in screen x.
fn super_trunk(area: egui::Rect) -> f32 {
    area.left() + super::space::TRUNK_X
}

/// The name of a lane course, in a small tag beside its node: to the left for
/// the left lane, to the right for the right one.
fn lane_tag(painter: &egui::Painter, c: egui::Pos2, name: &str, m: &Metal, left: bool) {
    let galley = painter.layout_no_wrap(name.to_owned(), egui::FontId::proportional(13.0), m.ink);
    let w = galley.size().x + 22.0;
    let rect = if left {
        egui::Rect::from_center_size(c - egui::vec2(24.0 + w / 2.0, 0.0), egui::vec2(w, 28.0))
    } else {
        egui::Rect::from_center_size(c + egui::vec2(24.0 + w / 2.0, 0.0), egui::vec2(w, 28.0))
    };
    painter.rect_filled(rect, egui::CornerRadius::same(5), m.panel);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, m.accent),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, m.ink);
}
