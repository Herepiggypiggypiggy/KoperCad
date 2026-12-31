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
const KITS: [(&str, &str); 7] = [
    ("crane-kit", "Crane kit"),
    ("mcc-kit", "MCC and switchgear kit"),
    ("plc-kit", "PLC kit"),
    ("conveyor-kit", "Conveyor and packaging kit"),
    ("process-pumping", "Process and pumping kit"),
    ("building-kit", "Building and installation kit"),
    ("controllers", "Controllers"),
];

/// The name of a kit as the Add-ons list shows it.
fn list_name(id: &str) -> Option<&'static str> {
    KITS.iter().find(|k| k.0 == id).map(|k| k.1)
}

/// A card narrower than this puts its drawing above the name instead of beside it.
const NARROW: f32 = 240.0;
/// The lowest the tallest level tile gets: the shortest one still holds its symbol, its name
/// and its two-row foot apart.
const TILE_MIN: f32 = 320.0;

/// Cards in one row, in the four columns of the level tiles above.
const PER_ROW: usize = 4;
const HEADING_H: f32 = 24.0;
/// The strip under the scrolled page, where the arrow stands.
pub(super) const ARROW_H: f32 = 30.0;
const ROW_GAP: f32 = 16.0;

/// One row of cards, from the height of the window.
pub(super) fn card_height(area_h: f32) -> f32 {
    (area_h * 0.26).clamp(146.0, 230.0)
}

/// What the add-on courses take of the first screen under the level tiles: the heading and
/// one row. The arrow has a strip of its own below the scrolled page, so it covers nothing.
pub(super) fn band_height(card_h: f32) -> f32 {
    HEADING_H + card_h + 8.0
}

/// The first screen of the home page and the height of its tallest level tile. A window too
/// low for the tiles and a row of cards gets a taller page to scroll, never tiles that start
/// above it.
pub(super) fn first_screen(view_h: f32, card_h: f32) -> (f32, f32) {
    let row = band_height(card_h);
    let page = view_h.max(36.0 + TILE_MIN + row);
    (page, (page - 36.0 - row).clamp(TILE_MIN, 560.0))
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
        let mut ids: Vec<String> = KITS.iter().map(|k| k.0.to_owned()).collect();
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
        let name = if list_name(&id).is_some() {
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
        (tile_w, gap, card_h, art_h): (f32, f32, f32, f32),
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
            if n % PER_ROW == 0 && jump == Some(n / PER_ROW + 1) {
                let row = egui::Rect::from_min_size(r.min, egui::vec2(width, card_h + 8.0));
                ui.scroll_to_rect(row, Some(egui::Align::BOTTOM));
            }
            let line = self.addon_line(&card.state);
            let action = self.addon_action(&card.state);
            // A card with nothing to open is not a button.
            let opens = action.is_some();
            let resp = ui.interact(
                r,
                egui::Id::new(("learn_addon", &card.id)),
                if opens {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                },
            );
            resp.widget_info(|| {
                let kind = if opens {
                    egui::WidgetType::Button
                } else {
                    egui::WidgetType::Label
                };
                egui::WidgetInfo::labeled(kind, true, format!("{}: {line}", card.name))
            });
            let kind = self.learn.say("addon_course");
            let words = card_words(ui, (tile_w, art_h), card, &kind, &line, action.as_deref());
            paint_card(ui, r, card, words, opens && resp.hovered());
            if opens && resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if opens && resp.clicked() {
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
                self.open_addons_for(&id, list_name(&id).unwrap_or(&name));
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
            // 0 is the top of the page, `r + 1` is row `r`.
            self.learn.addon_jump = Some(next.map_or(0, |r| r + 1));
        }
    }

    /// The height every card needs so that no words run into each other: the window's usual
    /// height, or more where a name or a state takes more rows.
    pub(super) fn addon_card_height(
        &self,
        ui: &egui::Ui,
        cards: &[Card],
        tile_w: f32,
        usual: f32,
    ) -> f32 {
        let kind = self.learn.say("addon_course");
        cards.iter().fold(usual, |h, card| {
            let line = self.addon_line(&card.state);
            let action = self.addon_action(&card.state);
            let words = card_words(ui, (tile_w, usual), card, &kind, &line, action.as_deref());
            h.max(words.needed.ceil())
        })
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
            State::Course { done, total, .. } if *done > 0 && done < total => {
                self.learn.say("continue")
            }
            State::Course { .. } => self.learn.say("space_open"),
        })
    }
}

