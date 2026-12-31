//! The Level and Course pages of the Learn space (see `space.rs`).

use eframe::egui;
use novo_learn::lesson::Level;
use novo_learn::programme::CourseStanding;
use novo_learn::{Entry, Standing};
use novo_theme::icons;
use novo_theme::metals::Metal;

use super::space::{layout, rows};
use super::{Section, Start, level_key, search_words};
use crate::app::NovoApp;

const PATH_W: f32 = 560.0;
/// The narrowest course panel that still reads; below it the panel goes under the path.
const PANEL_MIN_W: f32 = 340.0;

/// What the last course map paint drew: (names written, courses on the map, tags that left the
/// view). The scene dump reads it for the QA guard scenario.
static MAP_DRAWN: [std::sync::atomic::AtomicUsize; 5] = [
    std::sync::atomic::AtomicUsize::new(0),
    std::sync::atomic::AtomicUsize::new(0),
    std::sync::atomic::AtomicUsize::new(0),
    std::sync::atomic::AtomicUsize::new(0),
    std::sync::atomic::AtomicUsize::new(0),
];

/// The course map's last paint as the scene dump line.
pub(in crate::app) fn map_drawn_line() -> String {
    use std::sync::atomic::Ordering::Relaxed;
    let n = |i: usize| MAP_DRAWN[i].load(Relaxed);
    format!(
        "course map labels shown: {} of {}; tags outside view: {}; name tags opened: {}; names cut short: {}",
        n(0),
        n(1),
        n(2),
        n(3),
        n(4)
    )
}

fn map_count(slot: usize, by: usize) {
    MAP_DRAWN[slot].fetch_add(by, std::sync::atomic::Ordering::Relaxed);
}
pub(in crate::app::learn) const NODE_R: f32 = 15.0;

/// A circle of the path in one of its states.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app::learn) enum Dot {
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
        // Two rows, broken at words: a long name (the capstone's) is written whole instead
        // of ending in an ellipsis; only a name too long for two rows is cut.
        max_rows: 2,
        break_anywhere: false,
        overflow_character: Some('\u{2026}'),
    };
    let galley = painter.layout_job(job);
    if galley.elided {
        map_count(4, 1);
    }
    let rect = anchor.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, color);
}

