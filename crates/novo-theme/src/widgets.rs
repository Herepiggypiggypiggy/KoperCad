//! The building blocks that carry the house style, so screens don't each
//! reinvent a panel header, a button or a list row
//! (docs/design/design-system.md §4).
//!
//! Every widget reads the colours of the theme it is drawn in
//! ([`Palette::of`]) and the control height of the current density, so the
//! same call looks right in dark and light and at every density.

use crate::icons::status;
use crate::{Palette, fonts, icon_size, radius, space};
use egui::{
    Align, Align2, Button, CornerRadius, FontId, Frame, Label, Layout, Margin, Rect, Response,
    RichText, Sense, Stroke, Ui, UiBuilder, Vec2,
};

/// The height of a control at the current density.
fn control_height(ui: &Ui) -> f32 {
    ui.spacing().interact_size.y
}

/// How serious a banner, toast or pill is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

impl Level {
    /// The icon that always travels with the colour.
    pub const fn icon(self) -> &'static str {
        match self {
            Level::Info => status::INFO,
            Level::Success => status::OK,
            Level::Warning => status::WARNING,
            Level::Error => status::ERROR,
        }
    }

    pub fn color(self, p: &Palette) -> egui::Color32 {
        match self {
            Level::Info => p.info,
            Level::Success => p.success,
            Level::Warning => p.warning,
            Level::Error => p.error,
        }
    }

    pub fn wash(self, p: &Palette) -> egui::Color32 {
        match self {
            Level::Info => p.info_wash,
            Level::Success => p.success_wash,
            Level::Warning => p.warning_wash,
            Level::Error => p.error_wash,
        }
    }
}

// ---------------------------------------------------------------------------
// Labels and values

/// A quiet uppercase label that opens a panel section, in place of a heading.
pub fn section_label(ui: &mut Ui, text: &str) -> Response {
    let p = Palette::of(ui);
    ui.label(
        RichText::new(text.to_uppercase())
            .size(ui.style().text_styles[&egui::TextStyle::Small].size - 0.5)
            .family(fonts::strong_family())
            .extra_letter_spacing(1.2)
            .color(p.text_secondary),
    )
}

/// A panel section that folds: a caret, the title in caption caps and, on the
/// right, a short `summary` ("3 set", "12") that says what is inside while it
/// is closed. A hairline above separates it from the section before. The
/// open state is remembered by `id_salt`; `default_open` is the first look.
pub fn collapsing_section<R>(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    summary: &str,
    default_open: bool,
    body: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let p = Palette::of(ui);
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        default_open,
    );
    ui.add_space(space::S);
    let height = control_height(ui) + 2.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    ui.painter().hline(
        rect.x_range(),
        rect.top() - space::XS,
        Stroke::new(1.0, p.border_subtle),
    );
    if response.clicked() {
        state.toggle(ui);
    }
    // The title is painted, so say it to the screen reader and the QA scenarios too.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    let color = if response.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };
    let caret = if state.is_open() {
        crate::icons::CARET_DOWN
    } else {
        crate::icons::CARET_RIGHT
    };
    let small = ui.style().text_styles[&egui::TextStyle::Small]
        .size
        .max(12.0);
    let painter = ui.painter();
    painter.text(
        egui::pos2(rect.left() + 2.0, rect.center().y),
        Align2::LEFT_CENTER,
        caret,
        FontId::proportional(small + 1.0),
        color,
    );
    let title_font = FontId::new(small, fonts::strong_family());
    let title_galley = painter.layout_no_wrap(title.to_uppercase(), title_font, color);
    let title_right = rect.left() + 18.0 + title_galley.size().x;
    painter.galley(
        egui::pos2(
            rect.left() + 18.0,
            rect.center().y - title_galley.size().y / 2.0,
        ),
        title_galley,
        color,
    );
    if !summary.is_empty() {
        // The summary sits on the right and gives way to the title: when the dock is narrow it is
        // cut with an ellipsis, and left out when not even a few letters fit.
        let room = rect.right() - 2.0 - title_right - 12.0;
        let font = FontId::proportional(small);
        let mut text = summary.to_owned();
        let mut galley = painter.layout_no_wrap(text.clone(), font.clone(), p.text_secondary);
        while galley.size().x > room && text.chars().count() > 1 {
            text.pop();
            galley = painter.layout_no_wrap(format!("{text}…"), font.clone(), p.text_secondary);
        }
        if galley.size().x <= room && room > 24.0 {
            painter.galley(
                egui::pos2(
                    rect.right() - 2.0 - galley.size().x,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                p.text_secondary,
            );
        }
    }
    let out = state.show_body_unindented(ui, |ui| {
        ui.add_space(space::XS);
        body(ui)
    });
    state.store(ui.ctx());
    out.map(|o| o.inner)
}

