//! The Learn space: Learn as a place of its own, not a window. Four pages,
//! each painted in the metal of the level you are in (`novo_theme::metals`):
//!
//! * Home: four tiles, Lead, Tin, Aluminium and Koper, rising in height.
//! * Level: a vertical path of courses that forks into two lanes where the
//!   courses can be taken either way round, and the course you picked beside it.
//! * Course: the lessons of one course on a single wire, the next one on a card.
//! * All lessons: the topics and levels list (the older suite pages).
//!
//! The words come from `assets/lessons/ui.toml`; there is one "?" for the
//! whole space (`window_help`). Lanes are only a way of drawing: nothing
//! locks.

use super::addons;
use eframe::egui;
use novo_learn::programme::Course;
use novo_theme::icons;
use novo_theme::metals::{self, Metal};

use super::{Section, Start};
use crate::app::NovoApp;

/// What the space shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Page {
    Home,
    Level(String),
    Course(String),
    All,
    /// The missed questions that are due.
    Review,
    /// What the person has done: levels, topics and the skills practised.
    Progress,
}

/// Distance between nodes on the path.
const STEP: f32 = 56.0;
/// A fork's corner is cut at this size.
const CHAMFER: f32 = 20.0;
/// x of the main path, and of the two lanes, inside the path area.
pub(super) const TRUNK_X: f32 = 270.0;
const LANE_X: [f32; 2] = [190.0, 350.0];

/// One row of the path of a level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    /// A course on the main path (index into the programme's courses).
    Trunk(usize),
    /// Courses in two lanes, left then right, each in order.
    Fork(Vec<usize>, Vec<usize>),
}

/// Groups the courses into rows: a run of lane courses is one fork. A run
/// with only one lane has nothing to choose between and stays on the path.
pub(super) fn rows(courses: &[Course]) -> Vec<Row> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < courses.len() {
        if courses[i].lane.is_none() {
            out.push(Row::Trunk(i));
            i += 1;
            continue;
        }
        let (mut left, mut right) = (Vec::new(), Vec::new());
        while i < courses.len() && courses[i].lane.is_some() {
            if courses[i].lane == Some(2) {
                right.push(i);
            } else {
                left.push(i);
            }
            i += 1;
        }
        if left.is_empty() || right.is_empty() {
            out.extend(left.into_iter().chain(right).map(Row::Trunk));
        } else {
            out.push(Row::Fork(left, right));
        }
    }
    out
}

/// Where a node is, by course index.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PathLayout {
    pub nodes: Vec<(usize, egui::Pos2)>,
    /// Polylines of wire.
    pub wires: Vec<Vec<egui::Pos2>>,
    /// Junction dots.
    pub junctions: Vec<egui::Pos2>,
    /// The capstone ring.
    pub capstone: egui::Pos2,
    pub height: f32,
}

/// Lays the rows out from the top of the path area. Pure, so a test can
/// check it.
pub(super) fn layout(rows: &[Row]) -> PathLayout {
    let mut l = PathLayout::default();
    let mut y = 26.0;
    // The end of the main wire so far.
    let mut end = egui::pos2(TRUNK_X, y);
    let mut first = true;
    let wire_to = |l: &mut PathLayout, end: &mut egui::Pos2, to: egui::Pos2| {
        if (to.y - end.y).abs() > 0.1 {
            l.wires.push(vec![*end, to]);
        }
        *end = to;
    };
    for row in rows {
        match row {
            Row::Trunk(i) => {
                if !first {
                    y += STEP;
                }
                first = false;
                let p = egui::pos2(TRUNK_X, y);
                wire_to(&mut l, &mut end, p);
                l.nodes.push((*i, p));
            }
            Row::Fork(left, right) => {
                let j = y + 46.0;
                let n = left.len().max(right.len()) as f32;
                let first_lane = j + 70.0;
                let last_lane = first_lane + (n - 1.0) * STEP;
                let m = last_lane + 56.0;
                wire_to(&mut l, &mut end, egui::pos2(TRUNK_X, j));
                l.junctions.push(egui::pos2(TRUNK_X, j));
                for (lane, ids) in [left, right].into_iter().enumerate() {
                    let x = LANE_X[lane];
                    let sign = if x > TRUNK_X { 1.0 } else { -1.0 };
                    let d = CHAMFER;
                    l.wires.push(vec![
                        egui::pos2(TRUNK_X, j),
                        egui::pos2(x - sign * d, j),
                        egui::pos2(x, j + d),
                        egui::pos2(x, m - d),
                        egui::pos2(x - sign * d, m),
                        egui::pos2(TRUNK_X, m),
                    ]);
                    for (k, i) in ids.iter().enumerate() {
                        l.nodes
                            .push((*i, egui::pos2(x, first_lane + k as f32 * STEP)));
                    }
                }
                l.junctions.push(egui::pos2(TRUNK_X, m));
                end = egui::pos2(TRUNK_X, m);
                // The next trunk node sits a little under the merge.
                y = m + 50.0 - STEP;
                first = false;
            }
        }
    }
    let cap = egui::pos2(TRUNK_X, if first { y } else { y + STEP + 6.0 });
    wire_to(&mut l, &mut end, cap);
    l.capstone = cap;
    l.height = cap.y + 60.0;
    l
}