pub(in crate::app::learn) fn paint_dot(
    painter: &egui::Painter,
    c: egui::Pos2,
    m: &Metal,
    dot: Dot,
    selected: bool,
) {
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
        let courses_done = standing.courses.iter().filter(|c| c.complete()).count();
        // On a wide window the path and the course panel sit centred as one block instead of
        // hugging the left edge; the heading shares the same left margin.
        let panel_w = (ui.available_width() - PATH_W - 8.0).clamp(0.0, 820.0);
        let margin = ((ui.available_width() - PATH_W - 8.0 - panel_w) / 2.0).max(0.0);
        // Too narrow for both side by side (a portrait monitor): the course panel goes under
        // the path, or its words stand one letter per line and Open course is out of reach.
        let narrow = panel_w < PANEL_MIN_W;
        // The symbol, the name and what the level is.
        ui.horizontal(|ui| {
            ui.add_space(margin);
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
                        "{} · {} · {}",
                        self.learn.say(&format!("space_sub_{}", m.id)),
                        self.learn
                            .say_with("space_level_n", &[("n", &m.level.to_string())]),
                        self.learn.say_with(
                            "space_courses_done",
                            &[
                                ("done", &courses_done.to_string()),
                                ("total", &programme.courses.len().to_string()),
                            ],
                        ),
                    ))
                    .color(m.text),
                );
            });
        });
        ui.add_space(6.0);
        let height = ui.available_height().max(200.0);
        let rows = rows(&programme.courses);
        // Courses the layout really puts in a lane. A run with one lane only stays on the
        // trunk (see `rows`), and its names must be written like any trunk course's: the
        // lane flag of the course is not the place (owner: courses 2, 4 and 6 had no name).
        let forked = forked_courses(&rows);
        let lay = layout(&rows);
        let area = ui.max_rect();
        let block_left = ui.cursor().left() + margin;
        let mut block_right = block_left;
        let direction = if narrow {
            egui::Layout::top_down(egui::Align::Min)
        } else {
            egui::Layout::left_to_right(egui::Align::Min)
        };
        let path_h = if narrow {
            lay.height.min(height * 0.6).max(200.0)
        } else {
            height
        };
        let path_w = PATH_W.min(ui.available_width());
        ui.with_layout(direction, |ui| {
            ui.add_space(margin);
            ui.allocate_ui_with_layout(
                egui::vec2(path_w, path_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::both()
                        .id_salt("space_path")
                        .max_height(path_h)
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
                            for slot in &MAP_DRAWN {
                                slot.store(0, std::sync::atomic::Ordering::Relaxed);
                            }
                            for (i, pos) in &lay.nodes {
                                let c = *pos + off;
                                let course = &programme.courses[*i];
                                let st = &standing.courses[*i];
                                let dot = node_state(st, current == Some(*i));
                                let lane = forked.contains(i);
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
                                map_count(1, 1);
                                if !lane {
                                    map_count(0, 1);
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
                                } else {
                                    // A lane course's name is always written beside its node, on
                                    // the outside of its lane (two lines at most). Only a name
                                    // that is cut short is shown whole on hover or selection, in
                                    // place, so a visible name never gets a second copy and the
                                    // tag never covers the neighbouring nodes.
                                    let left = c.x < super_trunk(area);
                                    map_count(0, 1);
                                    let cut = lane_name(
                                        &painter,
                                        c,
                                        name,
                                        m,
                                        left,
                                        sel || dot == Dot::Current,
                                    );
                                    if cut && (r.hovered() || sel) {
                                        lane_full_name(&painter, c, name, m, left);
                                    }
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
            let width = ui.available_width().min(panel_w.max(640.0));
            let height = if narrow {
                ui.available_height().max(200.0)
            } else {
                height
            };
            let panel = ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    // Beside the path the panel fits; under it, it scrolls.
                    egui::ScrollArea::vertical()
                        .id_salt("space_course_panel")
                        .max_height(height)
                        .show(ui, |ui| {
                            self.course_panel(
                                ui,
                                m,
                                &programme.courses[selected],
                                &standing.courses[selected],
                                selected,
                                programme.courses.len(),
                                height,
                                start,
                            )
                        });
                },
            );
            block_right = panel.response.rect.right();
        });
        self.learn.space_block = Some([block_left, block_right, area.left(), area.right()]);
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
                ui.set_min_height((height - 56.0).min(320.0));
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
                let capstone = self
                    .learn
                    .programme
                    .as_deref()
                    .and_then(|id| self.learn.catalog.programme(id))
                    .and_then(|g| g.capstone.clone())
                    .and_then(|id| self.learn.catalog.get(&id).map(|e| e.lesson.clone()));
                if let Some(lesson) = capstone.filter(|l| !l.grade.is_empty()) {
                    self.gate_list(ui, m, &lesson);
                }
                self.selfcheck_list(ui, m, start);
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
            .map(|c| c.code.clone())
            .or_else(|| self.addon_of_course(path_id));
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
        let panel_w = (ui.available_width() - PATH_W + 80.0 - 8.0).clamp(0.0, 820.0);
        let margin = ((ui.available_width() - PATH_W + 80.0 - 8.0 - panel_w) / 2.0).max(0.0);
        // As on the level page: too narrow for both side by side, the panel goes under.
        let narrow = panel_w < PANEL_MIN_W;
        let path_h = if narrow {
            (50.0 * lessons.len() as f32 + 130.0).min(height * 0.6)
        } else {
            height
        };
        let path_w = (PATH_W - 80.0).min(ui.available_width());
        let direction = if narrow {
            egui::Layout::top_down(egui::Align::Min)
        } else {
            egui::Layout::left_to_right(egui::Align::Min)
        };
        let area = ui.max_rect();
        let block_left = ui.cursor().left() + margin;
        let mut block_right = block_left;
        ui.with_layout(direction, |ui| {
            ui.add_space(margin);
            ui.allocate_ui_with_layout(
                egui::vec2(path_w, path_h),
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
                        .max_height(ui.available_height())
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
            let width = ui.available_width().min(panel_w.max(640.0));
            let height = if narrow {
                ui.available_height().max(200.0)
            } else {
                height
            };
            let panel = ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let Some(entry) = lessons.get(selected) else {
                        return;
                    };
                    let status = self.learn.progress().standing(&entry.lesson);
                    let frame = egui::Frame::new()
                        .fill(m.panel)
                        .stroke(egui::Stroke::new(1.0, m.edge))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(28));
                    let panel_ui = |ui: &mut egui::Ui| {
                        frame.show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height((height - 60.0).min(320.0));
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
                            let part_way = self.learn.progress().part_way(&entry.lesson);
                            let label = match status {
                                _ if part_way => self.learn.say("continue"),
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
                                // Do again starts afresh even while the finished card is still open.
                                let running = self.learn.running()
                                    == Some(entry.lesson.id.as_str())
                                    && (status != Standing::Completed || part_way);
                                *start = Some((entry.lesson.id.clone(), running));
                            }
                        });
                    };
                    // Beside the path the panel fits; under it, it scrolls.
                    egui::ScrollArea::vertical()
                        .id_salt("space_lesson_panel")
                        .max_height(height)
                        .show(ui, panel_ui);
                },
            );
            block_right = panel.response.rect.right();
        });
        self.learn.space_block = Some([block_left, block_right, area.left(), area.right()]);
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

