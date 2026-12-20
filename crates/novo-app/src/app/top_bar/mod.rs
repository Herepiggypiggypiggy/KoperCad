//! The pieces of the top bar that are buttons and pills of their own
//! (docs/design/visual-redesign.md section 3.1): undo and redo, and the page
//! switcher behind the breadcrumb. The menus are in `menu_bar.rs`, the
//! workspace segment in `workspace.rs`.

use eframe::egui;
use novo_theme::icons;

use super::NovoApp;
use crate::actions::Action;

/// What the page switcher remembers between frames.
#[derive(Default)]
pub(super) struct PageSwitcher {
    pub(super) filter: String,
    /// The popup was open last frame.
    pub(super) was_open: bool,
    fresh: bool,
}

/// `text` cut to `chars` characters with an ellipsis.
pub(super) fn cut(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.to_owned();
    }
    let kept: String = text.chars().take(chars.saturating_sub(1)).collect();
    format!("{kept}…")
}

/// Height of a symbol tile in the top bar: a large icon over a short caption.
pub(super) const TILE_HEIGHT: f32 = 46.0;

/// The colour of a tile's icon and caption: an enabled one reads as a button
/// (primary text), a disabled one is the dimmed tertiary text, so Undo and
/// Redo show at a glance which one can be used.
pub(super) fn tile_color(pal: &novo_theme::Palette, enabled: bool) -> egui::Color32 {
    if enabled {
        pal.text_primary
    } else {
        pal.text_tertiary
    }
}

/// A top bar button: the icon large, a short caption under it (`None` when
/// the bar is too narrow for words; the name is then in the tooltip).
pub(super) fn tile(
    ui: &mut egui::Ui,
    icon: &str,
    caption: Option<&str>,
    enabled: bool,
) -> egui::Response {
    let pal = crate::theme::ui_palette();
    let font = egui::FontId::proportional(11.5);
    let color = tile_color(pal, enabled);
    let galley = caption.map(|c| ui.painter().layout_no_wrap(c.to_owned(), font, color));
    let width = galley
        .as_ref()
        .map_or(40.0, |g| (g.size().x + 10.0).max(40.0));
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, TILE_HEIGHT),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let rounding = egui::CornerRadius::same(8);
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, rounding, pal.hover);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            rounding,
            egui::Stroke::new(if pal.high_contrast { 2.5 } else { 2.0 }, pal.accent),
            egui::StrokeKind::Inside,
        );
    }
    let icon_y = rect.top()
        + if galley.is_some() {
            17.0
        } else {
            TILE_HEIGHT / 2.0
        };
    ui.painter().text(
        egui::pos2(rect.center().x, icon_y),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(22.0),
        if enabled && response.hovered() {
            pal.text_strong
        } else {
            color
        },
    );
    if let Some(galley) = galley {
        ui.painter().galley(
            egui::pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.bottom() - galley.size().y - 5.0,
            ),
            galley,
            color,
        );
    }
    response
}

/// Widest the switcher's list is, and the most rows it shows before it scrolls.
const SWITCHER_WIDTH: f32 = 360.0;
const SWITCHER_ROWS: f32 = 10.0;

impl NovoApp {
    /// Undo and redo as icon buttons beside the mark. They are grey while
    /// there is nothing to undo or redo; the tooltip names the key.
    pub(super) fn undo_redo_buttons(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) {
        if !self.is_open() {
            return;
        }
        for (action, icon, name) in [
            (Action::Undo, icons::ARROW_U_UP_LEFT, "Undo"),
            (Action::Redo, icons::ARROW_U_UP_RIGHT, "Redo"),
        ] {
            let enabled = self.is_enabled(action);
            let response = tile(ui, icon, Some(name), enabled);
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
            let keys = action
                .shortcut()
                .map(|s| ui.ctx().format_shortcut(&s))
                .unwrap_or_default();
            let response = if enabled {
                response.on_hover_text(format!("{name} ({keys})"))
            } else {
                response.on_hover_text(format!(
                    "{name} ({keys}): nothing to {} yet",
                    name.to_lowercase()
                ))
            };
            // Lessons point at Undo and Redo by the ids the rail used to carry.
            let anchor = if matches!(action, Action::Undo) {
                "dock.undo"
            } else {
                "dock.redo"
            };
            self.anchor_response(anchor, &response, name);
            if response.clicked() {
                picked.push(action);
            }
        }
    }