/// Writes where a press in Learn landed and what is on top there to the log (B6-11: header
/// buttons that did nothing on one monitor). A press with no line here never reached the app.
fn log_press(ui: &egui::Ui) {
    let ctx = ui.ctx();
    let Some(pos) = ctx
        .input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos())
        })
        .flatten()
    else {
        return;
    };
    let (outer, inner, monitor) = ctx.input(|i| {
        let v = i.viewport();
        (v.outer_rect, v.inner_rect, v.monitor_size)
    });
    log::info!(
        "Learn press at {pos:?}: top layer {:?}, scale {}, screen {:?}, window {outer:?}, \
         inside {inner:?}, monitor {monitor:?}",
        ctx.layer_id_at(pos),
        ctx.pixels_per_point(),
        ctx.content_rect(),
    );
}

/// The header buttons paint their own fill, which hides egui's hover look: without a ring a
/// pointer over them changed nothing on screen. A press inside one is logged with what egui
/// made of it (B6-11).
fn header_probe(ui: &egui::Ui, name: &str, r: &egui::Response, m: &Metal) {
    let ctx = ui.ctx();
    if let Some(pos) = ctx
        .input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos())
        })
        .flatten()
        .filter(|p| r.rect.contains(*p))
    {
        log::info!(
            "Learn press at {pos:?} is inside \"{name}\" {:?}: hovered {}, held {}, enabled {}",
            r.rect,
            r.hovered(),
            r.is_pointer_button_down_on(),
            r.enabled(),
        );
    }
    if r.clicked() {
        log::info!("Learn: \"{name}\" clicked");
    }
    if r.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_stroke(
            r.rect.expand(2.0),
            egui::CornerRadius::same(5),
            egui::Stroke::new(2.0, m.accent_light),
            egui::StrokeKind::Outside,
        );
    }
}

impl NovoApp {
    /// The page the Learn fields say is open.
    pub(in crate::app) fn space_page(&self) -> Page {
        if self.learn.progress_open {
            Page::Progress
        } else if self.learn.review_open {
            Page::Review
        } else if let Some(p) = &self.learn.only_path {
            Page::Course(p.clone())
        } else if self.learn.all_lessons || self.learn.only_track.is_some() {
            Page::All
        } else if let Some(id) = &self.learn.programme {
            Page::Level(id.clone())
        } else {
            Page::Home
        }
    }

    /// The programme a learning path is a course of.
    fn programme_of_path(&self, path: &str) -> Option<String> {
        self.learn
            .catalog
            .programmes
            .iter()
            .find(|p| p.courses.iter().any(|c| c.path.as_deref() == Some(path)))
            .map(|p| p.id.clone())
    }

    pub(super) fn space_metal(&self, page: &Page) -> Metal {
        match page {
            Page::Level(id) => metals::metal(id),
            Page::Course(path) => self
                .programme_of_path(path)
                .map(|id| metals::metal(&id))
                .unwrap_or_else(|| {
                    self.addon_id_of_course(path)
                        .map_or_else(|| metals::metal("tin"), |id| metals::addon(&id))
                }),
            _ => metals::metal("koper"),
        }
    }

    /// Leaves the space and puts its fields back as they start.
    pub(in crate::app) fn close_learn_space(&mut self) {
        self.learn.window = false;
        self.learn.window_drawn = false;
        self.learn.only_track = None;
        self.learn.only_path = None;
        self.learn.programme = None;
        self.learn.all_lessons = false;
        self.learn.review_open = false;
        self.learn.progress_open = false;
        self.learn.level = None;
        self.learn.filter.clear();
    }