/// Paints one line of text left-aligned at `pos` (vertically centred) and
/// cuts it with an ellipsis at `max_width`, never in the middle of a glyph.
/// Returns the rectangle it took.
pub fn paint_text_ellipsis(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    font: FontId,
    color: egui::Color32,
    max_width: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max_width.max(1.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let galley = painter.layout_job(job);
    let top_left = egui::pos2(pos.x, pos.y - galley.size().y / 2.0);
    let rect = Rect::from_min_size(top_left, galley.size());
    painter.galley(top_left, galley, color);
    rect
}

/// A read-only label and value row for the inspector.
pub fn field(ui: &mut Ui, label: &str, value: &str) {
    let p = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(84.0, control_height(ui) - 4.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(84.0);
                ui.label(RichText::new(label).color(p.text_secondary));
            },
        );
        ui.label(RichText::new(value).monospace().color(p.text_primary));
    });
}

/// A keycap: the shortcut hint beside a command, in the same look
/// everywhere.
pub fn kbd(ui: &mut Ui, text: &str) -> Response {
    let p = Palette::of(ui);
    let small = ui.style().text_styles[&egui::TextStyle::Small].size;
    Frame::new()
        .fill(p.control)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(radius::XS)
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .monospace()
                    .size(small)
                    .color(p.text_secondary),
            )
        })
        .response
}

// ---------------------------------------------------------------------------
// Buttons

/// The one main action of a dialog or a command preview ("Place 12
/// devices"): a copper fill. At most one per screen.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let p = Palette::of(ui);
    ui.add(
        Button::new(
            RichText::new(text)
                .family(fonts::strong_family())
                .color(p.on_accent),
        )
        .fill(p.accent)
        .stroke(Stroke::NONE),
    )
}

/// A button with no frame until the pointer is over it: toolbars and row
/// actions.
pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(Button::new(text).frame_when_inactive(false))
}

/// A destructive action: a normal button with error-coloured text. The
/// confirmation, not the colour, names what is lost.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    let p = Palette::of(ui);
    ui.add(Button::new(RichText::new(text).color(p.error)))
}

/// A square button showing only an icon; the tooltip names it.
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str) -> Response {
    let p = Palette::of(ui);
    let side = control_height(ui) + 2.0;
    ui.add(
        Button::new(
            RichText::new(icon)
                .size(icon_size::BUTTON)
                .color(p.text_secondary),
        )
        .frame_when_inactive(false)
        .min_size(Vec2::splat(side)),
    )
    .on_hover_text(tooltip)
}

/// Marks that a popup was open at the start of this pass, so the Escape that
/// closes it is not also taken by a docked window or panel behind it.
fn note_popup_open(ctx: &egui::Context, popup: egui::Id) {
    if egui::Popup::is_id_open(ctx, popup) {
        // Only a flag chip's popup calls this, so other popups keep their old Escape.
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("popup_open_in_pass"), pass));
    }
}

/// `true` when the popup of a [`flag_chip`] was open in this pass:
/// Escape belongs to it, not to the window it sits in.
pub fn popup_owns_escape(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(egui::Id::new("popup_open_in_pass")))
        .is_some_and(|pass| pass == ctx.cumulative_pass_nr())
}

/// A small "?" that opens a popup with `text` when clicked. Explanation that would otherwise sit in the
/// window body goes here, so the window keeps short labels only.
pub fn help_mark(ui: &mut Ui, text: &str) -> Response {
    let p = Palette::of(ui);
    let response = ui
        .add(
            Button::new(
                RichText::new(crate::icons::QUESTION)
                    .size(icon_size::BUTTON * 0.8)
                    .color(p.text_secondary),
            )
            .frame_when_inactive(false)
            .small(),
        )
        .on_hover_text("Help");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Help"));
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(320.0)
        .show(|ui| {
            help_text(ui, text);
        });
    response
}

/// The text of a help popup. A long text scrolls inside a popup that stays within the window.
pub fn help_text(ui: &mut Ui, text: &str) {
    help_scroll(ui, |ui| {
        ui.add(Label::new(text).wrap());
    });
}

/// Content of a popup that scrolls when it is taller than 60% of the window.
pub fn help_scroll<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let max = (ui.ctx().content_rect().height() * 0.6).max(120.0);
    egui::ScrollArea::vertical()
        .max_height(max)
        .auto_shrink([true, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, add)
        .inner
}

/// A caption with its "?" help beside it on one row.
pub fn labeled_help(ui: &mut Ui, label: &str, help: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        if !help.is_empty() {
            help_mark(ui, help);
        }
    });
}

/// An icon button that can be on: the icon turns copper on a copper wash.
pub fn icon_toggle(ui: &mut Ui, icon: &str, on: bool, tooltip: &str) -> Response {
    let p = Palette::of(ui);
    let side = control_height(ui) + 2.0;
    let color = if on { p.accent_hover } else { p.text_secondary };
    let mut button = Button::new(RichText::new(icon).size(icon_size::BUTTON).color(color))
        .min_size(Vec2::splat(side));
    button = if on {
        button
            .fill(p.accent_wash)
            .stroke(Stroke::new(1.0, p.accent))
    } else {
        button.frame_when_inactive(false)
    };
    ui.add(button).on_hover_text(tooltip)
}