    /// The caret after the page in the breadcrumb: a switcher with a search
    /// field, the pages of the project and an "Add page" row. Picking a page
    /// shows it; the breadcrumb's page name still opens the outline.
    pub(super) fn page_switcher_button(&mut self, ui: &mut egui::Ui) {
        let pal = crate::theme::ui_palette();
        let caret = ui.add(
            egui::Button::new(egui::RichText::new(icons::CARET_DOWN).color(pal.text_secondary))
                .frame(false),
        );
        caret.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Switch page")
        });
        self.anchor_response("page.switcher", &caret, "Page switcher");
        let id = egui::Popup::default_response_id(&caret);
        let open = egui::Popup::is_id_open(ui.ctx(), id);
        if open && !self.wb.shell.page_switcher.was_open {
            self.wb.shell.page_switcher.filter.clear();
            self.wb.shell.page_switcher.fresh = true;
        }
        self.wb.shell.page_switcher.was_open = open;
        let caret = caret.on_hover_text("Switch page");
        egui::Popup::menu(&caret)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.page_switcher_ui(ui));
    }

    fn page_switcher_ui(&mut self, ui: &mut egui::Ui) {
        let pal = crate::theme::ui_palette();
        ui.set_width(SWITCHER_WIDTH);
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.wb.shell.page_switcher.filter)
                .hint_text(format!("{} Find a page", icons::MAGNIFYING_GLASS))
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut self.wb.shell.page_switcher.fresh) {
            search.request_focus();
        }
        let words: Vec<String> = self
            .wb
            .shell
            .page_switcher
            .filter
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let rows: Vec<_> = self
            .page_rows()
            .into_iter()
            .filter(|r| {
                let label = r.label.to_lowercase();
                words.iter().all(|w| label.contains(w.as_str()))
            })
            .collect();
        let current = self.current_page;
        let sheet = self.wb.sheet_windows.sheet;
        let mut pick = None;
        // Enter in the field opens the first match.
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        if enter && let Some(first) = rows.first() {
            pick = Some((first.page, first.sheet));
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .max_height(SWITCHER_ROWS * 28.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.label(egui::RichText::new("No page matches").color(pal.text_secondary));
                }
                for row in &rows {
                    let here = current == Some(row.page) && sheet == row.sheet;
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Sense::click(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            here,
                            row.label.as_str(),
                        )
                    });
                    if here {
                        ui.painter().rect_filled(rect, 4, pal.accent_wash);
                        let bar =
                            egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
                        ui.painter().rect_filled(bar, 1, pal.accent);
                    } else if response.hovered() {
                        ui.painter().rect_filled(rect, 4, pal.hover);
                    }
                    ui.painter().text(
                        egui::pos2(rect.left() + 10.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        cut(&row.label, 44),
                        egui::TextStyle::Body.resolve(ui.style()),
                        if here {
                            pal.text_strong
                        } else {
                            pal.text_primary
                        },
                    );
                    if response.clicked() {
                        pick = Some((row.page, row.sheet));
                    }
                }
            });
        ui.separator();
        if ui
            .button(format!("{} Add page", icons::PLUS))
            .on_hover_text("Add a page after this one")
            .clicked()
        {
            self.wb.queued.push("page.new");
            ui.close();
        }
        if let Some((page, sheet)) = pick {
            self.show_sheet(page, sheet);
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests;