/// The courses the layout puts in a lane (the rest are on the trunk, whatever their lane flag).
fn forked_courses(rows: &[super::space::Row]) -> std::collections::HashSet<usize> {
    rows.iter()
        .flat_map(|r| match r {
            super::space::Row::Fork(l, r) => l.iter().chain(r.iter()).copied().collect(),
            super::space::Row::Trunk(_) => Vec::new(),
        })
        .collect()
}

/// A lane course's name, always shown: on the outside of its lane, wrapped to two lines in the
/// room between the node and the edge of the path area.
fn lane_name(
    painter: &egui::Painter,
    c: egui::Pos2,
    name: &str,
    m: &Metal,
    left: bool,
    strong: bool,
) -> bool {
    let room = lane_room(painter.clip_rect(), c, left);
    let ink = if strong { m.ink } else { m.text };
    let mut job = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat::simple(egui::FontId::proportional(13.0), ink),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: room.max(40.0),
        max_rows: 2,
        break_anywhere: false,
        overflow_character: Some('\u{2026}'),
    };
    job.halign = if left {
        egui::Align::RIGHT
    } else {
        egui::Align::LEFT
    };
    let galley = painter.layout_job(job);
    let (at, anchor) = if left {
        (c - egui::vec2(28.0, 0.0), egui::Align2::RIGHT_CENTER)
    } else {
        (c + egui::vec2(28.0, 0.0), egui::Align2::LEFT_CENTER)
    };
    let rect = anchor.anchor_size(at, galley.size());
    // A right-aligned galley already lays its rows out to the left of the point it is drawn at.
    let pos = if left {
        egui::pos2(at.x, rect.min.y)
    } else {
        rect.min
    };
    let cut = galley.elided;
    if cut {
        map_count(4, 1);
    }
    painter.galley(pos, galley, ink);
    cut
}

/// The room between a lane node and the edge of the path area, on the outside of its lane.
fn lane_room(clip: egui::Rect, c: egui::Pos2, left: bool) -> f32 {
    if left {
        c.x - 28.0 - clip.left() - 4.0
    } else {
        clip.right() - c.x - 28.0 - 4.0
    }
}