/// A square, frameless dock button showing only an icon. `active` marks the
/// current tool with a copper icon and a short copper bar beneath it.
pub fn tool_button(ui: &mut Ui, icon: &str, active: bool, tooltip: &str) -> Response {
    let p = Palette::of(ui);
    let color = if active {
        p.accent_hover
    } else {
        p.text_secondary
    };
    let side = control_height(ui) + 4.0;
    let response = ui
        .add(
            Button::new(RichText::new(icon).size(icon_size::BUTTON).color(color))
                .frame(false)
                .min_size(Vec2::splat(side)),
        )
        .on_hover_text(tooltip);
    if active {
        let r = response.rect;
        let bar = Rect::from_center_size(
            egui::pos2(r.center().x, r.bottom() - 1.0),
            Vec2::new(12.0, 2.0),
        );
        ui.painter().rect_filled(bar, 1, p.accent);
    }
    response
}

/// One option of a segmented switch: quiet text, the current one lifted
/// onto a control fill.
pub fn segment(ui: &mut Ui, text: &str, current: bool) -> Response {
    let p = Palette::of(ui);
    let rich = RichText::new(text).color(if current {
        p.text_primary
    } else {
        p.text_secondary
    });
    // Without a frame until hovered, but with the button's padding.
    let mut button = Button::new(rich).frame_when_inactive(current);
    if current {
        button = button
            .fill(p.control)
            .stroke(Stroke::new(1.0, p.border_strong));
    }
    let response = ui.add(button);
    // A segment without a frame has no outline of its own to turn copper, so
    // the keyboard focus gets a ring drawn here.
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            radius::CONTROL,
            Stroke::new(if p.high_contrast { 2.5 } else { 2.0 }, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// Two to four exclusive options in a pill track. Returns whether the
/// choice changed.
pub fn segmented(ui: &mut Ui, current: &mut usize, labels: &[&str]) -> bool {
    segmented_with_rects(ui, current, labels).0
}

/// [`segmented`] that also returns where each segment was drawn and whether
/// it was clicked this frame, so a caller can register them (the lesson
/// pointer, for one).
pub fn segmented_with_rects(
    ui: &mut Ui,
    current: &mut usize,
    labels: &[&str],
) -> (bool, Vec<(Rect, bool)>) {
    let p = Palette::of(ui);
    let mut changed = false;
    let mut segments = Vec::with_capacity(labels.len());
    Frame::new()
        .fill(p.sunken)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(radius::CONTROL + 1)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Segments wider than the row (four options in a narrow window) give up some of their
            // side padding instead of running past the window edge.
            let font = egui::TextStyle::Button.resolve(ui.style());
            let text_width: f32 = labels
                .iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(
                            (*label).to_owned(),
                            font.clone(),
                            egui::Color32::PLACEHOLDER,
                        )
                        .size()
                        .x
                })
                .sum();
            let count = labels.len() as f32;
            let spare = ui.available_width() - text_width - 2.0 * (count - 1.0);
            let pad = (spare / (2.0 * count)).clamp(2.0, ui.spacing().button_padding.x);
            ui.spacing_mut().button_padding.x = pad;
            ui.horizontal(|ui| {
                for (i, label) in labels.iter().enumerate() {
                    let response = segment(ui, label, *current == i);
                    segments.push((response.rect, response.clicked()));
                    if response.clicked() && *current != i {
                        *current = i;
                        changed = true;
                    }
                }
            });
        });
    (changed, segments)
}

/// Switches a panel's content: text with a copper underline under the
/// current one and a hairline under the row. Returns whether the choice
/// changed.
pub fn tabs(ui: &mut Ui, current: &mut usize, labels: &[&str]) -> bool {
    tabs_with_rects(ui, current, labels).0
}

/// [`tabs`] that also returns where each tab was drawn, so a caller can
/// register them (the lesson pointer, for one).
pub fn tabs_with_rects(ui: &mut Ui, current: &mut usize, labels: &[&str]) -> (bool, Vec<Rect>) {
    let mut rects = Vec::with_capacity(labels.len());
    let p = Palette::of(ui);
    let height = control_height(ui) + 4.0;
    let body = ui.style().text_styles[&egui::TextStyle::Body].clone();
    let strong = FontId::new(body.size, fonts::strong_family());
    let mut changed = false;
    let start = ui.cursor().min;
    // Tabs that do not fit the row give up some of their side padding instead
    // of widening everything below them (a narrow side panel).
    let text_width: f32 = labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let font = if *current == i { &strong } else { &body };
            ui.painter()
                .layout_no_wrap(
                    (*label).to_owned(),
                    font.clone(),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x
        })
        .sum();
    let count = labels.len() as f32;
    let spare = ui.available_width() - text_width - 2.0 * count - space::XS * (count - 1.0);
    let pad = (spare / (2.0 * count)).clamp(2.0, space::M);
    // Tabs that still do not fit go on a next row rather than past the edge.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        for (i, label) in labels.iter().enumerate() {
            let is_current = *current == i;
            let font = if is_current { &strong } else { &body };
            let galley = ui.painter().layout_no_wrap(
                (*label).to_owned(),
                font.clone(),
                egui::Color32::PLACEHOLDER,
            );
            let width = galley.size().x + 2.0 * pad + 2.0;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
            rects.push(rect);
            // The tab is painted, so name it for screen readers and the
            // lesson checks that look for a control by its label.
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    is_current,
                    *label,
                )
            });
            let color = if is_current {
                p.text_primary
            } else if response.hovered() {
                p.text_strong
            } else {
                p.text_secondary
            };
            let pos = egui::pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(pos, galley, color);
            if is_current {
                let bar = Rect::from_min_max(
                    egui::pos2(rect.left() + space::S, rect.bottom() - 2.0),
                    egui::pos2(rect.right() - space::S, rect.bottom()),
                );
                ui.painter().rect_filled(bar, 1, p.accent);
            }
            if response.clicked() && !is_current {
                *current = i;
                changed = true;
            }
        }
    });
    let bottom = rects
        .iter()
        .map(|r| r.bottom())
        .fold(start.y + height, f32::max);
    let y = bottom - 0.5;
    ui.painter().hline(
        ui.max_rect().x_range(),
        y,
        Stroke::new(1.0, p.border_subtle),
    );
    (changed, rects)
}