    /// One step up: course to level (or home), level and all lessons to home,
    /// home closes the space.
    fn space_up(&mut self, page: &Page) {
        match page {
            Page::Course(path) => match self.programme_of_path(path) {
                Some(id) => self.go(Section::Programme(id)),
                None => self.go(Section::Home),
            },
            Page::Level(_) | Page::All | Page::Review | Page::Progress => self.go(Section::Home),
            Page::Home => self.close_learn_space(),
        }
    }

    /// Paints the Learn space over the whole central area.
    pub(in crate::app) fn learn_space(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let page = self.space_page();
        let metal = self.space_metal(&page);
        self.learn.space_block = None;
        let first_frame = !self.learn.window_drawn;
        self.learn.window_drawn = true;
        let mut start: Start = None;
        let mut up = false;
        let mut to_all = false;
        let mut to_continue = false;
        let mut reload = false;
        let mut reset = false;
        egui::Frame::new()
            .fill(metal.ground)
            .inner_margin(egui::Margin::symmetric(40, 14))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                log_press(ui);
                crate::app::window_help::scope(&ctx, "learn_space", || {
                    self.space_header(ui, &page, &metal, &mut up, &mut to_all, &mut to_continue);
                    ui.add_space(8.0);
                    match &page {
                        Page::Home => self.space_home(ui, &mut start),
                        Page::Review => self.space_review(ui, &metal),
                        Page::Progress => self.space_progress(ui, &metal),
                        Page::Level(id) => self.space_level(ui, id, &metal, &mut start),
                        Page::Course(id) => self.space_course(ui, id, &metal, &mut start),
                        Page::All => {
                            self.space_all(
                                ui,
                                &metal,
                                first_frame,
                                &mut start,
                                &mut reload,
                                &mut reset,
                            );
                        }
                    }
                });
            });
        // The Add-ons window opened from a card takes Escape first.
        let free = !egui::Popup::is_any_open(&ctx)
            && !ctx.egui_wants_keyboard_input()
            && self.wb.addons.manager.is_none();
        let esc =
            free && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if up || esc {
            self.space_up(&page);
        }
        if to_all {
            self.go(Section::Home);
            self.learn.all_lessons = true;
        }
        if to_continue {
            match self.learn.level_offer() {
                Some(entry) if self.learn.running() == Some(entry.lesson.id.as_str()) => {
                    start = Some((entry.lesson.id.clone(), true));
                }
                Some(entry) => start = Some((entry.lesson.id.clone(), false)),
                None => {}
            }
        }
        self.learn.space_pending = (start, reload, reset);
    }

    /// Runs what the space asked for, once the frame's panels are drawn.
    pub(in crate::app) fn learn_window(&mut self, _ctx: &egui::Context) {
        let (start, reload, reset) = std::mem::take(&mut self.learn.space_pending);
        if reload {
            self.learn.reload();
        }
        if reset {
            self.learn.reset_progress();
        }
        if let Some((id, resume)) = start {
            if resume {
                self.continue_lesson();
            } else {
                self.start_lesson(&id);
            }
        }
    }

    /// The top row: back, the title, All lessons, Continue and the one "?".
    fn space_header(
        &mut self,
        ui: &mut egui::Ui,
        page: &Page,
        metal: &Metal,
        up: &mut bool,
        to_all: &mut bool,
        to_continue: &mut bool,
    ) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            let back = match page {
                Page::Home => None,
                Page::Level(_) | Page::All | Page::Review | Page::Progress => {
                    Some(self.learn.say("space_back_home"))
                }
                Page::Course(path) => Some(match self.programme_of_path(path) {
                    Some(id) => self.programme_title(&id),
                    None => self.learn.say("space_back_home"),
                }),
            };
            if let Some(label) = back {
                let r = ui.add(
                    egui::Button::new(
                        egui::RichText::new(format!("{} {label}", icons::CARET_LEFT))
                            .color(metal.text),
                    )
                    .frame(false),
                );
                if r.clicked() {
                    *up = true;
                }
            } else {
                ui.label(
                    egui::RichText::new(self.learn.say("learn"))
                        .size(22.0)
                        .strong()
                        .color(metal.accent_light),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(help) = crate::app::window_help::text(&ctx, "learn_space") {
                    crate::app::window_help::mark(ui, &help);
                }
                let offer = self.learn.level_offer();
                let offered = offer.is_some();
                let word = offer.map_or_else(
                    || self.learn.say("continue"),
                    |e| {
                        if self.learn.offer_begun(&e) {
                            self.learn.continue_word(&e.lesson)
                        } else {
                            self.learn.offer_word(&e)
                        }
                    },
                );
                let label = format!("{} {word}", icons::PLAY);
                let r = ui.add_enabled(
                    offered,
                    egui::Button::new(egui::RichText::new(label).strong().color(metal.on_accent))
                        .fill(metal.accent)
                        .min_size(egui::vec2(110.0, 30.0)),
                );
                header_probe(ui, "Continue", &r, metal);
                if r.clicked() {
                    *to_continue = true;
                }
                let on = *page == Page::All;
                let r = ui.add(
                    egui::Button::new(
                        egui::RichText::new(self.learn.say("space_all_lessons"))
                            .color(metal.accent_light),
                    )
                    .stroke(egui::Stroke::new(1.0, metal.edge))
                    .fill(if on {
                        metal.panel
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .min_size(egui::vec2(100.0, 30.0)),
                );
                header_probe(ui, "All lessons", &r, metal);
                if r.clicked() && !on {
                    *to_all = true;
                }
                if matches!(page, Page::Home)
                    && ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(self.learn.say("space_progress"))
                                    .color(metal.accent_light),
                            )
                            .stroke(egui::Stroke::new(1.0, metal.edge))
                            .fill(egui::Color32::TRANSPARENT)
                            .min_size(egui::vec2(100.0, 30.0)),
                        )
                        .clicked()
                {
                    self.learn.progress_open = true;
                }
            });
        });
        if matches!(page, Page::Home) {
            crate::app::window_help::add(&ctx, self.learn.say("space_help"));
        }
    }

    fn programme_title(&self, id: &str) -> String {
        self.learn
            .catalog
            .programme(id)
            .map(|p| p.title(self.learn.lang).to_owned())
            .unwrap_or_default()
    }

    // ---- Home ---------------------------------------------------------

    fn space_home(&mut self, ui: &mut egui::Ui, start: &mut Start) {
        let lang = self.learn.lang;
        self.review_offer(ui);
        if let Some(entry) = self.learn.level_offer() {
            ui.label(
                egui::RichText::new(self.learn.offer_line(&entry))
                    .color(metals::metal("lead").text),
            );
        }
        let view = ui.available_rect_before_wrap();
        let cards = self.addon_cards();
        let usual = addons::card_height(view.height());
        let jump_top = self.learn.addon_jump == Some(0);
        // The arrow's strip is left free under the scrolled page.
        let strip = if cards.is_empty() {
            0.0
        } else {
            addons::ARROW_H
        };
        let out = egui::ScrollArea::vertical()
            .id_salt("learn_home")
            .auto_shrink([false, false])
            .max_height(view.height() - strip)
            .show(ui, |ui| {
                // The glow of the polished tile reaches above the page's first line.
                if ui.clip_rect().top() >= view.top() - 1.0 && ui.cursor().top() >= view.top() - 1.0
                {
                    let mut clip = ui.clip_rect();
                    clip.min.y -= 40.0;
                    ui.set_clip_rect(clip);
                }
                if jump_top {
                    self.learn.addon_jump = None;
                    ui.scroll_to_rect(
                        egui::Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, 1.0)),
                        Some(egui::Align::TOP),
                    );
                }
                // The first screen: the level tiles and the first row of add-on courses.
                // Room at the right for the scroll bar, beside the last card.
                let width = ui.available_width() - 16.0;
                let gap = (width * 0.032).clamp(18.0, 44.0);
                let tile_w = ((width - 3.0 * gap) / 4.0).clamp(150.0, 330.0);
                let card_h = self.addon_card_height(ui, &cards, tile_w, usual);
                let row = addons::band_height(card_h);
                let (page, tall) = addons::first_screen(view.height() - strip, card_h);
                let area = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, page));
                let total = 4.0 * tile_w + 3.0 * gap;
                let left = area.left() + (area.width() - total) / 2.0;
                let heights = [0.72, 0.80, 0.90, 1.0].map(|f| tall * f);
                let mut open: Option<String> = None;
                for (n, m) in metals::METALS.iter().enumerate() {
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(
                            left + n as f32 * (tile_w + gap),
                            area.bottom() - 24.0 - row - heights[n],
                        ),
                        egui::vec2(tile_w, heights[n]),
                    );
                    let Some(programme) = self.learn.catalog.programme(m.id).cloned() else {
                        continue;
                    };
                    let standing = self.learn.catalog.programme_standing(
                        self.learn.progress(),
                        &programme,
                        self.learn.show_drafts,
                    );
                    // Courses, the same count as the list on the Programmes page.
                    let courses_done = standing.courses.iter().filter(|c| c.complete()).count();
                    let done: usize = standing.courses.iter().map(|c| c.done).sum();
                    let counts = self.learn.say_with(
                        "space_courses_done",
                        &[
                            ("done", &courses_done.to_string()),
                            ("total", &programme.courses.len().to_string()),
                        ],
                    );
                    let action = if done > 0 {
                        self.learn.say("continue")
                    } else {
                        self.learn.say("space_open")
                    };
                    let sub = self.learn.say(&format!("space_sub_{}", m.id));
                    let resp = ui.interact(
                        rect,
                        egui::Id::new(("learn_tile", m.id)),
                        egui::Sense::click(),
                    );
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            programme.title(lang).to_owned(),
                        )
                    });
                    paint_tile(
                        ui,
                        rect,
                        m,
                        programme.title(lang),
                        &sub,
                        &counts,
                        &action,
                        resp.hovered(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        open = Some(m.id.to_owned());
                    }
                }
                let grid = egui::pos2(left, area.bottom() - row);
                self.addon_grid(ui, grid, total, (tile_w, gap, card_h, usual), &cards);
                ui.allocate_rect(
                    egui::Rect::from_min_size(
                        area.min,
                        area.size() + egui::vec2(0.0, addons::extra_height(cards.len(), card_h)),
                    ),
                    egui::Sense::hover(),
                );
                (open, page - row, card_h)
            });
        let shown = out.state.offset.y + out.inner_rect.height();
        let (open, first_row_top, card_h) = out.inner;
        self.addon_arrow(
            ui,
            out.inner_rect.with_max_y(out.inner_rect.bottom() + strip),
            shown,
            first_row_top,
            card_h,
            cards.len(),
        );
        if let Some(id) = open {
            self.go(Section::Programme(id));
        }
        let _ = start;
    }
}

