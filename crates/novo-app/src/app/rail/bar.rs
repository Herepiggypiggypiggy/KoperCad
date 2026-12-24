//! The bottom tool bar of the Schematic workspace: the same rows as the
//! Schematic rail (`schematic::TOOLS`, `ASSISTS`, `PANELS`), laid out in one
//! row along the bottom edge of the drawing, as the tool dock was before the
//! rail. A person chooses the bottom bar or the left rail in Preferences or
//! with the last button of either; only one of them is drawn, so every
//! command keeps one home.
//!
//! Where the user finds it: the bottom of the Schematic workspace, above the
//! status bar.

use eframe::egui::{self, Rect, Stroke, Vec2};
use novo_theme::presentation::Glyph;

use super::{Entry, Look, Rail, Shown};
use crate::theme::ui_palette;

/// The height of the bar.
pub(in crate::app) const HEIGHT: f32 = 44.0;
/// The space between two zones, with the hairline in the middle.
const GAP: f32 = 13.0;

/// What a click on the end button asks for.
pub(in crate::app) const MOVE_ID: &str = "bar.to_left";
/// What a click on the rail's matching foot button asks for.
pub(in crate::app) const TO_BOTTOM_ID: &str = "bar.to_bottom";

/// What stands beside the icons of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Words {
    Full,
    Short,
    None,
}

/// The longest words that fit beside the icons.
pub(in crate::app) fn words_that_fit(ui: &egui::Ui, rail: &Rail) -> Words {
    if fits(ui, rail, false) {
        Words::Full
    } else if fits(ui, rail, true) {
        Words::Short
    } else {
        Words::None
    }
}

/// The width the labelled row needs, from the text itself.
fn fits(ui: &egui::Ui, rail: &Rail, short: bool) -> bool {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut need = 24.0;
    let mut zones = 0;
    for zone in [&rail.tools, &rail.assists, &rail.analysis, &rail.panels] {
        if zone.is_empty() {
            continue;
        }
        zones += 1;
        for entry in zone {
            let text = ui
                .painter()
                .layout_no_wrap(
                    super::bar_word(entry, short).to_owned(),
                    font.clone(),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x;
            need += super::ENTRY + text + 10.0 + 2.0;
        }
    }
    need += GAP * zones as f32 + super::ENTRY + 8.0;
    ui.available_width() >= need
}

/// Draws the bar as the panel above the status bar, with `words` beside the
/// icons (the setting, or what fits).
pub(in crate::app) fn show(ui: &mut egui::Ui, rail: &Rail, words: Words) -> Shown {
    let pal = ui_palette();
    // A card left open by another workspace's rail is shut, not carried over.
    if let Some(open) = super::open_flyout(ui.ctx())
        && !rail
            .tools
            .iter()
            .chain(&rail.assists)
            .chain(&rail.analysis)
            .chain(&rail.panels)
            .any(|e| e.id == open && !e.flyout.is_empty())
    {
        super::set_flyout(ui.ctx(), None);
    }
    let mut shown = Shown {
        clicked: None,
        spots: Vec::new(),
        rect: Rect::NOTHING,
        asked: None,
        content_height: 0.0,
        zones: Rect::NOTHING,
        foot: Rect::NOTHING,
        scrolls: false,
    };
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .inner_margin(egui::Margin::symmetric(8, 4));
    let look = Look {
        words: words != Words::None,
        short: words == Words::Short,
        key: false,
        row: true,
        height: super::ENTRY,
    };
    let panel = egui::Panel::bottom("tool_bar")
        .exact_size(HEIGHT)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            let mut order: Vec<egui::Id> = Vec::new();
            let mut open_entry: Option<(Rect, &Entry)> = None;
            let open = super::open_flyout(ui.ctx());
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                let mut first = true;
                for zone in [&rail.tools, &rail.assists, &rail.analysis, &rail.panels] {
                    if zone.is_empty() {
                        continue;
                    }
                    if !first {
                        separator(ui);
                    }
                    first = false;
                    for entry in zone {
                        let (rect, clicked) = super::entry_button(
                            ui,
                            entry,
                            look,
                            open.as_deref(),
                            &mut order,
                            &mut shown.asked,
                        );
                        if let Some(a) = entry.anchor {
                            shown.spots.push((a, rect, clicked));
                        }
                        if clicked {
                            shown.clicked = Some(entry.id);
                        }
                        if !entry.flyout.is_empty() && open.as_deref() == Some(entry.id) {
                            open_entry = Some((rect, entry));
                        }
                    }
                }
                // The end button: the tools move to the left edge.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let to_left = Entry {
                        id: MOVE_ID,
                        anchor: None,
                        glyph: Glyph::Phosphor(novo_theme::icons::panel::TOOLS_LEFT),
                        label: "Tools left".to_owned(),
                        tip: "Move the tools to the left edge".to_owned(),
                        key: None,
                        active: false,
                        enabled: true,
                        badge: None,
                        flyout: Vec::new(),
                        note: None,
                    };
                    let (_, clicked) = super::entry_button(
                        ui,
                        &to_left,
                        Look {
                            words: false,
                            ..look
                        },
                        None,
                        &mut order,
                        &mut shown.asked,
                    );
                    if clicked {
                        shown.clicked = Some(MOVE_ID);
                    }
                });
            });
            super::arrows(ui, &order, true);
            if let Some((rect, entry)) = open_entry {
                super::flyout(ui.ctx(), rect, entry, &mut shown, true);
            }
        });
    shown.rect = panel.response.rect;
    let ctx = ui.ctx().clone();
    if let Some(id) = shown.asked {
        let now_open = super::open_flyout(&ctx).as_deref() == Some(id);
        super::set_flyout(&ctx, if now_open { None } else { Some(id) });
    } else if let Some(id) = shown.clicked
        && !super::is_flyout_row(rail, id)
    {
        super::set_flyout(&ctx, None);
    }
    if super::open_flyout(&ctx).is_some() {
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !shown.rect.contains(p))
        });
        let card = ctx
            .memory(|m| m.area_rect(egui::Id::new("rail_flyout_card")))
            .unwrap_or(Rect::NOTHING);
        let on_card = ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| card.contains(p));
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            || (outside && !on_card)
        {
            super::set_flyout(&ctx, None);
        }
    }
    shown
}

/// A vertical hairline between two zones.
fn separator(ui: &mut egui::Ui) {
    let pal = ui_palette();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(GAP, super::ENTRY), egui::Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.top() + 6.0..=rect.bottom() - 6.0,
        Stroke::new(1.0, pal.border_subtle),
    );
}