/// A visibility or filter toggle (a layer, a map, a badge): neutral, so it
/// never competes with the drawing. On is a `hover` fill, primary text and
/// an accent check; off is quiet text. The copper wash is for tools and
/// modes only (design-system.md section 3).
pub fn filter_toggle(ui: &mut Ui, text: &str, on: bool) -> Response {
    let p = Palette::of(ui);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    if on {
        job.append(
            "\u{2714} ",
            0.0,
            egui::TextFormat::simple(font.clone(), p.accent_hover),
        );
    }
    let color = if on { p.text_primary } else { p.text_secondary };
    job.append(text, 0.0, egui::TextFormat::simple(font, color));
    let mut button = Button::new(job);
    button = if on {
        button
            .fill(p.hover)
            .stroke(Stroke::new(1.0, p.border_strong))
    } else {
        button
            .fill(p.control)
            .stroke(Stroke::new(1.0, p.border_subtle))
    };
    ui.add(button)
}

/// A compact value or filter: `selected` fills it with the copper wash.
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let p = Palette::of(ui);
    let small = ui.style().text_styles[&egui::TextStyle::Small].size;
    let color = if selected {
        p.accent_hover
    } else {
        p.text_secondary
    };
    let mut button = Button::new(RichText::new(text).size(small).color(color))
        .corner_radius(radius::PILL)
        .min_size(Vec2::new(0.0, control_height(ui) - 4.0));
    button = if selected {
        button
            .fill(p.accent_wash)
            .stroke(Stroke::new(1.0, p.accent))
    } else {
        button
            .fill(p.control)
            .stroke(Stroke::new(1.0, p.border_subtle))
    };
    ui.add(button)
}

/// The live design check summary: a quiet pill that reads "No issues", or
/// counts errors and warnings, each in its own colour, both when both exist
/// ("2 errors · 5 warnings"). Infos are left out on purpose: they are not
/// issues (DESIGN.md §3, `novo_checks::Summary::is_clean`), and the Issues
/// list shows them.
pub fn issue_pill(ui: &mut Ui, errors: usize, warnings: usize) -> Response {
    let p = Palette::of(ui);
    let small = egui::TextStyle::Small.resolve(ui.style());
    // Each run is a glyph (a painted triangle, or the tick of "No issues")
    // and its text; the triangles are drawn, not typed, so red is solid and
    // yellow hollow whatever the font does.
    let runs: Vec<(Option<bool>, std::sync::Arc<egui::Galley>)> = pill_parts(p, errors, warnings)
        .into_iter()
        .map(|(text, color)| {
            let red = text.starts_with(status::ERROR);
            let triangle = red || text.starts_with(status::WARNING);
            let rest = if triangle {
                text.trim_start_matches(|c: char| !c.is_ascii()).to_owned()
            } else {
                text
            };
            let galley = ui.painter().layout_no_wrap(
                if triangle {
                    format!("    {}", rest.trim_start())
                } else {
                    rest
                },
                small.clone(),
                color,
            );
            (triangle.then_some(red), galley)
        })
        .collect();
    let pad = egui::vec2(8.0, 3.0);
    let width: f32 = runs.iter().map(|(_, g)| g.size().x).sum();
    let height = runs.iter().map(|(_, g)| g.size().y).fold(0.0_f32, f32::max);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, height) + pad * 2.0, egui::Sense::click());
    let label = runs
        .iter()
        .map(|(_, g)| g.text().trim().to_owned())
        .collect::<Vec<_>>()
        .join(" ");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, radius::PILL, p.raised);
        ui.painter().rect_stroke(
            rect,
            radius::PILL,
            Stroke::new(1.0, p.border_subtle),
            egui::StrokeKind::Inside,
        );
        let mut x = rect.left() + pad.x;
        for (glyph, galley) in &runs {
            let y = rect.center().y - galley.size().y / 2.0;
            if let Some(red) = glyph {
                flag_triangle(
                    ui.painter(),
                    egui::pos2(x + 5.0, rect.center().y),
                    10.0,
                    *red,
                    false,
                    p,
                );
            }
            ui.painter()
                .galley(egui::pos2(x, y), galley.clone(), p.text_primary);
            x += galley.size().x;
        }
    }
    response
}