/// One tile of the home page.
#[allow(clippy::too_many_arguments)]
fn paint_tile(
    ui: &egui::Ui,
    rect: egui::Rect,
    m: &Metal,
    title: &str,
    sub: &str,
    counts: &str,
    action: &str,
    hovered: bool,
) {
    let painter = ui.painter();
    let round = egui::CornerRadius::same(6);
    let (fill, ink, quiet) = if m.light_tile {
        (novo_theme::metals::ALUMINIUM_FACE, m.on_accent, m.dim)
    } else {
        (m.panel, m.accent_light, m.text)
    };
    if m.glows {
        for (blur, spread, alpha) in [(90u8, 10u8, 46u8), (40, 4, 70)] {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 0],
                    blur,
                    spread,
                    color: m.accent.gamma_multiply(alpha as f32 / 255.0),
                }
                .as_shape(rect, round),
            );
        }
    } else {
        painter.add(
            egui::epaint::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: novo_theme::metals::TILE_SHADOW,
            }
            .as_shape(rect, round),
        );
    }
    let ground = if m.glows {
        // Dark warm in the middle, darker at the edge.
        m.panel
    } else {
        fill
    };
    painter.rect_filled(rect, round, ground);
    // The metal strip along the top.
    let strip = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 6.0));
    gradient_strip(painter, strip, m);
    let stroke = if hovered {
        egui::Stroke::new(1.5, m.accent_light)
    } else {
        egui::Stroke::new(1.0, if m.light_tile { fill } else { m.edge })
    };
    painter.rect_stroke(rect, round, stroke, egui::StrokeKind::Inside);
    // Atomic number and the four level dashes.
    painter.text(
        rect.left_top() + egui::vec2(22.0, 22.0),
        egui::Align2::LEFT_TOP,
        m.number.to_string(),
        egui::FontId::monospace(12.0),
        if m.light_tile { m.on_accent } else { m.accent },
    );
    for k in 0..4u8 {
        let x = rect.right() - 22.0 - (3 - k) as f32 * 21.0 - 16.0;
        let dash =
            egui::Rect::from_min_size(egui::pos2(x, rect.top() + 26.0), egui::vec2(16.0, 4.0));
        let on = k < m.level;
        let c = if m.light_tile {
            m.on_accent
        } else {
            m.accent_light
        };
        painter.rect_filled(
            dash,
            egui::CornerRadius::same(2),
            if on { c } else { c.gamma_multiply(0.22) },
        );
    }
    // The foot: what is done, and the action. On a narrow tile (a panel docked
    // beside the page) the count moves above the action instead of running into it.
    let action_w = painter
        .layout_no_wrap(action.to_owned(), egui::FontId::proportional(12.5), ink)
        .size()
        .x;
    let count_font = egui::FontId::proportional(12.0);
    let count_w = painter
        .layout_no_wrap(counts.to_owned(), count_font.clone(), quiet)
        .size()
        .x;
    let beside = 22.0 + count_w + 8.0 + action_w + 28.0 + 22.0 <= rect.width();
    // The symbol, large.
    // A short tile takes a smaller symbol, so the name stays clear of the foot.
    let foot_h = if beside { 44.0 } else { 68.0 };
    let size = (rect.width() * 0.46)
        .min((rect.height() - 102.0 - foot_h) / 1.12)
        .clamp(40.0, 132.0);
    let at = rect.left_top() + egui::vec2(20.0, 50.0);
    let font = egui::FontId::proportional(size);
    if m.glows {
        let lit = painter.with_clip_rect(rect);
        let centre = at + egui::vec2(size * 0.45, size * 0.5);
        for k in 0..10 {
            let t = k as f32 / 10.0;
            lit.circle_filled(
                centre,
                size * (1.7 - 1.2 * t),
                m.accent.gamma_multiply(3.0 / 255.0),
            );
        }
        for (r, a) in [(8.0_f32, 7.0_f32), (4.0, 13.0)] {
            for k in 0..8 {
                let t = k as f32 / 8.0 * std::f32::consts::TAU;
                painter.text(
                    at + egui::vec2(t.cos() * r, t.sin() * r),
                    egui::Align2::LEFT_TOP,
                    m.symbol,
                    font.clone(),
                    m.accent.gamma_multiply(a / 255.0),
                );
            }
        }
        // Lighter on top, deeper below: a polished face.
        let split = at.y + size * 0.55;
        let top = painter.with_clip_rect(egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top()),
            egui::pos2(rect.right(), split),
        ));
        top.text(
            at,
            egui::Align2::LEFT_TOP,
            m.symbol,
            font.clone(),
            m.accent_light,
        );
        let bottom = painter.with_clip_rect(egui::Rect::from_min_max(
            egui::pos2(rect.left(), split),
            egui::pos2(rect.right(), rect.bottom()),
        ));
        bottom.text(at, egui::Align2::LEFT_TOP, m.symbol, font, m.accent);
    } else {
        painter.text(
            at,
            egui::Align2::LEFT_TOP,
            m.symbol,
            font,
            if m.light_tile { m.on_accent } else { m.accent },
        );
    }
    // Name and what it is.
    let name_y = at.y + size * 1.12;
    painter.text(
        egui::pos2(rect.left() + 22.0, name_y),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(26.0),
        if m.light_tile { m.on_accent } else { ink },
    );
    painter.text(
        egui::pos2(rect.left() + 22.0, name_y + 32.0),
        egui::Align2::LEFT_TOP,
        sub,
        egui::FontId::proportional(13.0),
        quiet,
    );
    let galley = painter.layout_no_wrap(action.to_owned(), egui::FontId::proportional(12.5), ink);
    painter.text(
        egui::pos2(
            rect.left() + 22.0,
            rect.bottom() - if beside { 28.0 } else { 56.0 },
        ),
        egui::Align2::LEFT_CENTER,
        counts,
        count_font,
        quiet,
    );
    let pill = egui::Rect::from_center_size(
        egui::pos2(
            rect.right() - 22.0 - (galley.size().x + 28.0) / 2.0,
            rect.bottom() - 28.0,
        ),
        egui::vec2(galley.size().x + 28.0, 28.0),
    );
    let round = egui::CornerRadius::same(4);
    if m.light_tile {
        painter.rect_filled(pill, round, m.on_accent);
        painter.galley(
            pill.center() - galley.size() / 2.0,
            painter.layout_no_wrap(
                action.to_owned(),
                egui::FontId::proportional(12.5),
                novo_theme::metals::ALUMINIUM_SHEEN,
            ),
            novo_theme::metals::GLINT,
        );
    } else if m.glows {
        painter.rect_filled(pill, round, m.accent);
        painter.galley(
            pill.center() - galley.size() / 2.0,
            painter.layout_no_wrap(
                action.to_owned(),
                egui::FontId::proportional(12.5),
                m.on_accent,
            ),
            m.on_accent,
        );
    } else {
        painter.rect_stroke(
            pill,
            round,
            egui::Stroke::new(1.0, m.accent),
            egui::StrokeKind::Inside,
        );
        painter.galley(pill.center() - galley.size() / 2.0, galley, m.accent);
    }
    // A polished face catches the light: one soft diagonal band.
    if m.glows {
        let clip = painter.with_clip_rect(rect);
        let w = rect.width();
        let a = rect.left() + w * 0.35;
        let band = vec![
            egui::pos2(a, rect.top()),
            egui::pos2(a + w * 0.22, rect.top()),
            egui::pos2(a + w * 0.22 - w * 0.5, rect.bottom()),
            egui::pos2(a - w * 0.5, rect.bottom()),
        ];
        clip.add(egui::Shape::convex_polygon(
            band,
            novo_theme::metals::KOPER_SHEEN,
            egui::Stroke::NONE,
        ));
    }
}