/// Where the whole name of a lane course goes (before its ground is added): beside the node,
/// on the outside of its lane, as wide as the text and no wider than the room there, and
/// vertically centred on the node. The text size is the galley already wrapped to the room.
fn full_name_rect(clip: egui::Rect, c: egui::Pos2, text: egui::Vec2, left: bool) -> egui::Rect {
    let room = lane_room(clip, c, left).max(40.0);
    let size = egui::vec2(text.x.min(room), text.y);
    let at = if left {
        c - egui::vec2(28.0, 0.0)
    } else {
        c + egui::vec2(28.0, 0.0)
    };
    let anchor = if left {
        egui::Align2::RIGHT_CENTER
    } else {
        egui::Align2::LEFT_CENTER
    };
    anchor.anchor_size(at, size)
}

/// The whole name of a lane course whose written name is cut short, drawn over its own
/// spot beside the node (same side, same width, as many rows as it needs) on an opaque
/// ground. It never goes toward the trunk, so it cannot cover another node or its name.
fn lane_full_name(painter: &egui::Painter, c: egui::Pos2, name: &str, m: &Metal, left: bool) {
    let room = lane_room(painter.clip_rect(), c, left).max(40.0);
    let mut job = egui::text::LayoutJob::single_section(
        name.to_owned(),
        egui::TextFormat::simple(egui::FontId::proportional(13.0), m.ink),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: room,
        max_rows: usize::MAX,
        break_anywhere: false,
        overflow_character: None,
    };
    job.halign = if left {
        egui::Align::RIGHT
    } else {
        egui::Align::LEFT
    };
    let galley = painter.layout_job(job);
    let rect = full_name_rect(painter.clip_rect(), c, galley.size(), left);
    let pos = if left {
        egui::pos2(rect.right(), rect.min.y)
    } else {
        rect.min
    };
    map_count(3, 1);
    if !painter.clip_rect().expand(0.5).contains_rect(rect) {
        map_count(2, 1);
    }
    let ground = rect.expand2(egui::vec2(6.0, 3.0));
    painter.rect_filled(ground, egui::CornerRadius::same(5), m.panel);
    painter.rect_stroke(
        ground,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, m.accent),
        egui::StrokeKind::Inside,
    );
    painter.galley(pos, galley, m.ink);
}