/// A problem triangle of side `size` centred on `c`. Red is solid with a
/// white "!"; yellow is hollow (the panel colour inside a thick coloured
/// outline) with the "!" in the outline colour; `dashed` is the yellow one
/// for "could not be checked" (design: docs/design/problem-triangles.md).
pub fn flag_triangle(
    painter: &egui::Painter,
    c: egui::Pos2,
    size: f32,
    red: bool,
    dashed: bool,
    p: &Palette,
) {
    let h = size * 0.5;
    let pts = vec![
        c + egui::vec2(0.0, -h),
        c + egui::vec2(h, h * 0.8),
        c + egui::vec2(-h, h * 0.8),
    ];
    let (outline, bang) = if red {
        (p.error, egui::Color32::WHITE)
    } else {
        (p.warning, p.warning)
    };
    if red {
        painter.add(egui::Shape::convex_polygon(
            pts.clone(),
            outline,
            Stroke::new(2.0, outline),
        ));
    } else {
        painter.add(egui::Shape::convex_polygon(
            pts.clone(),
            p.raised,
            Stroke::NONE,
        ));
        let stroke = Stroke::new(2.0, outline);
        if dashed {
            let mut ring = pts;
            ring.push(ring[0]);
            painter.extend(egui::Shape::dashed_line(&ring, stroke, 3.0, 2.0));
        } else {
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
    }
    let stroke = Stroke::new(1.4, bang);
    painter.line_segment(
        [c + egui::vec2(0.0, -h * 0.35), c + egui::vec2(0.0, h * 0.2)],
        stroke,
    );
    painter.circle_filled(c + egui::vec2(0.0, h * 0.5), 0.8, bang);
}

/// A problem on a control or a section, in place of a sentence: the
/// triangle with a short noun-phrase `title`. A click opens `detail` (the
/// numbers and what to do) in a popover; the title is also its accessible
/// name. `red` is wrong, otherwise yellow (docs/design/problem-triangles.md).
pub fn flag_chip(ui: &mut Ui, red: bool, title: &str, detail: &str) -> Response {
    let p = Palette::of(ui);
    let color = if red { p.error } else { p.warning };
    let galley = ui.painter().layout_no_wrap(
        title.to_owned(),
        egui::TextStyle::Small.resolve(ui.style()),
        color,
    );
    let size = egui::vec2(22.0 + galley.size().x + 6.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let level = if red { "Error" } else { "Warning" };
    let name = format!("{level}: {title}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
    if ui.is_rect_visible(rect) {
        flag_triangle(
            ui.painter(),
            egui::pos2(rect.left() + 11.0, rect.center().y),
            14.0,
            red,
            false,
            p,
        );
        let at = egui::pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, color);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    note_popup_open(ui.ctx(), egui::Popup::default_response_id(&response));
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(320.0)
        .show(|ui| {
            ui.add(Label::new(detail).wrap());
        });
    response
}

/// The pill for a recovered copy nobody has checked yet. It takes the place
/// of the green "No issues": the checks only see what survived, so a clean
/// result proves nothing about what was lost.
pub fn recovered_pill(ui: &mut Ui) -> Response {
    let p = Palette::of(ui);
    let small = egui::TextStyle::Small.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &format!("{}  {RECOVERED_PILL}", status::WARNING),
        0.0,
        egui::TextFormat::simple(small, p.warning),
    );
    ui.add(
        Button::new(job)
            .fill(p.raised)
            .stroke(Stroke::new(1.0, p.border_subtle))
            .corner_radius(radius::PILL),
    )
}

/// What the recovered-copy pill says.
pub const RECOVERED_PILL: &str = "Recovered copy: check every page";

/// The pill's text runs and their colours.
fn pill_parts(p: &Palette, errors: usize, warnings: usize) -> Vec<(String, egui::Color32)> {
    let count =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut parts = Vec::new();
    if errors == 0 && warnings == 0 {
        parts.push((format!("{}  No issues", status::OK), p.success));
    }
    if errors > 0 {
        let text = format!("{}  {}", status::ERROR, count(errors, "error", "errors"));
        parts.push((text, p.error));
    }
    if errors > 0 && warnings > 0 {
        parts.push(("  ·  ".to_owned(), p.text_tertiary));
    }
    if warnings > 0 {
        let text = format!(
            "{}  {}",
            status::WARNING,
            count(warnings, "warning", "warnings")
        );
        parts.push((text, p.warning));
    }
    parts
}

// ---------------------------------------------------------------------------
// Rows, menus and messages

/// A progress bar with a caption line above it: `caption` on the left,
/// `detail` (counts, in the number font) on the right. `done` and `failed`
/// are fractions of the whole, 0 to 1; the done part is green and the
/// failed part follows it in the error colour. The bar is 6 pt high at every
/// density.
pub fn progress_bar(ui: &mut Ui, caption: &str, detail: &str, done: f32, failed: f32) -> Response {
    let p = Palette::of(ui);
    let mut small = egui::TextStyle::Small.resolve(ui.style());
    // Never below 12 pt, so the caption and counts read at every density.
    small.size = small.size.max(12.0);
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.label(
            RichText::new(caption)
                .font(small.clone())
                .color(p.text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(detail)
                    .font(FontId::new(small.size, egui::FontFamily::Monospace))
                    .color(p.text_primary),
            );
        });
    });
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    let round = CornerRadius::same(3);
    ui.painter().rect_filled(rect, round, p.sunken);
    let done = done.clamp(0.0, 1.0);
    let failed = failed.clamp(0.0, 1.0 - done);
    let part = |from: f32, to: f32| {
        Rect::from_min_max(
            egui::pos2(rect.left() + rect.width() * from, rect.top()),
            egui::pos2(rect.left() + rect.width() * to, rect.bottom()),
        )
    };
    if done > 0.0 {
        ui.painter().rect_filled(part(0.0, done), round, p.success);
    }
    if failed > 0.0 {
        ui.painter()
            .rect_filled(part(done, done + failed), round, p.error);
    }
    ui.painter().rect_stroke(
        rect,
        round,
        Stroke::new(1.0, p.border_subtle),
        egui::StrokeKind::Inside,
    );
    response
}

