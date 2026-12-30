//! The add-on courses on the Learn home: one card per kit under the four levels. A kit that is
//! not installed (or is turned off) says so and opens the Add-ons window at it; an installed one
//! opens its course, the first learning path of its lesson pack.

use eframe::egui;
use novo_addons::Status;
use novo_theme::{addon_art, metals};

use super::space::gradient_strip;
use crate::app::NovoApp;

/// The kits that have a card whether they are installed or not. Their words are in `ui.toml`
/// (`addon_name_<id>`), so a card can be drawn with no add-on and no network. An installed
/// add-on that brings lessons and is not listed here gets a card too.
const KITS: [&str; 7] = [
    "crane-kit",
    "mcc-kit",
    "plc-kit",
    "conveyor-kit",
    "process-pumping",
    "building-kit",
    "controllers",
];

/// Cards in one row, in the four columns of the level tiles above.
const PER_ROW: usize = 4;
const HEADING_H: f32 = 24.0;
/// Room under the last row, where the arrow floats.
const ARROW_H: f32 = 30.0;
const ROW_GAP: f32 = 16.0;

/// One row of cards, from the height of the window.
pub(super) fn card_height(area_h: f32) -> f32 {
    (area_h * 0.26).clamp(146.0, 230.0)
}

/// What the add-on courses take of the first screen under the level tiles: the heading, one
/// row and the arrow.
pub(super) fn band_height(area_h: f32) -> f32 {
    HEADING_H + card_height(area_h) + ARROW_H + 8.0
}

/// The height all rows take beyond that first one.
pub(super) fn extra_height(cards: usize, card_h: f32) -> f32 {
    cards.div_ceil(PER_ROW).saturating_sub(1) as f32 * (card_h + ROW_GAP)
}

