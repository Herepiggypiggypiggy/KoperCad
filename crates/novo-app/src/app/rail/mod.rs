//! The tool rail (docs/design/visual-redesign.md section 3.2): a narrow column
//! on the left of a workspace with three zones separated by hairlines, tools
//! (what the cursor does), assists (what the program does for you) and panels
//! (toggles). It knows nothing about any workspace: the app hands it
//! [`Entry`] values built from command ids and reads back what was clicked.
//!
//! A corner notch marks an entry with a flyout, a small card beside the rail.
//! Click opens it, Esc or a click elsewhere closes it, a second click on the
//! entry toggles it. The rail expands (icon, name and key) with the button at
//! its foot. Everything is reachable from the keyboard: Tab, the up and down
//! arrows between entries, Enter, Esc. High contrast draws a border on every
//! entry and the focus ring is a heavy outline, not a colour. Nothing
//! animates, so Reduce motion needs no branch.

use eframe::egui::{self, Align, Layout, Rect, Sense, Stroke, Vec2};
use novo_theme::kit::{Picture, Tooltip, pictures};
use novo_theme::presentation::Glyph;

use crate::theme::ui_palette;

pub(in crate::app) mod bar;
pub(in crate::app) mod cabinet;
pub(in crate::app) mod reports;
pub(in crate::app) mod schematic;
pub(in crate::app) mod three_d;

/// The collapsed width of the rail.
pub(super) const WIDTH: f32 = 48.0;
/// The expanded width of the rail.
pub(super) const WIDTH_EXPANDED: f32 = 228.0;
/// The height of one entry (a 24 pt icon with room around it).
pub(super) const ENTRY: f32 = 34.0;
/// The height of one entry of a rail too short for full ones.
const ENTRY_COMPACT: f32 = 28.0;
/// The two heights with touch-sized rows.
const ENTRY_TOUCH: f32 = 44.0;
const ENTRY_TOUCH_COMPACT: f32 = 36.0;
/// The side of the icon inside an entry.
const ICON: f32 = 20.0;
/// At most this many entries in one zone (design doc section 2, count test).
#[cfg(test)]
pub(super) const MAX_PER_ZONE: usize = 6;

/// How an entry is laid out: in the left rail (a column, names when it is
/// expanded) or in the bottom tool bar (a row, a word beside the icon when
/// there is room).
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    /// A word beside the icon.
    pub words: bool,
    /// The key cap at the right of the word (the rail only).
    pub key: bool,
    /// The entry is as wide as its icon and word, not as the column.
    pub row: bool,
    /// The height of the entry.
    pub height: f32,
    /// The bar is tight: paint the short word ([`bar_word`]).
    pub short: bool,
}

impl Look {
    pub(super) fn rail(expanded: bool) -> Self {
        Self {
            words: expanded,
            key: expanded,
            row: false,
            height: ENTRY,
            short: false,
        }
    }
}

/// The word painted beside an icon when the bottom bar is too narrow for
/// full names. The tooltip and the accessible name stay the full one.
pub(super) fn bar_word(entry: &Entry, short: bool) -> &str {
    match entry.id {
        _ if !short => &entry.label,
        "tool.place" => "Place",
        "draw.text" => "Text",
        "proposal.accept_all" => "Accept",
        "draw.tidy" => "Tidy",
        "xref.link" => "Link",
        "macro.place" => "Macro",
        "sim.live" => "Live",
        "sim.faults" => "Faults",
        "check.next_problem" => "Jump",
        _ => &entry.label,
    }
}

/// The entry height that lets `rail` stand in `free` points without
/// scrolling: full when it fits, compact when it does not.
pub(super) fn entry_height(rail: &Rail, free: f32, touch: bool) -> f32 {
    let (full, compact) = if touch {
        (ENTRY_TOUCH, ENTRY_TOUCH_COMPACT)
    } else {
        (ENTRY, ENTRY_COMPACT)
    };
    let zones = [&rail.tools, &rail.assists, &rail.analysis, &rail.panels];
    let rows: usize = zones.iter().map(|z| z.len()).sum();
    let lines = zones
        .iter()
        .filter(|z| !z.is_empty())
        .count()
        .saturating_sub(1);
    let need = rows as f32 * (full + 2.0) + lines as f32 * 9.0;
    if need + foot_height(rail.history.len(), full) <= free {
        full
    } else {
        compact
    }
}