/// A list row: full width, one control high plus a point, with hover and
/// selected looks (the selected row has the copper wash and a copper bar on
/// its left). `add_contents` lays out the row's content from left to right.
pub fn row(ui: &mut Ui, selected: bool, add_contents: impl FnOnce(&mut Ui)) -> Response {
    let height = control_height(ui) + 2.0;
    row_of_height(ui, selected, height, add_contents)
}

/// [`row`] with a height of its own, for a row that carries a second line
/// (a finger-sized list at the cabinet).
pub fn row_of_height(
    ui: &mut Ui,
    selected: bool,
    height: f32,
    add_contents: impl FnOnce(&mut Ui),
) -> Response {
    let p = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    paint_row_background(ui, p, rect, selected, response.hovered());
    let inner = rect.shrink2(Vec2::new(space::M, 0.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // A selectable label would take the press for its own text selection and the
    // row would never see the click.
    child.style_mut().interaction.selectable_labels = false;
    add_contents(&mut child);
    response
}

fn paint_row_background(ui: &Ui, p: &Palette, rect: Rect, selected: bool, hovered: bool) {
    let rounding = CornerRadius::same(radius::CONTROL);
    if selected {
        ui.painter().rect_filled(rect, rounding, p.accent_wash);
        let bar = Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
        ui.painter().rect_filled(bar, 1, p.accent);
    } else if hovered {
        ui.painter().rect_filled(rect, rounding, p.control);
    }
}

/// A menu or command row: optional icon, label, and a right-aligned
/// keycap. A disabled row shows `why` in place of the shortcut.
pub fn menu_item(
    ui: &mut Ui,
    icon: Option<&str>,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
) -> Response {
    let p = Palette::of(ui);
    let height = control_height(ui) + 2.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), sense);
    // The painted label is read by assistive tools and the QA harness through this.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if enabled && response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius::CONTROL), p.hover);
    }
    let body = egui::TextStyle::Body.resolve(ui.style());
    let small = egui::TextStyle::Small.resolve(ui.style());
    let text_color = if enabled {
        p.text_primary
    } else {
        p.text_tertiary
    };
    if let Some(icon) = icon {
        ui.painter().text(
            egui::pos2(
                rect.left() + space::M + icon_size::ROW / 2.0,
                rect.center().y,
            ),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(icon_size::ROW, egui::FontFamily::Proportional),
            if enabled {
                p.text_secondary
            } else {
                p.text_tertiary
            },
        );
    }
    ui.painter().text(
        egui::pos2(
            rect.left() + space::M + icon_size::ROW + space::M,
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        label,
        body,
        text_color,
    );
    if let Some(shortcut) = shortcut {
        ui.painter().text(
            egui::pos2(rect.right() - space::M, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::new(small.size, egui::FontFamily::Monospace),
            p.text_tertiary,
        );
    }
    response
}

/// Inline status in a panel: the level's icon, one sentence, and optional
/// actions on the right, on the level's wash.
pub fn banner(
    ui: &mut Ui,
    level: Level,
    text: &str,
    add_actions: impl FnOnce(&mut Ui),
) -> Response {
    let p = Palette::of(ui);
    Frame::new()
        .fill(level.wash(p))
        .corner_radius(radius::CONTROL)
        .inner_margin(Margin::symmetric(space::M as i8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // The actions take their width from the right; the sentence wraps
            // in what is left, so a long one is read in full, not cut.
            // Centred across the row, so a one-line sentence sits level with
            // its (taller) buttons; a wrapped one keeps its icon on the first line.
            // The row is one control tall to start with (as `Ui::horizontal`
            // does): a centred layout given the whole remaining height would
            // stretch the banner to the bottom of the panel.
            let row = Vec2::new(ui.available_width(), ui.spacing().interact_size.y);
            ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                add_actions(ui);
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    ui.label(RichText::new(level.icon()).color(level.color(p)));
                    ui.add(Label::new(RichText::new(text).color(p.text_primary)).wrap());
                });
            });
        })
        .response
}