/// A strip in the metal: plain, or for the polished level a gradient from
/// dark copper through bright to dark.
pub(super) fn gradient_strip(painter: &egui::Painter, rect: egui::Rect, m: &Metal) {
    let stops: [egui::Color32; 5] = if m.glows {
        [m.dim, m.accent_light, m.accent, m.accent_light, m.dim]
    } else {
        [m.dim, m.accent, m.accent_light, m.accent, m.dim]
    };
    let mut mesh = egui::Mesh::default();
    let n = stops.len();
    for (k, c) in stops.iter().enumerate() {
        let x = rect.left() + rect.width() * k as f32 / (n - 1) as f32;
        mesh.colored_vertex(egui::pos2(x, rect.top()), *c);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), *c);
        if k > 0 {
            let i = (k as u32 - 1) * 2;
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 3, i + 2);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

impl NovoApp {
    /// Opens the Learn space on the page of one course.
    pub(in crate::app) fn open_learn_path(&mut self, id: &str) {
        self.open_learn_level("");
        self.learn.programme = None;
        self.learn.only_path = Some(id.to_owned());
    }

    /// Opens the Learn space on a level.
    pub(in crate::app) fn open_learn_level(&mut self, id: &str) {
        self.go(Section::Programme(id.to_owned()));
        self.learn.window = true;
    }