/// A count on an entry. Warning coloured only when `warn` (issues); the
/// tooltip says it in words, so the badge is never the only carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Badge {
    pub count: usize,
    pub warn: bool,
}

/// One row of a flyout.
#[derive(Clone, Debug)]
pub(super) struct FlyEntry {
    /// What a click reports.
    pub id: &'static str,
    /// The lesson anchor of the row, if it has one.
    pub anchor: Option<&'static str>,
    pub glyph: Glyph,
    pub label: String,
    pub tip: String,
    pub key: Option<String>,
    /// The choice in force, marked with a tick and the accent wash.
    pub current: bool,
    pub enabled: bool,
    /// A caption printed above this row (a new group in the card).
    pub caption: Option<&'static str>,
}

/// One entry of the rail.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    /// A command id, or a rail-local id; what a click reports.
    pub id: &'static str,
    /// The lesson anchor of the entry, if it has one.
    pub anchor: Option<&'static str>,
    pub glyph: Glyph,
    pub label: String,
    pub tip: String,
    pub key: Option<String>,
    /// The tool in hand, or the panel that is open.
    pub active: bool,
    pub enabled: bool,
    pub badge: Option<Badge>,
    /// Non-empty: the entry has a flyout.
    pub flyout: Vec<FlyEntry>,
    /// A line printed under the flyout rows (a count, for instance).
    pub note: Option<String>,
}

/// The entries of one rail, by zone. `history` is the foot cluster that
/// holds undo and redo until the top bar (lane V2a) takes them over.
#[derive(Clone, Debug, Default)]
pub(super) struct Rail {
    pub tools: Vec<Entry>,
    pub assists: Vec<Entry>,
    pub analysis: Vec<Entry>,
    pub panels: Vec<Entry>,
    pub history: Vec<Entry>,
}

/// What a frame of the rail reports.
#[derive(Debug)]
pub(super) struct Shown {
    /// The entry or flyout row that was clicked or activated by the keyboard.
    pub clicked: Option<&'static str>,
    /// Where lesson anchors are: id, rect, clicked.
    pub spots: Vec<(&'static str, Rect, bool)>,
    /// The panel's own rect.
    pub rect: Rect,
    /// An entry whose flyout was asked for: the notch, a right click, or a
    /// click on the tool already in hand.
    pub asked: Option<&'static str>,
    /// The height the entries needed, for the fit test.
    pub content_height: f32,
    /// Where the scrolling zones are drawn.
    pub zones: Rect,
    /// Where the foot (history and the expand button) is drawn.
    pub foot: Rect,
    /// The zones need scrolling at this window height.
    pub scrolls: bool,
}

/// The height of the foot: the expand button, the history entries and the
/// hairline above them, with the spacing between.
pub(super) fn foot_height(history: usize, entry: f32) -> f32 {
    (history as f32 + 1.0) * (entry + 2.0) + 9.0
}

/// Splits the free area of the rail into the scrolling zones above and the
/// foot below. The foot always gets its full height, so it never sits over
/// the zones; the zones get what is left and scroll.
fn split(free: Rect, history: usize, entry: f32) -> (Rect, Rect) {
    let foot = foot_height(history, entry).min(free.height());
    let foot_rect = Rect::from_min_max(egui::pos2(free.left(), free.bottom() - foot), free.max);
    let zones_rect = Rect::from_min_max(
        free.min,
        egui::pos2(free.right(), foot_rect.top().max(free.top())),
    );
    (zones_rect, foot_rect)
}

fn flyout_id() -> egui::Id {
    egui::Id::new("rail_flyout")
}

/// The id of the flyout that is open, if any.
pub(super) fn open_flyout(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(flyout_id()))
}

pub(super) fn set_flyout(ctx: &egui::Context, id: Option<&str>) {
    ctx.data_mut(|d| {
        if let Some(id) = id {
            d.insert_temp(flyout_id(), id.to_owned());
        } else {
            d.remove::<String>(flyout_id());
        }
    });
}