fn card_metal(card: &Card) -> metals::Metal {
    if matches!(card.state, State::Preparing(_) | State::Course { .. }) {
        metals::addon(&card.id)
    } else {
        metals::absent()
    }
}

/// The words of a card laid out for its width, and where they go from the top left corner.
struct CardWords {
    art: egui::Rect,
    name: (egui::Pos2, std::sync::Arc<egui::Galley>),
    kind: (egui::Pos2, std::sync::Arc<egui::Galley>),
    line: std::sync::Arc<egui::Galley>,
    pill: Option<std::sync::Arc<egui::Galley>>,
    /// The state stands left of the action; otherwise it has its own row above it.
    beside: bool,
    /// From the foot of the card to the top of the state and the action.
    foot_h: f32,
    /// The lowest card that holds all of it without overlap.
    needed: f32,
}

fn card_words(
    ui: &egui::Ui,
    (width, art_h): (f32, f32),
    card: &Card,
    kind: &str,
    line: &str,
    action: Option<&str>,
) -> CardWords {
    let m = card_metal(card);
    let installed = matches!(card.state, State::Preparing(_) | State::Course { .. });
    let painter = ui.painter();
    let wrapped = |text: &str, size: f32, color: egui::Color32, width: f32| {
        let mut job = egui::text::LayoutJob::simple(
            text.to_owned(),
            egui::FontId::proportional(size),
            color,
            width,
        );
        job.wrap.max_rows = 3;
        painter.layout_job(job)
    };
    // A name is never broken inside a word: where the longest one does not fit beside the
    // drawing it takes a smaller size, and where that is not enough the drawing goes above.
    let widest = |size: f32| {
        card.name
            .split_whitespace()
            .map(|w| {
                painter
                    .layout_no_wrap(w.to_owned(), egui::FontId::proportional(size), m.ink)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
    };
    let beside_art = width - 16.0 - (art_h * 0.5).min(width * 0.3).clamp(52.0, 104.0) - 28.0;
    let narrow = width < NARROW || widest(17.0) > beside_art;
    // Narrow, a long word may still not fit at 17: the name is then as small as it must be.
    let name_size = if !narrow && widest(20.0) <= beside_art {
        20.0
    } else if narrow && widest(17.0) > width - 30.0 {
        (17.0 * (width - 30.0) / widest(17.0) - 0.5).floor()
    } else {
        17.0
    };
    let size = if narrow {
        40.0
    } else {
        (art_h * 0.5).min(width * 0.3).clamp(52.0, 104.0)
    };
    let art = egui::Rect::from_min_size(
        egui::pos2(16.0, if narrow { 18.0 } else { 24.0 }),
        egui::Vec2::splat(size),
    );
    let at = if narrow {
        egui::pos2(16.0, art.bottom() + 8.0)
    } else {
        egui::pos2(art.right() + 14.0, 34.0)
    };
    let text_w = width - at.x - 14.0;
    let name = wrapped(&card.name, name_size, m.ink, text_w);
    let kind_at = egui::pos2(at.x, at.y + name.size().y + 4.0);
    let kind = wrapped(kind, 12.5, m.text, text_w);
    let content = art.bottom().max(kind_at.y + kind.size().y);

    let color = if installed { m.text } else { m.accent_light };
    let line_size = if installed { 12.5 } else { 14.0 };
    let pill = action.map(|a| {
        painter.layout_no_wrap(
            a.to_owned(),
            egui::FontId::proportional(12.5),
            m.accent_light,
        )
    });
    let one_row = wrapped(line, line_size, color, f32::INFINITY);
    let beside = pill
        .as_ref()
        .is_none_or(|p| 18.0 + one_row.size().x + 10.0 + p.size().x + 28.0 + 16.0 <= width);
    let line = if beside && pill.is_some() {
        one_row
    } else {
        wrapped(line, line_size, color, width - 34.0)
    };
    let foot_h = match (&pill, beside) {
        (None, _) => 26.0 + line.size().y / 2.0,
        (Some(_), true) => 40.0,
        (Some(_), false) => 46.0 + line.size().y,
    };
    let bar = if matches!(card.state, State::Course { .. }) {
        11.0
    } else {
        0.0
    };
    CardWords {
        art,
        name: (at, name),
        kind: (kind_at, kind),
        line,
        pill,
        beside,
        foot_h,
        needed: content + 8.0 + bar + foot_h,
    }
}

/// A card in the manner of the level tiles: the strip along the top, the kit's own drawing
/// large, the name, and the state with its action at the foot.
fn paint_card(ui: &egui::Ui, rect: egui::Rect, card: &Card, words: CardWords, hovered: bool) {
    let installed = matches!(card.state, State::Preparing(_) | State::Course { .. });
    let m = card_metal(card);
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
    let edge = if hovered {
        egui::Stroke::new(1.5, m.accent_light)
    } else {
        egui::Stroke::new(1.0, m.edge)
    };
    painter.rect_stroke(rect, round, edge, egui::StrokeKind::Inside);
    let painter = ui.painter_at(rect);
    let origin = rect.min.to_vec2();
    addon_art::paint(
        &painter,
        words.art.translate(origin),
        addon_art::for_addon(&card.id),
        m.accent,
    );
    painter.galley(words.name.0 + origin, words.name.1, m.ink);
    painter.galley(words.kind.0 + origin, words.kind.1, m.text);
    // The foot: the state, and the action as the level tiles have it.
    let foot = rect.bottom() - 26.0;
    let line_h = words.line.size().y;
    let line_top = if words.beside || words.pill.is_none() {
        foot - line_h / 2.0
    } else {
        rect.bottom() - 44.0 - line_h
    };
    painter.galley(egui::pos2(rect.left() + 18.0, line_top), words.line, m.text);
    if let State::Course { done, total, .. } = card.state {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 18.0, rect.bottom() - words.foot_h - 8.0),
            egui::vec2(rect.width() - 34.0, 3.0),
        );
        painter.rect_filled(bar, 1.0, m.edge);
        let mut full = bar;
        full.set_width(bar.width() * done as f32 / total.max(1) as f32);
        painter.rect_filled(full, 1.0, m.accent);
    }
    if let Some(galley) = words.pill {
        let r = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 16.0 - (galley.size().x + 28.0) / 2.0, foot),
            egui::vec2(galley.size().x + 28.0, 28.0),
        );
        let corner = egui::CornerRadius::same(4);
        let at = r.center() - galley.size() / 2.0;
        if installed {
            painter.rect_filled(r, corner, m.accent);
            painter.galley_with_override_text_color(at, galley, m.on_accent);
        } else {
            painter.rect_stroke(
                r,
                corner,
                egui::Stroke::new(1.0, m.accent),
                egui::StrokeKind::Inside,
            );
            painter.galley(at, galley, m.accent_light);
        }
    }
}