    /// The Learn band of the start screen: the title, what Continue resumes, and the four levels
    /// as small cards in their metals. Clicking a card opens that level. All four are dark, the
    /// metal is only the accent; the level being worked on has its metal edge.
    pub(in crate::app) fn start_learn_card(&mut self, ui: &mut egui::Ui) {
        let lang = self.learn.lang;
        let width = ui.available_width();
        let height = 236.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        let top = metals::metal("koper");
        let round = egui::CornerRadius::same(6);
        let hovered_band = resp.hovered();
        {
            let painter = ui.painter();
            painter.rect_filled(rect, round, top.panel);
            painter.rect_stroke(
                rect,
                round,
                egui::Stroke::new(1.0, if hovered_band { top.accent } else { top.edge }),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.left_top() + egui::vec2(20.0, 16.0),
                egui::Align2::LEFT_TOP,
                self.learn.say("learn"),
                egui::FontId::proportional(20.0),
                top.ink,
            );
        }
        let current = self.learn.level_current().map(|(id, _)| id);
        let offer = self.learn.level_offer();
        let line = offer.as_ref().map(|e| self.learn.offer_line(e));
        painter_text_next(ui, rect, line.as_deref(), &top);
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Learn".to_owned())
        });
        let mut open = None;
        // Continue, top right: the lesson under way, else the next one.
        let mut resume = None;
        if let Some(entry) = &offer {
            let word = self.learn.offer_word(entry);
            let label = format!("{} {word}", icons::PLAY);
            let button = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 20.0 - 120.0, rect.top() + 14.0),
                egui::vec2(120.0, 30.0),
            );
            let r = ui.interact(
                button,
                egui::Id::new("start_learn_continue"),
                egui::Sense::click(),
            );
            r.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, word.clone())
            });
            let p = ui.painter();
            p.rect_filled(
                button,
                egui::CornerRadius::same(4),
                if r.hovered() {
                    top.accent_light
                } else {
                    top.accent
                },
            );
            p.text(
                button.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(13.5),
                top.on_accent,
            );
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r.clicked() {
                resume = Some((
                    entry.lesson.id.clone(),
                    self.learn.running() == Some(entry.lesson.id.as_str()),
                ));
            }
        }
        let gap = 10.0;
        let inner = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 20.0, rect.top() + 68.0),
            egui::pos2(rect.right() - 20.0, rect.bottom() - 16.0),
        );
        let w = (inner.width() - 3.0 * gap) / 4.0;
        for (n, m) in metals::METALS.iter().enumerate() {
            // The cards rise a little from Lead to Koper, bottoms level.
            let h = inner.height() * [0.90, 0.93, 0.96, 1.0][n];
            let card = egui::Rect::from_min_size(
                egui::pos2(inner.left() + n as f32 * (w + gap), inner.bottom() - h),
                egui::vec2(w, h),
            );
            let r = ui.interact(
                card,
                egui::Id::new(("start_learn_chip", m.id)),
                egui::Sense::click(),
            );
            let name = self
                .learn
                .catalog
                .programme(m.id)
                .map(|p| p.title(lang).to_owned())
                .unwrap_or_else(|| m.id.to_owned());
            r.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone())
            });
            let counts = self
                .learn
                .catalog
                .programme(m.id)
                .cloned()
                .map(|programme| {
                    let standing = self.learn.catalog.programme_standing(
                        self.learn.progress(),
                        &programme,
                        self.learn.show_drafts,
                    );
                    let done = standing.courses.iter().filter(|c| c.complete()).count();
                    self.learn.say_with(
                        "space_courses_done",
                        &[
                            ("done", &done.to_string()),
                            ("total", &programme.courses.len().to_string()),
                        ],
                    )
                })
                .unwrap_or_default();
            let sub = self.learn.say(&format!("space_sub_{}", m.id));
            let active = current == Some(m.id);
            let p = ui.painter();
            let rounding = egui::CornerRadius::same(5);
            // The metal edge is the card itself in the accent colour, the body drawn below it with
            // only its bottom corners rounded, so the edge follows the card's rounded corners.
            p.rect_filled(card, rounding, m.accent);
            p.rect_filled(
                egui::Rect::from_min_max(card.min + egui::vec2(0.0, 4.0), card.max),
                egui::CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 5,
                    se: 5,
                },
                if r.hovered() { m.panel } else { m.ground },
            );
            p.rect_stroke(
                card,
                rounding,
                egui::Stroke::new(1.0, if active { m.accent_light } else { m.edge }),
                egui::StrokeKind::Inside,
            );
            // Atomic number top left, the level as dashes top right.
            p.text(
                card.left_top() + egui::vec2(12.0, 14.0),
                egui::Align2::LEFT_TOP,
                m.number.to_string(),
                egui::FontId::monospace(11.0),
                m.text,
            );
            for k in 0..4u8 {
                let x = card.right() - 12.0 - (3 - k) as f32 * 11.0 - 8.0;
                p.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(x, card.top() + 18.0),
                        egui::vec2(8.0, 3.0),
                    ),
                    1.0,
                    if k < m.level { m.accent_light } else { m.edge },
                );
            }
            p.text(
                card.left_top() + egui::vec2(12.0, 32.0),
                egui::Align2::LEFT_TOP,
                m.symbol,
                egui::FontId::proportional(40.0),
                m.accent,
            );
            p.text(
                card.left_bottom() + egui::vec2(12.0, -46.0),
                egui::Align2::LEFT_BOTTOM,
                &name,
                egui::FontId::proportional(15.0),
                m.accent_light,
            );
            p.text(
                card.left_bottom() + egui::vec2(12.0, -30.0),
                egui::Align2::LEFT_BOTTOM,
                sub,
                egui::FontId::proportional(11.5),
                m.text,
            );
            p.text(
                card.left_bottom() + egui::vec2(12.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                counts,
                egui::FontId::proportional(11.5),
                m.text,
            );
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if r.clicked() {
                open = Some(m.id);
            }
        }
        if let Some((id, running)) = resume {
            if running {
                self.continue_lesson();
            } else {
                self.start_lesson(&id);
            }
        } else if let Some(id) = open {
            self.open_learn_level(id);
        } else if resp.clicked() {
            self.learn.window = true;
        }
    }
}

/// The line under the band's title: what Continue resumes.
fn painter_text_next(ui: &egui::Ui, rect: egui::Rect, next: Option<&str>, top: &metals::Metal) {
    ui.painter().text(
        rect.left_top() + egui::vec2(20.0, 44.0),
        egui::Align2::LEFT_TOP,
        next.unwrap_or_default(),
        egui::FontId::proportional(12.5),
        top.text,
    );
}

#[cfg(test)]
mod golden_tests;