/// Opens the flyout of entry `id` (an entry whose click is only to open it).
pub(super) fn open(ctx: &egui::Context, id: &str) {
    set_flyout(ctx, Some(id));
}

/// Closes any open flyout (a tool was picked elsewhere, the workspace
/// changed).
pub(super) fn close_flyout(ctx: &egui::Context) {
    set_flyout(ctx, None);
}

/// Opens the flyout of `id`, or closes it when it is the one open (an entry
/// whose click has nothing to run but its card).
pub(super) fn toggle_flyout(ctx: &egui::Context, id: &str) {
    let open = open_flyout(ctx).as_deref() == Some(id);
    set_flyout(ctx, if open { None } else { Some(id) });
}

/// Shows the rail as the left panel of `ui` and reports what happened.
pub(super) fn show(ui: &mut egui::Ui, rail: &Rail, expanded: &mut bool) -> Shown {
    let pal = ui_palette();
    // A card left open by another workspace's rail is shut, not carried over.
    if let Some(open) = open_flyout(ui.ctx())
        && !rail
            .tools
            .iter()
            .chain(&rail.assists)
            .chain(&rail.analysis)
            .chain(&rail.panels)
            .chain(&rail.history)
            .any(|e| e.id == open && !e.flyout.is_empty())
    {
        set_flyout(ui.ctx(), None);
    }
    let width = if *expanded { WIDTH_EXPANDED } else { WIDTH };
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
        .inner_margin(egui::Margin::symmetric(6, 4));
    let panel = egui::Panel::left("rail")
        .exact_size(width)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
            let mut order: Vec<egui::Id> = Vec::new();
            let mut anchors_of_open: Option<(Rect, &Entry)> = None;
            let open = open_flyout(ui.ctx());
            // The foot first, from the bottom up, so the zones above it get
            // what is left; the zones scroll rather than clip on a short
            // window.
            let free = ui.available_rect_before_wrap();
            let touch = ui.spacing().interact_size.y >= novo_canvas::widget::TOUCH_ROW_HEIGHT;
            let height = entry_height(rail, free.height(), touch);
            let look = Look {
                height,
                ..Look::rail(*expanded)
            };
            let (zones_rect, foot_rect) = split(free, rail.history.len(), height);
            shown.zones = zones_rect;
            shown.foot = foot_rect;
            let mut used = 0.0;
            ui.scope_builder(egui::UiBuilder::new().max_rect(zones_rect), |ui| {
                let out = egui::ScrollArea::vertical()
                    .id_salt("rail_zones")
                    .max_height(zones_rect.height())
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        let zones = [&rail.tools, &rail.assists, &rail.analysis, &rail.panels];
                        let mut first = true;
                        for zone in zones {
                            if zone.is_empty() {
                                continue;
                            }
                            if !first {
                                hairline(ui);
                                used += 9.0;
                            }
                            first = false;
                            for entry in zone {
                                let (rect, clicked) = entry_button(
                                    ui,
                                    entry,
                                    look,
                                    open.as_deref(),
                                    &mut order,
                                    &mut shown.asked,
                                );
                                used += height + 2.0;
                                if let Some(a) = entry.anchor {
                                    shown.spots.push((a, rect, clicked));
                                }
                                if clicked {
                                    shown.clicked = Some(entry.id);
                                }
                                if !entry.flyout.is_empty() && open.as_deref() == Some(entry.id) {
                                    anchors_of_open = Some((rect, entry));
                                }
                            }
                        }
                    });
                // A soft fade at an edge says there are more rows that way.
                let hidden_above = out.state.offset.y > 1.0;
                let hidden_below =
                    out.state.offset.y + out.inner_rect.height() < out.content_size.y - 1.0;
                shown.scrolls = hidden_above || hidden_below;
                fade(ui, out.inner_rect, hidden_above, hidden_below, pal.panel);
            });
            let foot_builder = egui::UiBuilder::new()
                .max_rect(foot_rect)
                .layout(Layout::bottom_up(Align::Min));
            ui.scope_builder(foot_builder, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                // Bottom up: the expand button is lowest.
                let tip = if *expanded {
                    "Collapse the rail"
                } else {
                    "Expand the rail: names and keys"
                };
                let toggle = Entry {
                    id: "rail.expand",
                    anchor: None,
                    glyph: Glyph::Phosphor(if *expanded {
                        novo_theme::icons::CARET_DOUBLE_LEFT
                    } else {
                        novo_theme::icons::CARET_DOUBLE_RIGHT
                    }),
                    label: if *expanded { "Collapse" } else { "Expand" }.to_owned(),
                    tip: tip.to_owned(),
                    key: None,
                    active: false,
                    enabled: true,
                    badge: None,
                    flyout: Vec::new(),
                    note: None,
                };
                let (_, clicked) = entry_button(
                    ui,
                    &toggle,
                    Look {
                        height,
                        ..Look::rail(*expanded)
                    },
                    None,
                    &mut order,
                    &mut shown.asked,
                );
                if clicked {
                    *expanded = !*expanded;
                }
                for entry in rail.history.iter().rev() {
                    let (rect, clicked) = entry_button(
                        ui,
                        entry,
                        Look {
                            height,
                            ..Look::rail(*expanded)
                        },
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
                }
                hairline(ui);
            });
            shown.content_height = used;
            arrows(ui, &order, false);
            if let Some((rect, entry)) = anchors_of_open {
                flyout(ui.ctx(), rect, entry, &mut shown, false);
            }
        });
    shown.rect = panel.response.rect;
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new("panel_rail_right"), shown.rect.max.x));
    // A click on a flyout entry opens or closes it; any other pick closes
    // the open one.
    let ctx = ui.ctx().clone();
    if let Some(id) = shown.asked {
        let now_open = open_flyout(&ctx).as_deref() == Some(id);
        set_flyout(&ctx, if now_open { None } else { Some(id) });
    } else if let Some(id) = shown.clicked
        && id != "rail.expand"
        && !is_flyout_row(rail, id)
    {
        set_flyout(&ctx, None);
    }
    if open_flyout(&ctx).is_some() {
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !shown.rect.contains(p))
        });
        let flyout_rect = ctx
            .memory(|m| m.area_rect(egui::Id::new("rail_flyout_card")))
            .unwrap_or(Rect::NOTHING);
        let on_card = ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| flyout_rect.contains(p));
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            || (outside && !on_card)
        {
            set_flyout(&ctx, None);
        }
    }
    shown
}