/// How large an [`empty_state`] is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptySize {
    /// Inside a panel or drawer.
    Panel,
    /// A whole screen: no project, first run.
    Screen,
}

/// What an empty surface is for and the next step
/// (docs/design/design-system.md §6): an icon, a title, one sentence and the
/// actions, centred and at most 360 pt wide.
pub fn empty_state(
    ui: &mut Ui,
    size: EmptySize,
    icon: &str,
    title: &str,
    body: &str,
    add_actions: impl FnOnce(&mut Ui),
) {
    let p = Palette::of(ui);
    let title_size = match size {
        EmptySize::Panel => ui.style().text_styles[&egui::TextStyle::Heading].size,
        EmptySize::Screen => ui.style().text_styles[&egui::TextStyle::Heading].size + 5.0,
    };
    ui.vertical_centered(|ui| {
        ui.set_max_width(dialog_width_small());
        ui.add_space(space::XXL);
        ui.label(
            RichText::new(icon)
                .size(icon_size::EMPTY)
                .color(p.text_tertiary),
        );
        ui.add_space(space::M);
        ui.label(
            RichText::new(title)
                .size(title_size)
                .family(fonts::strong_family())
                .color(p.text_primary),
        );
        ui.add_space(space::S);
        ui.label(RichText::new(body).color(p.text_secondary));
        ui.add_space(space::L);
        add_actions(ui);
        ui.add_space(space::XXL);
    });
}