impl NovoApp {
    /// The level of each lesson: the first of Lead, Tin, Aluminium, Koper whose courses list it.
    fn lesson_levels(&self) -> std::collections::HashMap<String, &'static str> {
        let catalog = &self.learn.catalog;
        let drafts = self.learn.show_drafts;
        let mut map = std::collections::HashMap::new();
        for m in novo_theme::metals::METALS.iter() {
            let Some(programme) = catalog.programme(m.id) else {
                continue;
            };
            for pid in programme.courses.iter().filter_map(|c| c.path.as_deref()) {
                let Some(path) = catalog.paths.iter().find(|p| p.id == pid) else {
                    continue;
                };
                for e in catalog.path_lessons(path, drafts) {
                    map.entry(e.lesson.id.clone()).or_insert(m.id);
                }
            }
        }
        map
    }

    /// All lessons: search and level chips on top, then every lesson grouped by topic. Each row
    /// carries the dot and name of its level.
    pub(super) fn space_all(
        &mut self,
        ui: &mut egui::Ui,
        m: &Metal,
        first_frame: bool,
        start: &mut Start,
        reload: &mut bool,
        reset: &mut bool,
    ) {
        // A wide window gets a centred column, not rows that run edge to edge.
        let full = ui.available_width();
        let col = full.min(1100.0);
        let margin = (full - col) / 2.0;
        let area = ui.max_rect();
        let block_left = ui.cursor().left() + margin;
        self.learn.space_block = Some([block_left, block_left + col, area.left(), area.right()]);
        ui.horizontal_top(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_width(col);
                self.space_all_column(ui, m, first_frame, start, reload, reset);
            });
        });
    }

    fn space_all_column(
        &mut self,
        ui: &mut egui::Ui,
        m: &Metal,
        first_frame: bool,
        start: &mut Start,
        reload: &mut bool,
        reset: &mut bool,
    ) {
        let lang = self.learn.lang;
        let levels = self.lesson_levels();
        let mut enter = false;
        // The Learn space is dark in every theme: its own text colour.
        {
            let dark = egui::Visuals::dark();
            let v = ui.visuals_mut();
            v.widgets = dark.widgets;
            v.selection = dark.selection;
            v.extreme_bg_color = m.panel;
            v.text_edit_bg_color = Some(m.panel);
            v.selection.bg_fill = m.accent.gamma_multiply(0.35);
            v.selection.stroke = egui::Stroke::new(1.0, m.accent_light);
            v.override_text_color = None;
        }
        // Typing starts the search when the page has just opened.
        let seen = egui::Id::new("space_all_seen");
        let pass = ui.ctx().cumulative_pass_nr();
        let opened = ui
            .data(|d| d.get_temp::<u64>(seen))
            .is_none_or(|last| last + 2 < pass);
        ui.data_mut(|d| d.insert_temp(seen, pass));
        let first_frame = first_frame || opened;
        ui.horizontal_wrapped(|ui| {
            let hint = self.learn.say("search");
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.learn.filter)
                    .id(egui::Id::new("learn_search"))
                    .hint_text(hint)
                    .desired_width(260.0),
            );
            if first_frame {
                field.request_focus();
            }
            enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            let all_on = self.learn.all_level.is_none();
            if ui
                .selectable_label(all_on, self.learn.say("level_all"))
                .clicked()
            {
                self.learn.all_level = None;
            }
            for lm in novo_theme::metals::METALS.iter() {
                let on = self.learn.all_level == Some(lm.id);
                let name = self
                    .learn
                    .catalog
                    .programme(lm.id)
                    .map(|p| p.title(lang).to_owned())
                    .unwrap_or_else(|| lm.id.to_owned());
                let r = ui.add(egui::Button::selectable(
                    on,
                    egui::RichText::new(format!("     {name}")),
                ));
                let dot = egui::pos2(r.rect.left() + 14.0, r.rect.center().y);
                ui.painter().circle_filled(dot, 4.5, lm.accent);
                if r.clicked() {
                    self.learn.all_level = if on { None } else { Some(lm.id) };
                }
            }
        });
        ui.add_space(8.0);
        let words = search_words(&self.learn.filter);
        let rows: Vec<Entry> = self
            .suite_matches(&Section::Home, &words)
            .into_iter()
            .filter(|e| {
                self.learn
                    .all_level
                    .is_none_or(|id| levels.get(&e.lesson.id).copied() == Some(id))
            })
            .collect();
        if enter && let Some(first) = rows.first() {
            let running = self.learn.running() == Some(first.lesson.id.as_str());
            if !self.learn.is_coming_soon(&first.lesson.id) {
                *start = Some((first.lesson.id.clone(), running));
            }
        }
        let height = (ui.available_height() - 48.0).max(140.0);
        egui::ScrollArea::vertical()
            .id_salt("space_all")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if rows.is_empty() {
                    // The words match lessons at another level: say so, and offer to look there
                    // (walk RW-84: an exact title found nothing under a level chip).
                    let elsewhere = if words.is_empty() || self.learn.all_level.is_none() {
                        0
                    } else {
                        self.suite_matches(&Section::Home, &words).len()
                    };
                    if elsewhere > 0 {
                        let line = self
                            .learn
                            .say_with("no_match_level", &[("n", &elsewhere.to_string())]);
                        ui.weak(line);
                        if ui.button(self.learn.say("level_all")).clicked() {
                            self.learn.all_level = None;
                        }
                        return;
                    }
                    // Drafts are hidden, so their words found nothing (walk B7-69).
                    let drafts = if words.is_empty() || self.learn.show_drafts {
                        0
                    } else {
                        self.learn.show_drafts = true;
                        let n = self.suite_matches(&Section::Home, &words).len();
                        self.learn.show_drafts = false;
                        n
                    };
                    if drafts > 0 {
                        let line = self
                            .learn
                            .say_with("no_match_drafts", &[("n", &drafts.to_string())]);
                        ui.weak(line);
                        if ui.button(self.learn.say("show_drafts")).clicked() {
                            self.learn.show_drafts = true;
                        }
                        return;
                    }
                    ui.weak(self.learn.say(if words.is_empty() {
                        "no_level"
                    } else {
                        "no_match"
                    }));
                    return;
                }
                if self.found_in_steps(&rows, &words) {
                    ui.weak(self.learn.say("found_in_steps"));
                }
                let tracks = self.learn.catalog.tracks.clone();
                for track in &tracks {
                    let of_track: Vec<&Entry> =
                        rows.iter().filter(|e| e.lesson.track == track.id).collect();
                    if of_track.is_empty() {
                        continue;
                    }
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(track.title(lang).to_uppercase())
                            .size(11.5)
                            .strong()
                            .color(m.text),
                    );
                    ui.add_space(4.0);
                    for entry in of_track {
                        let level = levels.get(&entry.lesson.id).copied();
                        self.space_all_row(ui, m, entry, level, start);
                        ui.add_space(4.0);
                    }
                }
                ui.add_space(8.0);
            });
        ui.separator();
        self.suite_footer(ui, reload, reset);
    }

    /// One lesson: status, title, the level dot and name, minutes and the button.
    fn space_all_row(
        &mut self,
        ui: &mut egui::Ui,
        m: &Metal,
        entry: &Entry,
        level: Option<&'static str>,
        start: &mut Start,
    ) {
        let lang = self.learn.lang;
        let lesson = entry.lesson.clone();
        let lm = level.map(novo_theme::metals::metal);
        let coming = self.learn.is_coming_soon(&lesson.id) || entry.project.is_none();
        let standing = self.learn.progress().standing(&lesson);
        let running = self.learn.running() == Some(lesson.id.as_str());
        let row = egui::Frame::new()
            .fill(m.panel)
            .stroke(egui::Stroke::new(
                1.0,
                if running { m.accent } else { m.edge },
            ))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    let c = rect.center();
                    match standing {
                        Standing::Completed => {
                            ui.painter().circle_filled(c, 8.0, m.accent);
                            ui.painter().add(egui::Shape::line(
                                vec![
                                    c + egui::vec2(-3.5, 0.5),
                                    c + egui::vec2(-1.0, 3.0),
                                    c + egui::vec2(4.0, -2.5),
                                ],
                                egui::Stroke::new(1.8, m.on_accent),
                            ));
                        }
                        Standing::InProgress { .. } => {
                            ui.painter()
                                .circle_stroke(c, 8.0, egui::Stroke::new(1.8, m.accent));
                            ui.painter().circle_filled(c, 3.5, m.accent);
                        }
                        _ => {
                            ui.painter()
                                .circle_stroke(c, 8.0, egui::Stroke::new(1.2, m.edge));
                        }
                    }
                    ui.add_space(6.0);
                    let title = egui::RichText::new(lesson.title(lang)).color(if coming {
                        m.text
                    } else {
                        m.ink
                    });
                    ui.label(title).on_hover_text(lesson.summary(lang));
                    if let Some(lm) = &lm {
                        let name = self
                            .learn
                            .catalog
                            .programme(lm.id)
                            .map(|p| p.title(lang).to_owned())
                            .unwrap_or_default();
                        ui.add_space(8.0);
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.5, lm.accent);
                        ui.label(egui::RichText::new(name).size(11.5).color(lm.accent_light));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // A lesson that is finished stays the running one while its Done card is
                        // open; its row still offers Do again, not Continue (walk P2-6, R2-5).
                        let part_way = self.learn.progress().part_way(&lesson);
                        let finished = standing == Standing::Completed && !part_way;
                        let resume = !finished && (running || part_way);
                        let label = if resume {
                            format!("{} {}", icons::PLAY, self.learn.continue_word(&lesson))
                        } else if finished {
                            format!(
                                "{} {}",
                                icons::ARROW_COUNTER_CLOCKWISE,
                                self.learn.say("do_again")
                            )
                        } else {
                            format!("{} {}", icons::PLAY, self.learn.say("start"))
                        };
                        let button = egui::Button::new(label).min_size(egui::vec2(96.0, 26.0));
                        if ui.add_enabled(!coming, button).clicked() {
                            *start = Some((lesson.id.clone(), running && !finished));
                        }
                        if lesson.minutes > 0 {
                            let minutes = self
                                .learn
                                .say_with("space_minutes", &[("n", &lesson.minutes.to_string())]);
                            ui.label(egui::RichText::new(minutes).size(11.5).color(m.text));
                        }
                    });
                });
            });
        if ui.rect_contains_pointer(row.response.rect) {
            ui.painter().rect_stroke(
                row.response.rect,
                egui::CornerRadius::same(6),
                egui::Stroke::new(1.5, m.accent_light),
                egui::StrokeKind::Inside,
            );
        }
    }
}