pub(super) fn is_flyout_row(rail: &Rail, id: &str) -> bool {
    rail.tools
        .iter()
        .chain(&rail.assists)
        .chain(&rail.analysis)
        .chain(&rail.panels)
        .chain(&rail.history)
        .any(|e| e.flyout.iter().any(|f| f.id == id))
}

/// Paints a short fade into the panel colour over the top and/or bottom edge
/// of `area`, where scrolled-away rows are.
fn fade(ui: &egui::Ui, area: Rect, top: bool, bottom: bool, panel: egui::Color32) {
    const H: f32 = 16.0;
    let clear = panel.gamma_multiply(0.0);
    let mut mesh = egui::epaint::Mesh::default();
    let mut band = |y0: f32, y1: f32, c0: egui::Color32, c1: egui::Color32| {
        let i = mesh.vertices.len() as u32;
        for (x, y, c) in [
            (area.left(), y0, c0),
            (area.right(), y0, c0),
            (area.right(), y1, c1),
            (area.left(), y1, c1),
        ] {
            mesh.colored_vertex(egui::pos2(x, y), c);
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    };
    if top {
        band(area.top(), area.top() + H, panel, clear);
    }
    if bottom {
        band(area.bottom() - H, area.bottom(), clear, panel);
    }
    if !mesh.is_empty() {
        ui.painter().add(egui::Shape::mesh(mesh));
    }
}

pub(super) fn hairline(ui: &mut egui::Ui) {
    let pal = ui_palette();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 4.0, y),
            egui::pos2(rect.right() - 4.0, y),
        ],
        Stroke::new(1.0, pal.border_subtle),
    );
}