/// The first row that is not wholly on screen when the page is scrolled to `shown` (the
/// distance from the top of the page to the bottom of the window); none when all are.
fn next_row(shown: f32, first_row_top: f32, card_h: f32, rows: usize) -> Option<usize> {
    (0..rows).find(|r| first_row_top + *r as f32 * (card_h + ROW_GAP) + card_h > shown + 1.0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum State {
    NotInstalled,
    Off,
    Broken,
    /// Installed and running, no course yet; the track of its lessons so far, if it has any.
    Preparing(Option<String>),
    Course {
        path: String,
        done: usize,
        total: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Card {
    pub id: String,
    pub name: String,
    pub state: State,
}

impl NovoApp {
    pub(super) fn addon_cards(&self) -> Vec<Card> {
        let mut ids: Vec<String> = KITS.iter().map(|s| (*s).to_owned()).collect();
        for report in &self.learn.pack_reports {
            if !report.lessons.is_empty() && !ids.contains(&report.addon_id) {
                ids.push(report.addon_id.clone());
            }
        }
        let mut cards: Vec<Card> = ids.into_iter().map(|id| self.addon_card(id)).collect();
        // What is installed comes first, so it is in the row that shows without scrolling.
        cards.sort_by_key(|c| !matches!(c.state, State::Course { .. } | State::Preparing(_)));
        cards
    }

    fn addon_card(&self, id: String) -> Card {
        let entry = self.wb.addons.set.get(&id);
        let name = if KITS.contains(&id.as_str()) {
            self.learn.say(&format!("addon_name_{id}"))
        } else {
            entry.map_or_else(|| id.clone(), |e| e.display_name().to_owned())
        };
        let state = match entry.map(|e| &e.status) {
            None => State::NotInstalled,
            Some(Status::Disabled) => State::Off,
            Some(Status::Enabled) if !self.wb.addons.stopped.contains_key(&id) => {
                self.addon_course_state(&id)
            }
            Some(_) => State::Broken,
        };
        Card { id, name, state }
    }

    fn addon_course_state(&self, id: &str) -> State {
        let mut reports = self.learn.pack_reports.iter().filter(|r| r.addon_id == id);
        let course = reports.clone().find_map(|r| {
            let path = r.course.as_deref()?;
            self.learn.catalog.paths.iter().find(|p| p.id == path)
        });
        if let Some(path) = course {
            let sum = self.learn.catalog.path_summary(
                self.learn.progress(),
                path,
                self.learn.show_drafts,
            );
            if sum.total > 0 {
                return State::Course {
                    path: path.id.clone(),
                    done: sum.done,
                    total: sum.total,
                };
            }
        }
        let track = reports.find_map(|r| {
            r.lessons
                .iter()
                .find_map(|l| self.learn.catalog.get(l))
                .map(|e| e.lesson.track.clone())
        });
        State::Preparing(track)
    }

    /// The add-on a course belongs to.
    pub(super) fn addon_id_of_course(&self, path: &str) -> Option<String> {
        self.learn
            .pack_reports
            .iter()
            .find(|r| r.course.as_deref() == Some(path))
            .map(|r| r.addon_id.clone())
    }

    /// The name of the add-on a course belongs to.
    pub(super) fn addon_of_course(&self, path: &str) -> Option<String> {
        let id = self.addon_id_of_course(path)?;
        Some(self.addon_card(id).name)
    }

    /// The add-on courses: four to a row in the columns of the level tiles, every row laid
    /// out, so the home page grows with them and scrolls.
    pub(super) fn addon_grid(
        &mut self,
        ui: &mut egui::Ui,
        top_left: egui::Pos2,
        width: f32,
        (tile_w, gap, card_h): (f32, f32, f32),
        cards: &[Card],
    ) {
        if cards.is_empty() {
            return;
        }
        ui.painter().text(
            top_left,
            egui::Align2::LEFT_TOP,
            self.learn.say("addon_row"),
            egui::FontId::proportional(15.0),
            metals::metal("koper").ink,
        );
        let first = top_left + egui::vec2(0.0, HEADING_H);
        let jump = self.learn.addon_jump.take();
        let mut clicked = None;
        for (n, card) in cards.iter().enumerate() {
            let r = egui::Rect::from_min_size(
                first
                    + egui::vec2(
                        (n % PER_ROW) as f32 * (tile_w + gap),
                        (n / PER_ROW) as f32 * (card_h + ROW_GAP),
                    ),
                egui::vec2(tile_w, card_h),
            );
            if n % PER_ROW == 0 && jump.is_some_and(|row| row > 0 && row == n / PER_ROW) {
                let row =
                    egui::Rect::from_min_size(r.min, egui::vec2(width, card_h + ARROW_H + 8.0));
                ui.scroll_to_rect(row, Some(egui::Align::BOTTOM));
            }
            let resp = ui.interact(
                r,
                egui::Id::new(("learn_addon", &card.id)),
                egui::Sense::click(),
            );
            let line = self.addon_line(&card.state);
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    format!("{}: {line}", card.name),
                )
            });
            let action = self.addon_action(&card.state);
            let kind = self.learn.say("addon_course");
            paint_card(ui, r, card, &kind, &line, action.as_deref(), resp.hovered());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                log::info!("Learn: add-on card \"{}\" clicked", card.id);
                clicked = Some(card.clone());
            }
        }
        match clicked.map(|c| (c.state, c.id, c.name)) {
            Some((State::Course { path, .. }, ..)) => {
                self.go(super::Section::Home);
                self.learn.only_path = Some(path);
            }
            Some((State::Preparing(Some(track)), ..)) => self.go(super::Section::Topic(track)),
            Some((State::NotInstalled | State::Off | State::Broken, id, name)) => {
                self.open_addons_for(&id, &name);
            }
            Some((State::Preparing(None), ..)) | None => {}
        }
    }

    /// The arrow at the foot of the window: down to the next row that is out of sight, and
    /// back to the top once the last one shows. `shown` is how far down the page the window
    /// reaches, `first_row_top` where the first row starts on the page.
    pub(super) fn addon_arrow(
        &mut self,
        ui: &mut egui::Ui,
        window: egui::Rect,
        shown: f32,
        first_row_top: f32,
        card_h: f32,
        cards: usize,
    ) {
        let rows = cards.div_ceil(PER_ROW);
        if rows < 2 {
            return;
        }
        let next = next_row(shown, first_row_top + HEADING_H, card_h, rows);
        let (icon, word) = match next {
            Some(_) => (novo_theme::icons::CARET_DOWN, self.learn.say("addon_more")),
            None => (novo_theme::icons::CARET_UP, self.learn.say("addon_back_up")),
        };
        let m = metals::metal("koper");
        let r = egui::Rect::from_center_size(
            egui::pos2(window.center().x, window.bottom() - ARROW_H / 2.0),
            egui::vec2(190.0, ARROW_H - 4.0),
        );
        let button =
            egui::Button::new(egui::RichText::new(format!("{icon}  {word}")).color(m.accent_light))
                .fill(m.panel)
                .stroke(egui::Stroke::new(1.0, m.edge))
                .corner_radius(egui::CornerRadius::same(13));
        if ui.put(r, button).clicked() {
            self.learn.addon_jump = Some(next.unwrap_or(0));
        }
    }

    fn addon_line(&self, state: &State) -> String {
        match state {
            State::NotInstalled => self.learn.say("addon_not_installed"),
            State::Off => self.learn.say("addon_off"),
            State::Broken => self.learn.say("addon_broken"),
            State::Preparing(_) => self.learn.say("addon_preparing"),
            State::Course { done, total, .. } => self.learn.say_with(
                "addon_lessons_done",
                &[("done", &done.to_string()), ("total", &total.to_string())],
            ),
        }
    }

    fn addon_action(&self, state: &State) -> Option<String> {
        Some(match state {
            State::NotInstalled | State::Off | State::Broken => {
                self.learn.say("addon_open_manager")
            }
            State::Preparing(Some(_)) => self.learn.say("addon_see_lessons"),
            State::Preparing(None) => return None,
            State::Course { done, .. } if *done > 0 => self.learn.say("continue"),
            State::Course { .. } => self.learn.say("space_open"),
        })
    }
}