fn dialog_width_small() -> f32 {
    crate::dialog_width::SMALL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(errors: usize, warnings: usize) -> String {
        pill_parts(&Palette::DARK, errors, warnings)
            .into_iter()
            .map(|(t, _)| t.chars().filter(char::is_ascii).collect::<String>())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn tabs_shrink_their_padding_to_fit_a_narrow_row() {
        let ctx = egui::Context::default();
        crate::apply(&ctx);
        let mut right = 0.0_f32;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(232.0);
            let mut current = 0;
            let (_, rects) =
                tabs_with_rects(ui, &mut current, &["Checks", "Punch", "Redlines", "Test"]);
            right = rects.last().map_or(0.0, |r| r.right()) - ui.min_rect().left();
        });
        out.textures_delta.clear();
        assert!(right <= 232.5, "the last tab ends at {right}, past the row");
    }

    #[test]
    fn segments_shrink_their_padding_to_fit_a_narrow_row() {
        let ctx = egui::Context::default();
        crate::apply(&ctx);
        let mut right = 0.0_f32;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(232.0);
            let mut current = 0;
            let (_, rects) =
                segmented_with_rects(ui, &mut current, &["Full", "Overlap", "Faded", "Hidden"]);
            right = rects.last().map_or(0.0, |(r, _)| r.right()) - ui.min_rect().left();
        });
        out.textures_delta.clear();
        assert!(
            right <= 232.5,
            "the last segment ends at {right}, past the row"
        );
    }

    #[test]
    fn a_filter_toggle_is_never_the_copper_wash() {
        let ctx = egui::Context::default();
        crate::apply(&ctx);
        let mut seen = Vec::new();
        for on in [false, true] {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let r = filter_toggle(ui, "Contours", on);
                assert!(r.rect.width() > 10.0);
            });
            out.textures_delta.clear();
            seen.push(on);
        }
        assert_eq!(seen, [false, true]);
        let p = Palette::DARK;
        assert_ne!(p.hover, p.accent_wash);
    }

    /// The height of a banner drawn in a panel 700 pt tall and `width` wide.
    fn banner_height(width: f32, text: &str, with_button: bool) -> f32 {
        let ctx = egui::Context::default();
        crate::apply(&ctx);
        let mut height = 0.0;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 700.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            height = banner(ui, Level::Info, text, |ui| {
                if with_button {
                    let _ = ui.button("Accept");
                }
            })
            .rect
            .height();
        });
        out.textures_delta.clear();
        height
    }

    #[test]
    fn a_banner_is_as_tall_as_its_text_and_buttons_not_the_panel() {
        let long = "Sizes use planning values: the built-in ampacity tables are not checked against the standard. Read the clauses in your licensed copy before relying on a number.";
        for width in [360.0, 1000.0] {
            for with_button in [false, true] {
                let one = banner_height(width, "Done", with_button);
                let many = banner_height(width, long, with_button);
                assert!(one < 60.0, "{width} wide, button {with_button}: {one}");
                // Wrapped text grows the banner by its lines, nothing more.
                assert!(
                    many < 140.0 && many >= one,
                    "{width} wide, button {with_button}: {many}"
                );
            }
        }
    }

    #[test]
    fn issue_pill_counts_errors_and_warnings_together() {
        let p = Palette::DARK;
        assert_eq!(text(0, 0), "No issues");
        assert_eq!(text(1, 0), "1 error");
        assert_eq!(text(0, 5), "5 warnings");
        assert_eq!(text(2, 1), "2 errors 1 warning");
        let colours: Vec<_> = pill_parts(&p, 2, 1).into_iter().map(|(_, c)| c).collect();
        assert_eq!(colours, [p.error, p.text_tertiary, p.warning]);
    }

    #[test]
    fn every_level_has_an_icon_a_colour_and_a_wash() {
        for p in [&Palette::DARK, &Palette::LIGHT] {
            for level in [Level::Info, Level::Success, Level::Warning, Level::Error] {
                assert!(!level.icon().is_empty());
                assert_ne!(level.color(p), level.wash(p));
            }
        }
    }

    /// Lays every widget out under one theme and density; a panic here is a
    /// layout bug (negative sizes, missing fonts).
    fn lay_out_all(theme: crate::ThemeChoice, density: crate::Density) {
        let ctx = egui::Context::default();
        crate::apply_with(&ctx, theme, density);
        let mut current = 0usize;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            section_label(ui, "Section");
            field(ui, "Label", "Value");
            kbd(ui, "Ctrl+K");
            primary_button(ui, "Place 12 devices");
            ghost_button(ui, "Cancel");
            danger_button(ui, "Delete page");
            icon_button(ui, crate::icons::action::SAVE, "Save");
            icon_toggle(ui, crate::icons::action::PIN, true, "Pin");
            tool_button(ui, crate::icons::tool::SELECT, true, "Select");
            segmented(ui, &mut current, &["Pages", "Issues", "Changes"]);
            tabs(ui, &mut current, &["Terminals", "Cables", "Devices"]);
            chip(ui, "=A1", true);
            issue_pill(ui, 1, 2);
            row(ui, true, |ui| {
                ui.label("Motor starter");
            });
            menu_item(
                ui,
                Some(crate::icons::action::SAVE),
                "Save",
                Some("Ctrl+S"),
                true,
            );
            menu_item(ui, None, "Rules", Some("Comes later"), false);
            banner(ui, Level::Warning, "2 pages have no title", |ui| {
                ghost_button(ui, "Show");
            });
            empty_state(
                ui,
                EmptySize::Screen,
                crate::icons::panel::PAGES,
                "Start a project",
                "Draw a schematic, or open the example.",
                |ui| {
                    primary_button(ui, "New project");
                },
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_long_banner_wraps_inside_its_width_and_keeps_its_action() {
        let ctx = egui::Context::default();
        let long = "A sentence much longer than the panel it sits in, so that it has to wrap onto more lines instead of running past the right edge. ".repeat(3);
        let mut seen = None;
        crate::apply_with(&ctx, crate::ThemeChoice::Dark, crate::Density::ALL[0]);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(400.0);
            let mut action = None;
            let banner = banner(ui, Level::Info, &long, |ui| {
                action = Some(ghost_button(ui, "Show").rect);
            });
            seen = Some((banner.rect, action));
        });
        output.textures_delta.clear();
        let (rect, action) = seen.unwrap();
        assert!(rect.width() <= 400.5, "{rect:?} is wider than its panel");
        assert!(rect.height() > 40.0, "{rect:?} did not wrap");
        let action = action.expect("the action was drawn");
        assert!(rect.contains_rect(action), "{action:?} outside {rect:?}");
    }

    #[test]
    fn every_widget_lays_out_in_every_theme_and_density() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            for density in crate::Density::ALL {
                lay_out_all(theme, density);
            }
        }
    }

    #[test]
    fn tabs_and_segmented_report_a_change_once() {
        let ctx = egui::Context::default();
        crate::apply(&ctx);
        let mut current = 1usize;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(!segmented(ui, &mut current, &["A", "B"]));
            assert!(!tabs(ui, &mut current, &["A", "B"]));
        });
        output.textures_delta.clear();
        assert_eq!(current, 1);
    }
}

#[cfg(test)]
mod tab_wrap_tests {
    use super::tabs_with_rects;

    #[test]
    fn tabs_wider_than_the_panel_go_on_a_second_row() {
        let ctx = egui::Context::default();
        crate::style::apply(&ctx);
        let labels = [
            "Circuits",
            "Motor starters",
            "Panel SCCR",
            "Busbar impedance",
            "Mechanical",
            "Busbar heat",
            "Assembly heat",
            "Energy",
        ];
        let mut rects = Vec::new();
        let mut width = 0.0;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(360.0, 400.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                width = ui.max_rect().right();
                rects = tabs_with_rects(ui, &mut 0, &labels).1;
            });
            out.textures_delta.clear();
        }
        assert_eq!(rects.len(), labels.len());
        assert!(rects.iter().all(|r| r.right() <= width + 0.5), "{rects:?}");
        assert!(rects.last().unwrap().top() > rects[0].top(), "{rects:?}");
    }
}