/// Draws one entry; returns its rect and whether it was activated.
pub(super) fn entry_button(
    ui: &mut egui::Ui,
    entry: &Entry,
    look: Look,
    open: Option<&str>,
    order: &mut Vec<egui::Id>,
    asked: &mut Option<&'static str>,
) -> (Rect, bool) {
    let pal = ui_palette();
    let expanded = look.words;
    let width = ui.available_width();
    let size = if look.row {
        let text = if expanded {
            ui.painter()
                .layout_no_wrap(
                    bar_word(entry, look.short).to_owned(),
                    egui::TextStyle::Button.resolve(ui.style()),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x
                + 10.0
        } else {
            0.0
        };
        Vec2::new(ENTRY + text, look.height)
    } else {
        Vec2::new(if expanded { width } else { ENTRY.min(width) }, look.height)
    };
    let sense = if entry.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    order.push(response.id);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, entry.enabled, &entry.label)
    });
    let opened = open == Some(entry.id);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let on = entry.active || opened;
        let hovered = response.hovered() && entry.enabled;
        if on {
            painter.rect_filled(rect, 4, pal.accent_wash);
            // The copper bar on the rail's outer edge (the bar's top edge):
            // the one copper thing.
            let bar = if look.row {
                Rect::from_min_size(
                    egui::pos2(rect.left() + 6.0, rect.top() - 5.0),
                    Vec2::new(rect.width() - 12.0, 2.0),
                )
            } else {
                Rect::from_min_size(
                    egui::pos2(rect.left() - 5.0, rect.top() + 6.0),
                    Vec2::new(2.0, rect.height() - 12.0),
                )
            };
            painter.rect_filled(bar, 1, pal.accent);
        } else if hovered {
            painter.rect_filled(rect, 4, pal.hover);
        }
        if pal.high_contrast {
            painter.rect_stroke(
                rect,
                4,
                Stroke::new(1.0, pal.border_control),
                egui::StrokeKind::Inside,
            );
        }
        let color = if !entry.enabled {
            pal.text_tertiary
        } else if on {
            pal.accent_hover
        } else if hovered {
            pal.text_strong
        } else {
            pal.text_secondary
        };
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + ENTRY / 2.0, rect.center().y),
            Vec2::splat(ICON),
        );
        entry.glyph.paint(painter, icon_rect, color);
        if !entry.flyout.is_empty() {
            // The corner notch: a small triangle at the lower right of the
            // icon square.
            let corner = egui::pos2(rect.left() + ENTRY - 3.0, rect.bottom() - 3.0);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    corner,
                    corner - Vec2::new(6.0, 0.0),
                    corner - Vec2::new(0.0, 6.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        if entry.active && is_switch(entry.id) {
            tick(painter, icon_rect.right_top());
        }
        if let Some(badge) = entry.badge.filter(|b| b.count > 0) {
            badge_pill(painter, icon_rect.right_top(), badge, ui);
        }
        if expanded {
            let font = egui::TextStyle::Button.resolve(ui.style());
            let text_color = if !entry.enabled {
                pal.text_tertiary
            } else if on {
                pal.text_strong
            } else {
                pal.text_primary
            };
            let x = rect.left() + ENTRY + 4.0;
            painter.text(
                egui::pos2(x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                bar_word(entry, look.short),
                font,
                text_color,
            );
            if let Some(key) = entry.key.as_ref().filter(|_| look.key) {
                key_cap(painter, rect, key, ui);
            }
        }
        if response.has_focus() {
            // A heavy outline, not a colour: it reads in High contrast and
            // for people who do not see the copper.
            painter.rect_stroke(
                rect.expand(1.0),
                5,
                Stroke::new(2.0, pal.text_strong),
                egui::StrokeKind::Outside,
            );
        }
    }
    let response = if entry.tip.is_empty() {
        response
    } else {
        Tooltip::from_text(&entry.label, entry.key.as_deref(), &entry.tip)
            .picture(picture_of(entry.id))
            .show(response)
    };
    // A plain click runs the tool, as the dock's button did. The flyout is
    // asked for by the corner notch, a right click, or a click on the tool
    // that is already in hand.
    let on_notch = response.interact_pointer_pos().is_some_and(|p| {
        Rect::from_min_max(
            egui::pos2(rect.left() + ENTRY - 14.0, rect.bottom() - 14.0),
            egui::pos2(rect.left() + ENTRY, rect.bottom()),
        )
        .contains(p)
    });
    let ask = !entry.flyout.is_empty()
        && entry.enabled
        && (response.secondary_clicked()
            || (response.clicked() && on_notch)
            // A switch that is on is clicked to switch it off, not for its card.
            || (response.clicked() && (entry.active || opened) && !is_switch(entry.id)));
    if ask {
        *asked = Some(entry.id);
    }
    let clicked = response.clicked() && entry.enabled && !ask;
    if (clicked || ask) && ui.input(|i| i.pointer.primary_released()) {
        // The keys stay with the drawing after a click; keyboard use keeps
        // its focus.
        response.surrender_focus();
    }
    (rect, clicked)
}

/// The drawn picture in the tooltip of a tool whose action is a gesture.
pub(super) fn picture_of(id: &str) -> Option<Picture> {
    Some(match id {
        "rail.select" => pictures::box_select,
        "tool.place" => pictures::place,
        "tool.connect" => pictures::connect,
        "tool.cable" => pictures::cable,
        "rail.wire_corners" => pictures::wire_corners,
        "rail.wire_lines" => pictures::wire_lines,
        "rail.auto_draw" => pictures::auto_connect,
        "cabinet.place-all" => pictures::place_all,
        "cabinet.rails" => pictures::rails,
        "view.3d_measure" => pictures::measure,
        "view.3d_section" => pictures::section,
        "draw.text" => pictures::text,
        "xref.link" => pictures::link,
        "view.3d_move" => pictures::move_item,
        "rail.align" => pictures::align,
        "heat.toggle" => pictures::heat,
        "sim.live" => pictures::live,
        _ => return None,
    })
}

/// Rows that switch a mode on and off. While on they carry a tick as well as
/// the wash and the copper bar, so the state does not rest on colour.
pub(super) fn is_switch(id: &str) -> bool {
    id == "sim.live"
}

fn tick(painter: &egui::Painter, at: egui::Pos2) {
    let pal = ui_palette();
    let centre = at + Vec2::new(2.0, -1.0);
    painter.circle_filled(centre, 6.0, pal.accent);
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        novo_theme::icons::CHECK,
        egui::FontId::proportional(10.0),
        pal.on_accent,
    );
}