/// A card in the manner of the level tiles: the strip along the top, the kit's own drawing
/// large, the name, and the state with its action at the foot.
fn paint_card(
    ui: &egui::Ui,
    rect: egui::Rect,
    card: &Card,
    kind: &str,
    line: &str,
    action: Option<&str>,
    hovered: bool,
) {
    let installed = matches!(card.state, State::Preparing(_) | State::Course { .. });
    let m = if installed {
        metals::addon(&card.id)
    } else {
        metals::absent()
    };
    let painter = ui.painter();
    let round = egui::CornerRadius::same(6);
    painter.add(
        egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: metals::TILE_SHADOW,
        }
        .as_shape(rect, round),
    );
    painter.rect_filled(rect, round, m.panel);
    let strip = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 6.0));
    gradient_strip(painter, strip, &m);
    let edge = if hovered && action.is_some() {
        egui::Stroke::new(1.5, m.accent_light)
    } else {
        egui::Stroke::new(1.0, m.edge)
    };
    painter.rect_stroke(rect, round, edge, egui::StrokeKind::Inside);
    let painter = ui.painter_at(rect);
    // The kit's own drawing on the left, the words beside it.
    let size = (rect.height() * 0.5)
        .min(rect.width() * 0.3)
        .clamp(52.0, 104.0);
    let art = egui::Rect::from_min_size(
        rect.left_top() + egui::vec2(16.0, 24.0),
        egui::Vec2::splat(size),
    );
    addon_art::paint(&painter, art, addon_art::for_addon(&card.id), m.accent);
    let left = art.right() + 14.0;
    let width = rect.right() - left - 14.0;
    let mut job = egui::text::LayoutJob::simple(
        card.name.clone(),
        egui::FontId::proportional(20.0),
        m.ink,
        width,
    );
    job.wrap.max_rows = 3;
    let name = painter.layout_job(job);
    let name_h = name.size().y;
    let top = rect.top() + 34.0;
    painter.galley(egui::pos2(left, top), name, m.ink);
    painter.text(
        egui::pos2(left, top + name_h + 4.0),
        egui::Align2::LEFT_TOP,
        kind,
        egui::FontId::proportional(12.5),
        m.text,
    );
    // The foot: the state, and the action as the level tiles have it.
    let foot = rect.bottom() - 26.0;
    let pill = action.map(|a| {
        let galley = painter.layout_no_wrap(
            a.to_owned(),
            egui::FontId::proportional(12.5),
            m.accent_light,
        );
        let r = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 16.0 - (galley.size().x + 28.0) / 2.0, foot),
            egui::vec2(galley.size().x + 28.0, 28.0),
        );
        (r, galley)
    });
    painter.text(
        egui::pos2(rect.left() + 18.0, foot),
        egui::Align2::LEFT_CENTER,
        line,
        egui::FontId::proportional(if installed { 12.5 } else { 14.0 }),
        if installed { m.text } else { m.accent_light },
    );
    if let State::Course { done, total, .. } = card.state {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 18.0, rect.bottom() - 50.0),
            egui::vec2(rect.width() - 34.0, 3.0),
        );
        painter.rect_filled(bar, 1.0, m.edge);
        let mut full = bar;
        full.set_width(bar.width() * done as f32 / total.max(1) as f32);
        painter.rect_filled(full, 1.0, m.accent);
    }
    if let Some((r, galley)) = pill {
        let corner = egui::CornerRadius::same(4);
        if installed {
            painter.rect_filled(r, corner, m.accent);
            let word = painter.layout_no_wrap(
                action.unwrap_or_default().to_owned(),
                egui::FontId::proportional(12.5),
                m.on_accent,
            );
            painter.galley(r.center() - word.size() / 2.0, word, m.on_accent);
        } else {
            painter.rect_stroke(
                r,
                corner,
                egui::Stroke::new(1.0, m.accent),
                egui::StrokeKind::Inside,
            );
            painter.galley(r.center() - galley.size() / 2.0, galley, m.accent_light);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_finds_the_next_row_out_of_sight() {
        assert_eq!(extra_height(7, 100.0), 116.0);
        assert_eq!(extra_height(9, 100.0), 232.0);
        // Rows start at 300, 416 and 532; a window reaching 440 shows the first only.
        assert_eq!(next_row(440.0, 300.0, 100.0, 3), Some(1));
        assert_eq!(next_row(516.0, 300.0, 100.0, 3), Some(2));
        assert_eq!(next_row(640.0, 300.0, 100.0, 3), None);
    }

    #[test]
    fn the_band_leaves_the_level_tiles_their_room_on_a_laptop() {
        assert!(600.0 - 36.0 - band_height(600.0) >= 300.0);
    }
}