impl NovoApp {
    /// The level's self-checks: one line each with the gates met, which unfolds to the ticks.
    /// The last step of a self-check sends the learner here to read the score (B7-1143).
    /// Folded, so the lessons stay in view at 1366x768.
    fn selfcheck_list(&self, ui: &mut egui::Ui, m: &Metal, start: &mut Start) {
        let drafts = self.learn.show_drafts;
        let lessons: Vec<std::sync::Arc<novo_learn::Lesson>> = self
            .learn
            .programme
            .as_deref()
            .and_then(|id| self.learn.catalog.programme(id))
            .map(|g| {
                g.selfcheck
                    .iter()
                    .filter_map(|id| self.learn.catalog.get(id))
                    .filter(|e| drafts || e.lesson.status == novo_learn::Status::Ready)
                    .map(|e| e.lesson.clone())
                    .collect()
            })
            .unwrap_or_default();
        for lesson in lessons {
            let title = lesson.title(self.learn.lang).to_owned();
            let id = ui.make_persistent_id(("selfcheck_gates", &lesson.id));
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    if ui
                        .link(egui::RichText::new(title).color(m.accent_light))
                        .clicked()
                    {
                        let running = self.learn.running() == Some(lesson.id.as_str());
                        *start = Some((lesson.id.clone(), running));
                    }
                    if !lesson.grade.is_empty() {
                        ui.label(egui::RichText::new(self.gates_met(&lesson)).color(m.text));
                    }
                })
                .body(|ui| self.gate_ticks(ui, &lesson));
        }
    }

    fn gates_met(&self, lesson: &novo_learn::Lesson) -> String {
        let record = self.learn.progress().grades.get(&lesson.id);
        let (met, total) = record.map_or((0, lesson.grade.len()), |r| r.score());
        self.learn.say_with(
            "gates_met",
            &[("met", &met.to_string()), ("total", &total.to_string())],
        )
    }

    /// The capstone's gates, under its name: how many are met, each with a tick.
    fn gate_list(&self, ui: &mut egui::Ui, m: &Metal, lesson: &novo_learn::Lesson) {
        let p = crate::theme::ui_palette();
        ui.add_space(6.0);
        let line = format!(
            "{} \u{b7} {}",
            lesson.title(self.learn.lang),
            self.gates_met(lesson)
        );
        ui.label(egui::RichText::new(line).color(m.text));
        // SO-12: the count alone never said what a gate is.
        ui.label(
            egui::RichText::new(self.learn.say("gates_explain"))
                .size(11.5)
                .color(p.text_tertiary),
        );
        self.gate_ticks(ui, lesson);
    }

    fn gate_ticks(&self, ui: &mut egui::Ui, lesson: &novo_learn::Lesson) {
        let p = crate::theme::ui_palette();
        let record = self.learn.progress().grades.get(&lesson.id);
        ui.horizontal_wrapped(|ui| {
            for gate in &lesson.grade {
                let ok = record.is_some_and(|r| r.met.contains(gate));
                let (icon, colour) = if ok {
                    (icons::CHECK_CIRCLE, p.success)
                } else {
                    (icons::CIRCLE, p.text_tertiary)
                };
                // One label per gate, its words joined by no-break spaces, so the tick and the
                // whole name wrap to the next line together (a tick at the end of a row with its
                // name on the next one read as two things).
                let name = self
                    .learn
                    .say(&novo_learn::grade::gate_key(gate))
                    .replace(' ', "\u{a0}");
                let font = egui::TextStyle::Body.resolve(ui.style());
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    &format!("{icon}\u{a0}"),
                    0.0,
                    egui::TextFormat::simple(font.clone(), colour),
                );
                job.append(
                    &name,
                    0.0,
                    egui::TextFormat::simple(font, ui.visuals().text_color()),
                );
                ui.label(job);
                ui.add_space(6.0);
            }
        });
    }
}