fn badge_pill(painter: &egui::Painter, at: egui::Pos2, badge: Badge, ui: &egui::Ui) {
    let pal = ui_palette();
    let text = if badge.count > 99 {
        "99+".to_owned()
    } else {
        badge.count.to_string()
    };
    let fill = if badge.warn { pal.warning } else { pal.accent };
    let font = egui::FontId::proportional(10.0);
    let galley = painter.layout_no_wrap(text, font, pal.on_accent);
    let size = Vec2::new((galley.size().x + 6.0).max(14.0), 14.0);
    let pill = Rect::from_min_size(at + Vec2::new(-size.x + 6.0, -6.0), size);
    painter.rect_filled(pill, 7, fill);
    painter.galley(pill.center() - galley.size() / 2.0, galley, pal.on_accent);
    let _ = ui;
}

fn key_cap(painter: &egui::Painter, row: Rect, key: &str, ui: &egui::Ui) {
    let pal = ui_palette();
    let font = egui::TextStyle::Small.resolve(ui.style());
    let galley = painter.layout_no_wrap(key.to_owned(), font, pal.text_secondary);
    let size = galley.size() + Vec2::new(10.0, 2.0);
    let cap = Rect::from_min_size(
        egui::pos2(row.right() - size.x - 6.0, row.center().y - size.y / 2.0),
        size,
    );
    painter.rect_filled(cap, 3, pal.control);
    painter.rect_stroke(
        cap,
        3,
        Stroke::new(1.0, pal.border_subtle),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        cap.center() - galley.size() / 2.0,
        galley,
        pal.text_secondary,
    );
}

/// Up and down move between entries while one has the keyboard.
pub(super) fn arrows(ui: &mut egui::Ui, order: &[egui::Id], row: bool) {
    let Some(at) = order.iter().position(|id| ui.memory(|m| m.has_focus(*id))) else {
        return;
    };
    let step = ui.input_mut(|i| {
        let (next, previous) = if row {
            (egui::Key::ArrowRight, egui::Key::ArrowLeft)
        } else {
            (egui::Key::ArrowDown, egui::Key::ArrowUp)
        };
        if i.consume_key(egui::Modifiers::NONE, next) {
            Some(1)
        } else if i.consume_key(egui::Modifiers::NONE, previous) {
            Some(-1)
        } else {
            None
        }
    });
    if let Some(step) = step {
        let to = (at as isize + step).clamp(0, order.len() as isize - 1) as usize;
        ui.memory_mut(|m| m.request_focus(order[to]));
    }
}