#[cfg(test)]
mod golden_tests;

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
        let (page, tall) = first_screen(600.0, card_height(600.0));
        assert_eq!(page, 600.0);
        assert!(tall >= 300.0);
    }

    #[test]
    fn a_low_window_gets_a_taller_page_and_keeps_the_tiles_on_it() {
        for view in [200.0, 340.0, 420.0, 600.0, 900.0] {
            let card = card_height(view);
            let (page, tall) = first_screen(view, card);
            // The tallest tile stands 24 above the band.
            let top = page - 24.0 - band_height(card) - tall;
            assert!(top >= 0.0, "{view}: {top}");
        }
        assert!(first_screen(340.0, card_height(340.0)).0 > 340.0);
    }

    #[test]
    fn a_long_dutch_name_is_never_broken_inside_a_word() {
        let ctx = egui::Context::default();
        novo_theme::apply(&ctx);
        let names = ["MCC en schakelmateriaal", "Transportbanden en verpakking"];
        // The first frame takes the fonts in.
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for name in names {
                    for width in (150..=330).step_by(2) {
                        let card = Card {
                            id: "mcc-kit".to_owned(),
                            name: name.to_owned(),
                            state: State::NotInstalled,
                        };
                        let words = card_words(
                            ui,
                            (width as f32, 155.0),
                            &card,
                            "Cursus",
                            "Nog niet",
                            None,
                        );
                        let rows: Vec<String> =
                            words.name.1.rows.iter().map(|r| r.text()).collect();
                        let whole: Vec<&str> =
                            rows.iter().flat_map(|r| r.split_whitespace()).collect();
                        assert_eq!(
                            whole,
                            name.split_whitespace().collect::<Vec<_>>(),
                            "{width}: {rows:?}"
                        );
                    }
                }
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn the_kit_names_are_the_ones_the_add_ons_list_shows() {
        for (id, name) in KITS {
            let path = format!(
                "{}/../../addons/{id}/pack/manifest.toml",
                env!("CARGO_MANIFEST_DIR")
            );
            let manifest = std::fs::read_to_string(&path).expect(&path);
            assert!(manifest.contains(&format!("name = \"{name}\"")), "{id}");
        }
    }
}