#[cfg(test)]
mod lane_tag_tests {
    use super::*;

    fn area() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(100.0, 0.0), egui::vec2(560.0, 400.0))
    }

    /// The tag never goes toward the trunk and never leaves the view, for any node position,
    /// either lane and any text size: it stays on the outside of its node or is cut to the room.
    #[test]
    fn a_full_name_stays_outside_its_node_and_inside_the_view() {
        for node_x in [140.0, 200.0, 300.0, 400.0, 560.0, 640.0] {
            let c = egui::pos2(node_x, 100.0);
            for left in [true, false] {
                for w in [60.0, 150.0, 230.0, 400.0, 900.0] {
                    for h in [16.0, 32.0, 64.0] {
                        let r = full_name_rect(area(), c, egui::vec2(w, h), left);
                        if left {
                            assert!(r.right() <= c.x - 28.0 + 0.01, "{r:?} toward trunk");
                        } else {
                            assert!(r.left() >= c.x + 28.0 - 0.01, "{r:?} toward trunk");
                        }
                        if lane_room(area(), c, left) >= 40.0 {
                            assert!(
                                r.left() >= area().left() - 0.01
                                    && r.right() <= area().right() + 0.01,
                                "node {node_x} left {left} {w}x{h}: {r:?} leaves the view"
                            );
                        }
                        assert!((r.center().y - c.y).abs() < 0.01);
                    }
                }
            }
        }
    }

    /// Owner's picture: hovering node 6 (name already shown to its right) opened a tag to
    /// the left, and node 2's tag lay over node 5. The room is always on the outside.
    #[test]
    fn the_room_is_on_the_outside_of_the_lane() {
        let clip = egui::Rect::from_min_size(egui::pos2(100.0, 0.0), egui::vec2(560.0, 400.0));
        let c = egui::pos2(400.0, 100.0);
        assert_eq!(lane_room(clip, c, true), 400.0 - 28.0 - 100.0 - 4.0);
        assert_eq!(lane_room(clip, c, false), 660.0 - 400.0 - 28.0 - 4.0);
    }

    /// Owner: on a vertical path courses 2, 4 and 6 had no name. A run of lane courses with one
    /// lane only stays on the trunk, so it is written like a trunk course.
    #[test]
    fn a_one_sided_lane_run_is_on_the_trunk_and_not_a_fork() {
        use super::super::space::Row;
        let rows = vec![
            Row::Trunk(0),
            Row::Trunk(1),
            Row::Fork(vec![2], vec![3]),
            Row::Trunk(4),
        ];
        let forked = forked_courses(&rows);
        assert!(forked.contains(&2) && forked.contains(&3));
        for trunk in [0, 1, 4] {
            assert!(!forked.contains(&trunk), "course {trunk} is on the trunk");
        }
    }
}