/// The flyout card beside `owner`.
pub(super) fn flyout(
    ctx: &egui::Context,
    owner: Rect,
    entry: &Entry,
    shown: &mut Shown,
    above: bool,
) {
    let pal = ui_palette();
    let mut picked = None;
    let mut order: Vec<egui::Id> = Vec::new();
    // Beside the rail, or above the bar.
    let (at, pivot) = if above {
        (
            egui::pos2(owner.left(), owner.top() - 8.0),
            egui::Align2::LEFT_BOTTOM,
        )
    } else {
        (
            egui::pos2(owner.right() + 8.0, owner.top()),
            egui::Align2::LEFT_TOP,
        )
    };
    egui::Area::new(egui::Id::new("rail_flyout_card"))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(pal.raised)
                .stroke(Stroke::new(1.0, pal.border_strong))
                .show(ui, |ui| {
                    ui.set_width(220.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                    ui.label(
                        egui::RichText::new(&entry.label)
                            .strong()
                            .color(pal.text_strong),
                    );
                    for row in &entry.flyout {
                        if let Some(caption) = row.caption {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(caption)
                                    .small()
                                    .color(pal.text_secondary),
                            );
                        }
                        let (rect, clicked) = fly_row(ui, row, &mut order);
                        if let Some(a) = row.anchor {
                            shown.spots.push((a, rect, clicked));
                        }
                        if clicked {
                            picked = Some(row.id);
                        }
                    }
                    if let Some(note) = &entry.note {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(note).small().color(pal.text_secondary));
                    }
                    arrows(ui, &order, false);
                });
        });
    if let Some(id) = picked {
        shown.clicked = Some(id);
        set_flyout(ctx, None);
    }
}

fn fly_row(ui: &mut egui::Ui, row: &FlyEntry, order: &mut Vec<egui::Id>) -> (Rect, bool) {
    let pal = ui_palette();
    let size = Vec2::new(ui.available_width(), 28.0);
    let sense = if row.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    order.push(response.id);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            row.enabled,
            row.current,
            &row.label,
        )
    });
    let painter = ui.painter();
    if row.current {
        painter.rect_filled(rect, 4, pal.accent_wash);
    } else if response.hovered() && row.enabled {
        painter.rect_filled(rect, 4, pal.hover);
    }
    if pal.high_contrast {
        painter.rect_stroke(
            rect,
            4,
            Stroke::new(1.0, pal.border_control),
            egui::StrokeKind::Inside,
        );
    }
    let color = if !row.enabled {
        pal.text_tertiary
    } else if row.current {
        pal.accent_hover
    } else {
        pal.text_primary
    };
    row.glyph.paint(
        painter,
        Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        color,
    );
    painter.text(
        egui::pos2(rect.left() + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &row.label,
        egui::TextStyle::Button.resolve(ui.style()),
        color,
    );
    // The choice in force is a tick as well as a wash.
    if row.current {
        painter.text(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            novo_theme::icons::CHECK,
            egui::FontId::proportional(14.0),
            color,
        );
    } else if let Some(key) = &row.key {
        key_cap(painter, rect, key, ui);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(1.0),
            5,
            Stroke::new(2.0, pal.text_strong),
            egui::StrokeKind::Outside,
        );
    }
    let response = if row.tip.is_empty() {
        response
    } else {
        Tooltip::from_text(&row.label, row.key.as_deref(), &row.tip)
            .picture(picture_of(row.id))
            .show(response)
    };
    let clicked = response.clicked() && row.enabled;
    if clicked && ui.input(|i| i.pointer.primary_released()) {
        response.surrender_focus();
    }
    (rect, clicked)
}

#[cfg(test)]
mod tests {
    mod bottom_bar;
    mod reports;
    mod tools;
    mod workspaces;
}
