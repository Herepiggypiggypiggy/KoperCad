//! Dock slots: a strip along the left, the right or the bottom of the canvas
//! that a panel can be dropped into. A panel that opts in with
//! [`super::panel::Panel::dockable`] shows two small buttons in its title bar
//! (dock left, dock right) and, while it is dragged, three snap zones light up
//! at the edges of the canvas; letting go over one docks it there.
//!
//! A docked panel is a pane of its slot: the slot is a resizable side or
//! bottom panel of the window (the canvas gets what is left), and the panels
//! in it share it equally. Its header has the buttons to float it again or
//! send it to another slot. Floated again, it comes back to where it was.
//!
//! egui has no docking; this is `panel.rs` and egui's own side panels, as
//! `docs/design/visual-redesign.md` section 8 describes. Where the panels are
//! docked is egui's persisted data, so it is kept between runs; View > Reset
//! panel layout floats them all again.

use eframe::egui;

/// How far from the canvas edge a drag has to go to be over a snap zone.
const ZONE: f32 = 72.0;
/// The size a slot opens at, and how small or large the person can drag it.
const SIDE_DEFAULT: f32 = 320.0;
const SIDE_MIN: f32 = 220.0;
const SIDE_MAX: f32 = 520.0;
const BOTTOM_DEFAULT: f32 = 240.0;
const BOTTOM_MIN: f32 = 140.0;
/// The header of a docked pane and the buttons in it.
/// The least a pane keeps when the divider between two panes is dragged: along
/// a side slot its height, along the bottom slot its width.
const PANE_MIN_HEIGHT: f32 = 120.0;
const PANE_MIN_WIDTH: f32 = 200.0;
/// How far the divider's grip reaches into a pane from the edge it shares.
const DIVIDER: f32 = 6.0;
const HEADER: f32 = 28.0;
const BUTTON: f32 = 22.0;

fn to_top_id(name: &str) -> egui::Id {
    egui::Id::new("dock_to_top").with(name)
}

/// The docked pane `name` shows its top again the next time it is drawn: what
/// it was scrolled down in is gone.
pub(super) fn scroll_to_top(ctx: &egui::Context, name: &str) {
    ctx.data_mut(|d| d.insert_temp(to_top_id(name), ()));
}

/// Where a panel is docked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Left,
    Right,
    Bottom,
}

impl Slot {
    pub(super) const ALL: [Slot; 3] = [Slot::Left, Slot::Right, Slot::Bottom];

    /// The name of the slot's side panel (its egui id, also in `EDGE_PANELS`).
    pub(super) fn name(self) -> &'static str {
        match self {
            Slot::Left => "dock_left",
            Slot::Right => "dock_right",
            Slot::Bottom => "dock_bottom",
        }
    }

    fn code(self) -> u8 {
        match self {
            Slot::Left => 1,
            Slot::Right => 2,
            Slot::Bottom => 3,
        }
    }

    fn from_code(code: u8) -> Option<Slot> {
        Slot::ALL.into_iter().find(|s| s.code() == code)
    }

    fn tip(self) -> &'static str {
        match self {
            Slot::Left => "Dock at the left edge",
            Slot::Right => "Dock at the right edge",
            Slot::Bottom => "Dock at the bottom edge",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Slot::Left => novo_theme::icons::ARROW_LINE_LEFT,
            Slot::Right => novo_theme::icons::ARROW_LINE_RIGHT,
            Slot::Bottom => novo_theme::icons::ARROW_LINE_DOWN,
        }
    }
}

/// The panels that are docked, in the order they were docked, with their slot
/// code. One list so that Reset panel layout can clear it and egui saves it.
fn list_id() -> egui::Id {
    egui::Id::new("dock_list")
}

pub(super) fn list(ctx: &egui::Context) -> Vec<(String, u8)> {
    ctx.data_mut(|d| d.get_persisted(list_id()))
        .unwrap_or_default()
}

/// The slot the panel named `name` is docked in.
pub(super) fn slot_of(ctx: &egui::Context, name: &str) -> Option<Slot> {
    list(ctx)
        .into_iter()
        .find(|(n, _)| n == name)
        .and_then(|(_, code)| Slot::from_code(code))
}

/// Docks the panel in `slot` (at the end of it), or floats it with `None`.
pub(super) fn set(ctx: &egui::Context, name: &str, slot: Option<Slot>) {
    if slot_of(ctx, name) != slot {
        ctx.data_mut(|d| d.insert_temp(changed_id(), SETTLE_FRAMES));
    }
    let mut all = list(ctx);
    all.retain(|(n, _)| n != name);
    let mut floated = floated_list(ctx);
    floated.retain(|n| n != name);
    // A window known by a changing title leaves entries behind: the lists
    // keep the newest ones only.
    if all.len() > MAX_ENTRIES {
        all.remove(0);
    }
    if floated.len() > MAX_ENTRIES {
        floated.remove(0);
    }
    match slot {
        Some(slot) => all.push((name.to_owned(), slot.code())),
        // The person floated it: a window that docks by default stays out.
        None => floated.push(name.to_owned()),
    }
    let lesson = lesson_card_shown(ctx);
    ctx.data_mut(|d| {
        d.insert_persisted(list_id(), all);
        d.insert_persisted(floated_id(), floated);
        // The lesson's own list: a float made now counts for the rest of this lesson only.
        let mut in_lesson: Vec<String> = d.get_temp(floated_lesson_id()).unwrap_or_default();
        in_lesson.retain(|n| n != name);
        if lesson && slot.is_none() {
            in_lesson.push(name.to_owned());
        }
        d.insert_temp(floated_lesson_id(), in_lesson);
    });
    ctx.request_repaint();
}

/// The most dock entries and floated names remembered.
const MAX_ENTRIES: usize = 64;

/// The window (command window or form) docked last: the one Escape closes.
pub(super) fn last_window(ctx: &egui::Context) -> Option<String> {
    // The list also remembers windows that are closed (their slot, for the next time they
    // open): only one that was drawn last frame is on screen to take Escape. A remembered,
    // closed "Place macro" window used to swallow every Escape of the drawing.
    let on_screen: Vec<String> = Slot::ALL
        .into_iter()
        .flat_map(|slot| shown_before(ctx, slot))
        .collect();
    list(ctx)
        .into_iter()
        .map(|(n, _)| n)
        .rev()
        .find(|n| (n.starts_with("window:") || n.starts_with("modal:")) && on_screen.contains(n))
}

fn floated_id() -> egui::Id {
    egui::Id::new("dock_floated")
}

fn floated_list(ctx: &egui::Context) -> Vec<String> {
    ctx.data_mut(|d| d.get_persisted(floated_id()))
        .unwrap_or_default()
}

/// Whether the person floated the window `name` on purpose (the float button
/// of its pane): a window that docks by default then stays floating.
pub(super) fn was_floated(ctx: &egui::Context, name: &str) -> bool {
    if lesson_card_shown(ctx) {
        // During a lesson only a float made in this lesson counts: a window the person floated
        // in earlier work (the Inspector, say) would otherwise float over the drawing the step
        // works in and the lesson card would lose its room.
        return ctx
            .data(|d| d.get_temp::<Vec<String>>(floated_lesson_id()))
            .unwrap_or_default()
            .iter()
            .any(|n| n == name);
    }
    floated_list(ctx).iter().any(|n| n == name)
}

fn floated_lesson_id() -> egui::Id {
    egui::Id::new("dock_floated_in_lesson")
}

/// Whether the Learn card is docked and was drawn last pass: a lesson is running.
pub(super) fn lesson_card_shown(ctx: &egui::Context) -> bool {
    slot_of(ctx, "lesson_card")
        .is_some_and(|slot| shown_before(ctx, slot).iter().any(|n| n == "lesson_card"))
}

fn default_id() -> egui::Id {
    egui::Id::new("dock_dialogs_by_default")
}

/// Turns on that a dialog window docks at the right edge when it opens, until
/// the person floats it (the app turns this on at start; the unit tests of
/// the individual windows leave it off and look at floating windows).
pub(super) fn set_dialogs_dock_by_default(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(default_id(), on));
}

pub(super) fn dialogs_dock_by_default(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(default_id()))
        .unwrap_or(false)
}

fn folded_id() -> egui::Id {
    egui::Id::new("dock_folded")
}

fn folded_list(ctx: &egui::Context) -> Vec<String> {
    ctx.data_mut(|d| d.get_persisted(folded_id()))
        .unwrap_or_default()
}

/// Whether the docked pane `name` is folded up to its header.
pub(super) fn is_folded(ctx: &egui::Context, name: &str) -> bool {
    folded_list(ctx).iter().any(|n| n == name)
}

pub(super) fn set_folded(ctx: &egui::Context, name: &str, folded: bool) {
    let mut all = folded_list(ctx);
    all.retain(|n| n != name);
    if folded {
        all.push(name.to_owned());
    }
    ctx.data_mut(|d| d.insert_persisted(folded_id(), all));
    ctx.request_repaint();
}

/// Unfolds a docked pane that has to be seen, and spares it from the pinned-pane rule.
pub(super) fn unfold_and_keep(ctx: &egui::Context, name: &str) {
    // Asked every frame while a question stands: only a folded pane is changed, since a
    // change asks for a repaint.
    if is_folded(ctx, name) {
        set_folded(ctx, name, false);
    }
    ctx.data_mut(|d| d.insert_temp(hand_opened_id(), name.to_owned()));
}

fn changed_id() -> egui::Id {
    egui::Id::new("dock_changed")
}

/// Frames between a dock change and the refit: the strip appears a pass or two
/// after the panel asks for it, and the fit must see the canvas at its new size.
const SETTLE_FRAMES: u8 = 4;

/// True once, a few frames after a panel was docked, moved to another slot or
/// floated: the canvas has a different size by then, so the app fits the view
/// again (the sheet would otherwise sit partly under the strip).
pub(super) fn take_changed(ctx: &egui::Context) -> bool {
    let left = ctx.data(|d| d.get_temp::<u8>(changed_id())).unwrap_or(0);
    if left == 0 {
        return false;
    }
    ctx.data_mut(|d| d.insert_temp(changed_id(), left - 1));
    ctx.request_repaint();
    left == 1
}

/// Floats every panel (Reset panel layout).
pub(super) fn reset(ctx: &egui::Context) {
    if !list(ctx).is_empty() {
        ctx.data_mut(|d| d.insert_temp(changed_id(), SETTLE_FRAMES));
    }
    ctx.data_mut(|d| {
        d.insert_persisted(list_id(), Vec::<(String, u8)>::new());
        d.insert_persisted(floated_id(), Vec::<String>::new());
        d.insert_persisted(folded_id(), Vec::<String>::new());
        d.insert_persisted(heights_id(), Vec::<(String, f32)>::new());
        d.insert_persisted(hand_id(), Vec::<(String, f32)>::new());
        d.insert_persisted(yielded_id(), Vec::<String>::new());
        for slot in Slot::ALL {
            d.remove::<bool>(sized_id(slot));
        }
    });
    set_navigator_right(ctx, false);
}

/// Which side the Pages column (and the Reports list) sits on: the left, as
/// ever, or the right. Saved with the window layout.
fn navigator_side_id() -> egui::Id {
    egui::Id::new("navigator_right")
}

pub(super) fn navigator_right(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.get_persisted(navigator_side_id()))
        .unwrap_or(false)
}

pub(super) fn set_navigator_right(ctx: &egui::Context, right: bool) {
    if navigator_right(ctx) != right {
        ctx.data_mut(|d| d.insert_temp(changed_id(), SETTLE_FRAMES));
    }
    ctx.data_mut(|d| d.insert_persisted(navigator_side_id(), right));
}

/// The button in the header of the Pages column and the Reports list that
/// sends it to the other side of the window.
pub(super) fn navigator_side_button(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let right = navigator_right(&ctx);
    let (icon, tip) = if right {
        (Slot::Left.icon(), "Move this column to the left side")
    } else {
        (Slot::Right.icon(), "Move this column to the right side")
    };
    if novo_theme::widgets::icon_toggle(ui, icon, false, tip).clicked() {
        set_navigator_right(&ctx, !right);
    }
}

/// The name the Pages column docks under.
pub(super) const PAGES: &str = "pages";

/// Whether the Reports list is a pane of a dock slot rather than a column.
pub(super) fn reports_docked(ctx: &egui::Context) -> Option<Slot> {
    slot_of(ctx, REPORTS)
}

/// Whether the Pages column is a pane of a dock slot rather than a column.
pub(super) fn pages_docked(ctx: &egui::Context) -> Option<Slot> {
    slot_of(ctx, PAGES)
}

/// The name the Reports list docks under.
pub(super) const REPORTS: &str = "reports_list";

/// The button in the header of the Pages column or the Reports list (`name`,
/// `what` is how the tip calls it) that makes it a pane of the strip on its
/// side, stacked with the panels already docked there.
pub(super) fn navigator_dock_button(ui: &mut egui::Ui, name: &str, what: &str) {
    let ctx = ui.ctx().clone();
    let slot = if navigator_right(&ctx) {
        Slot::Right
    } else {
        Slot::Left
    };
    let side = if slot == Slot::Right { "right" } else { "left" };
    let tip = format!("Dock {what} as a pane in the {side} strip, with other panels");
    if novo_theme::widgets::icon_toggle(ui, novo_theme::icons::SQUARE_SPLIT_VERTICAL, false, &tip)
        .clicked()
    {
        set(&ctx, name, Some(slot));
    }
}

/// A header button named for screen readers and the QA harness: its glyph alone says nothing.
trait Named {
    fn named(self, name: &str) -> Self;
}

impl Named for egui::Response {
    fn named(self, name: &str) -> Self {
        self.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
        self
    }
}

/// Where each slot was drawn this frame: the pane areas are laid out in it.
fn rect_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_rect", slot.code()))
}

pub(super) fn slot_rect(ctx: &egui::Context, slot: Slot) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp(rect_id(slot)))
}

/// The left edge of the right strip while a pane is docked there: a card
/// hanging from the right edge of the canvas stays left of it, even when the
/// canvas has not yet been made smaller.
pub(super) fn right_strip_left(ctx: &egui::Context) -> Option<f32> {
    if shown_before(ctx, Slot::Right).is_empty() {
        return None;
    }
    slot_rect(ctx, Slot::Right).map(|r| r.left())
}

/// The panels that drew a pane in a slot, this pass and the one before: the
/// slot is only there (and the canvas only made smaller) while one did.
fn shown_id(slot: Slot, previous: bool) -> egui::Id {
    egui::Id::new(("dock_shown", slot.code(), previous))
}

fn entered_id() -> egui::Id {
    egui::Id::new("dock_lesson_entered")
}

fn focus_id() -> egui::Id {
    egui::Id::new("dock_lesson_focus")
}

/// The pane the running lesson step works in (set by the lesson card each frame, `None` for a
/// step that points at no pane). A new step opens its pane if it was folded; the person can fold
/// it again while the step runs.
pub(super) fn set_lesson_focus(
    ctx: &egui::Context,
    step: Option<&str>,
    pane: Option<&'static str>,
) {
    let now = step.map(str::to_owned).zip(pane.map(str::to_owned));
    let before = ctx.data(|d| d.get_temp::<(String, String)>(entered_id()));
    if now != before {
        if let Some((_, p)) = &now {
            set_folded(ctx, p, false);
        }
        // A new step starts from its own layout.
        ctx.data_mut(|d| d.remove::<String>(hand_opened_id()));
        ctx.data_mut(|d| match now {
            Some(n) => {
                d.insert_temp(entered_id(), n);
            }
            None => d.remove::<(String, String)>(entered_id()),
        });
    }
    ctx.data_mut(|d| {
        if let Some(p) = pane {
            d.insert_temp(focus_id(), p.to_owned());
        } else {
            d.remove::<String>(focus_id());
        }
    });
}

/// True for the first passes of a lesson step that works in the pane `pane`: the pane scrolls the
/// control the step points at into view then (a short Defects pane under a whole Learn card; the
/// first passes may still lay out at another height), and the person's own scrolling stays after.
pub(super) fn first_pass_of_step_in(ctx: &egui::Context, pane: &str) -> bool {
    let Some((step, p)) = ctx.data(|d| d.get_temp::<(String, String)>(entered_id())) else {
        return false;
    };
    if p != pane {
        return false;
    }
    let seen = egui::Id::new(("dock_step_scrolled", pane));
    let (was, n) = ctx
        .data(|d| d.get_temp::<(String, u32)>(seen))
        .unwrap_or_default();
    let n = if was == step { n } else { 0 };
    ctx.data_mut(|d| d.insert_temp(seen, (step, n + 1)));
    n < 12
}

fn hand_opened_id() -> egui::Id {
    egui::Id::new("dock_hand_opened")
}

/// The folded pane the person last unfolded by its header: a lesson card that wants the whole
/// slot leaves it the room it needs, or the pane would fold again in the same frame.
fn hand_opened(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp(hand_opened_id()))
}

/// The lesson's pane, only while the lesson card is docked in the stack.
fn lesson_focus(ctx: &egui::Context) -> Option<String> {
    slot_of(ctx, "lesson_card")?;
    ctx.data(|d| d.get_temp::<String>(focus_id()))
}

/// Panes whose hand size gives way (persisted, per pane). The rule, in full:
/// - a pane the person sized by hand keeps that height, whatever the others do;
/// - when another pane is opened below it, the hand sizes above give way: the pane just opened
///   keeps the room the rules gave it and those panes are marked;
/// - a mark ends only when the person drags that pane's own edge, double clicks it, or unfolds
///   it again; dragging another pane's edge changes nothing for it;
/// - folding keeps the size and the mark; a short window never folds a hand-sized pane that is
///   not marked; "Reset panel layout" forgets sizes and marks;
/// - both are persisted, so they survive a restart (panes opened in the first frames of a
///   start are not "opened by the person" and mark nothing).
fn yielded_id() -> egui::Id {
    egui::Id::new("dock_pane_hand_yielded")
}

fn yielded(ctx: &egui::Context, name: &str) -> bool {
    let all: Vec<String> = ctx
        .data_mut(|d| d.get_persisted(yielded_id()))
        .unwrap_or_default();
    all.iter().any(|n| n == name)
}

fn set_yielded(ctx: &egui::Context, name: &str, on: bool) {
    let mut all: Vec<String> = ctx
        .data_mut(|d| d.get_persisted(yielded_id()))
        .unwrap_or_default();
    if all.iter().any(|n| n == name) == on {
        return;
    }
    all.retain(|n| n != name);
    if on {
        all.push(name.to_owned());
    }
    ctx.data_mut(|d| d.insert_persisted(yielded_id(), all));
}

fn opened_count_id() -> egui::Id {
    egui::Id::new("dock_opened_count")
}

fn yield_seen_id() -> egui::Id {
    egui::Id::new("dock_yield_seen")
}

fn last_opened_id() -> egui::Id {
    egui::Id::new("dock_last_opened")
}

/// The pane that was docked most recently (the one the person just opened): the stack's own
/// folding spares it while it folds the others.
fn last_opened(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp(last_opened_id()))
}

fn register(ctx: &egui::Context, slot: Slot, name: &str) {
    // The Inspector docks itself whenever something is selected: that is not the person opening a
    // pane they want room for, so it never counts as the newest pane (it folds first instead).
    if name != "inspector" && !shown_before(ctx, slot).iter().any(|n| n == name) {
        ctx.data_mut(|d| {
            d.insert_temp(last_opened_id(), name.to_owned());
            // Counted, not compared by name: closing a pane and opening it again is an opening.
            let n = d.get_temp::<u32>(opened_count_id()).unwrap_or(0);
            d.insert_temp(opened_count_id(), n.wrapping_add(1));
        });
        make_room_under_lesson(ctx, slot, name);
    }
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<String>>(shown_id(slot, false))
            .push(name.to_owned());
    });
}

/// The long reports and the plant windows: a lesson asks the learner to read a finding in them
/// or to work their buttons.
const LONG_REPORTS: &[&str] = &[
    "window:Standards check",
    "window:Design review",
    "window:Filter plant",
    "window:Air unit",
    "window:Pump pit",
    "window:Rails and ducts",
];

/// Under a docked lesson card there is room for one long report or for the other panes, not
/// both: a report that docks there folds the panes docked before it (the Live, Defects and
/// Measure cards, the Inspector, other windows). Their headers stay, so one click opens them again (lesson walk
/// RW-24: a standards report a few lines high).
fn make_room_under_lesson(ctx: &egui::Context, slot: Slot, name: &str) {
    if !LONG_REPORTS.contains(&name) || slot_of(ctx, "lesson_card") != Some(slot) {
        return;
    }
    for older in shown_before(ctx, slot) {
        let card = ["inspector", "live_card", "defects_card", "measure_card"];
        if older.starts_with("window:") || card.contains(&older.as_str()) {
            set_folded(ctx, &older, true);
        }
    }
}

fn shown_before(ctx: &egui::Context, slot: Slot) -> Vec<String> {
    ctx.data(|d| d.get_temp(shown_id(slot, true)))
        .unwrap_or_default()
}

/// Which pane of how many a panel is: the panels of a slot in the order they
/// were docked, those that drew last pass and this panel.
fn pane(ctx: &egui::Context, slot: Slot, name: &str) -> (usize, Vec<String>) {
    let before = shown_before(ctx, slot);
    let order: Vec<String> = list(ctx)
        .into_iter()
        .filter(|(n, code)| *code == slot.code() && (n == name || before.contains(n)))
        .map(|(n, _)| n)
        .collect();
    let at = order.iter().position(|n| n == name).unwrap_or(0);
    (at, order)
}

fn weights_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_weights", slot.code()))
}

/// The share of its slot each of `n` panes has (they add up to one): equal
/// until a divider is dragged, and equal again when the number of panes
/// changes.
fn weights(ctx: &egui::Context, slot: Slot, n: usize) -> Vec<f32> {
    let stored: Option<Vec<f32>> = ctx.data_mut(|d| d.get_persisted(weights_id(slot)));
    match stored {
        Some(w) if w.len() == n && n > 0 => w,
        _ => vec![1.0 / n.max(1) as f32; n.max(1)],
    }
}

fn set_weights(ctx: &egui::Context, slot: Slot, w: Vec<f32>) {
    ctx.data_mut(|d| d.insert_persisted(weights_id(slot), w));
}

/// The share of a slot a pane gets: its weight of the slot, stacked down a
/// side slot and laid side by side along the bottom one.
fn split(rect: egui::Rect, slot: Slot, w: &[f32], at: usize) -> egui::Rect {
    let before: f32 = w[..at].iter().sum();
    let part = w[at];
    match slot {
        Slot::Bottom => egui::Rect::from_min_size(
            egui::pos2(rect.left() + rect.width() * before, rect.top()),
            egui::vec2(rect.width() * part, rect.height()),
        ),
        Slot::Left | Slot::Right => egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + rect.height() * before),
            egui::vec2(rect.width(), rect.height() * part),
        ),
    }
}

/// How much of its slot a folded pane keeps: its header, and along the bottom
/// slot a short stub of the header so the panes beside it keep their room.
const FOLDED_WIDTH: f32 = 180.0;

/// The height an unfolded pane of a side slot opens at.
const PANE_DEFAULT_HEIGHT: f32 = 340.0;
/// The share of a side slot that the panes beside a whole-slot pane can keep between them.
const OTHERS_SHARE: f32 = 0.45;
/// The most height a pane can be dragged to.
const PANE_MAX_HEIGHT: f32 = 4000.0;

fn heights_id() -> egui::Id {
    egui::Id::new("dock_pane_heights")
}

/// The height the unfolded pane `name` of a side slot asks for. Persisted: a
/// pane keeps the height the person gave it, whatever the others do.
fn pane_height(ctx: &egui::Context, name: &str) -> f32 {
    let all: Vec<(String, f32)> = ctx
        .data_mut(|d| d.get_persisted(heights_id()))
        .unwrap_or_default();
    all.into_iter()
        .find(|(n, _)| n == name)
        .map_or_else(|| default_height(ctx, name), |(_, h)| h)
}

fn default_height(ctx: &egui::Context, name: &str) -> f32 {
    // A pane the person never sized opens as tall as its content
    // needs (up to its slot): a form whose buttons sit below the
    // fold used to end at the default height with them cut off.
    let want = wanted(ctx, name).map_or(0.0, |w| w.y + FORM_CHROME);
    if CONTENT_SIZED.contains(&name) && want > 0.0 {
        // A short card takes only what it needs, so the pane under it gets the rest.
        return want.clamp(PANE_MIN_HEIGHT.min(want), PANE_MAX_HEIGHT);
    }
    PANE_DEFAULT_HEIGHT.max(want).min(PANE_MAX_HEIGHT)
}

/// Panes that open as tall as their content (not the default height) until the person sizes them.
const CONTENT_SIZED: &[&str] = &["live_card"];

/// Header and padding around the body of a docked pane.
const FORM_CHROME: f32 = HEADER + 1.0 + 12.0;
/// The solid scroll bar a docked form with a wide row shows along its bottom edge: counted in what
/// a form asks for (Export EPLAN cut its Export and Cancel buttons in half without it).
const FORM_BAR: f32 = 12.0;

fn wanted_id(name: &str) -> egui::Id {
    egui::Id::new(("dock_wanted", name))
}

/// The size the body of a pane used last pass (content, not clipped).
pub(super) fn wanted(ctx: &egui::Context, name: &str) -> Option<egui::Vec2> {
    ctx.data(|d| d.get_temp(wanted_id(name)))
}

fn scrolls_id(name: &str) -> egui::Id {
    egui::Id::new(("dock_scrolls", name))
}

/// What a pane that clips (no scroll area of its own) needs to show all of its content:
/// the height of its body used last pass plus its chrome. 0 for a pane that scrolls
/// and is not content sized (a long form shares the room instead) or that has not been shown yet.
fn clipped_need(ctx: &egui::Context, name: &str) -> f32 {
    // The Defects card scrolls, but its injector (kind, device, Inject) must be on screen:
    // without a stated need it was squeezed to its title and disclaimer (walk rows AL-11, KOP-402).
    if name == "defects_card" {
        let want = wanted(ctx, name).map_or(0.0, |w| w.y + FORM_CHROME);
        return want.min(DEFECTS_NEED_CAP);
    }
    let scrolls = ctx
        .data(|d| d.get_temp::<bool>(scrolls_id(name)))
        .unwrap_or(true);
    if scrolls && !CONTENT_SIZED.contains(&name) {
        return 0.0;
    }
    wanted(ctx, name).map_or(0.0, |w| w.y + FORM_CHROME)
}

/// The most a docked form (a `modal:` pane such as Macros) asks the other panes to leave it:
/// its action rows (list, Export, Place) must be reachable, the rest scrolls inside the pane.
const FORM_NEED_CAP: f32 = 240.0;

/// The least the Live card asks for beside other panes: its Reset row and an operate row.
const LIVE_NEED_MIN: f32 = 200.0;

/// With three panes open and no lesson card: what the form opened last may ask for, and what the
/// forms above it ask for.
const THREE_NEWEST: f32 = 300.0;
const THREE_FORM: f32 = 280.0;

/// The room the Defects card asks for: its injector with the choices open below the heading.
const DEFECTS_NEED_CAP: f32 = 260.0;

/// The cap for a long report just opened under a docked lesson card: it is being read now.
const FORM_NEED_CAP_UNDER_LESSON: f32 = 360.0;

/// The height the form or Inspector just opened beside the pinned lesson card gets: enough for
/// the part a step sends the person to. The card keeps [`PINNED_MIN`] and scrolls the rest.
const OPENED_NEED: f32 = 360.0;
/// What a form the person just opened by a command (no lesson) may ask for beside the Inspector:
/// export options, PLC cards and the like have a button row below a long body.
const JUST_OPENED_NEED: f32 = 480.0;

/// The pane name of the add-on kit wizard (`modal:` plus the id it is drawn with).
const WIZARD_PANE: &str = "modal:addon_wizard";

fn room_id(name: &str) -> egui::Id {
    egui::Id::new(("dock_room", name))
}

/// Called each pass by a body that shows a long form in a pane that is not one
/// by name (the Inspector's plate setup): it gets [`OPENED_NEED`] beside the card.
pub(super) fn ask_room(ctx: &egui::Context, name: &str) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(room_id(name), pass));
}

fn asked_room(ctx: &egui::Context, name: &str) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(room_id(name)))
        .is_some_and(|pass| pass + 1 >= now)
}

/// Docked dialogs (`window:` panes) and modal forms (`modal:` panes): the forms with action rows.
fn is_form(name: &str) -> bool {
    name.starts_with("window:") || name.starts_with("modal:")
}

/// The need the stack rules honour: [`clipped_need`], and for a docked form its content
/// height up to [`FORM_NEED_CAP`], so the pinned lesson card yields to it as it does to Live.
fn stated_need(ctx: &egui::Context, name: &str) -> f32 {
    if !is_form(name) {
        return clipped_need(ctx, name);
    }
    // A form that scrolls its own body (Wire numbering, Rename terminals) fills its pane, so its
    // measured size is just the pane it was given: it asks for the cap while it is open.
    // The form a lesson step works in (the newest one the learner opened, or the one the step
    // points at) gets room to read under the card: a long report, a settings form, a program box.
    let newest_under_lesson = slot_of(ctx, "lesson_card").is_some()
        && (last_opened(ctx).as_deref() == Some(name)
            || lesson_focus(ctx).as_deref() == Some(name));
    // A kit wizard just opened from Ctrl+K has its pages and Create to reach: it is the thing the
    // person is doing now, so it is not squeezed to a strip beside Heat or the Inspector.
    let wizard = name == WIZARD_PANE && last_opened(ctx).as_deref() == Some(name);
    // The form the person just opened by a command (Export PDF options, Add PLC card, Place macro) is
    // what they are doing now: with an item selected it is not left 140 px under the Inspector with
    // its buttons below the fold.
    let just_opened = last_opened(ctx).as_deref() == Some(name);
    let cap = if newest_under_lesson {
        FORM_NEED_CAP_UNDER_LESSON
    } else if wizard {
        OPENED_NEED
    } else if just_opened {
        JUST_OPENED_NEED
    } else {
        FORM_NEED_CAP
    };
    let scrolls = ctx
        .data(|d| d.get_temp::<bool>(scrolls_id(name)))
        .unwrap_or(true);
    if !scrolls {
        return cap;
    }
    // The form a step works in keeps a usable height even when its content is short at the
    // moment (a program box with two lines, a library with two rows).
    let usable = if newest_under_lesson || wizard {
        FORM_USABLE
    } else {
        0.0
    };
    wanted(ctx, name).map_or(0.0, |w| (w.y + FORM_CHROME + FORM_BAR).max(usable).min(cap))
}

fn sized_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_sized", slot.code()))
}

fn edge_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_edge", slot.code()))
}

/// The slot's inner edge as a strip inside the pane's own area. The panel's resize handle sits
/// under the pane, so any widget of the pane near the edge (a scroll area, a row of buttons)
/// took the drag and the slot could not be resized while a pane had content. This strip is
/// registered after the content and has no content of its own, so it wins; a drag asks
/// `spacers` for a new size, which clamps it like the panel's own handle does.
fn edge_grip(ui: &mut egui::Ui, id: egui::Id, slot: Slot, sub: egui::Rect, slot_area: egui::Rect) {
    let ctx = ui.ctx().clone();
    let grip = match slot {
        Slot::Right => {
            egui::Rect::from_x_y_ranges(sub.left()..=sub.left() + DIVIDER, sub.y_range())
        }
        Slot::Left => {
            egui::Rect::from_x_y_ranges(sub.right() - DIVIDER..=sub.right(), sub.y_range())
        }
        Slot::Bottom => egui::Rect::from_x_y_ranges(sub.x_range(), sub.top()..=sub.top() + DIVIDER),
    }
    .intersect(slot_area);
    let response = ui.interact(grip, id.with("edge"), egui::Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ctx.set_cursor_icon(if slot == Slot::Bottom {
            egui::CursorIcon::ResizeVertical
        } else {
            egui::CursorIcon::ResizeHorizontal
        });
    }
    if response.double_clicked() {
        // The usual size again, as a double click on the panel's own handle gives.
        ctx.data_mut(|d| {
            d.remove::<egui::containers::panel::PanelState>(egui::Id::new(slot.name()));
            d.remove::<bool>(sized_id(slot));
        });
        ctx.request_repaint();
    } else if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
    {
        let size = match slot {
            Slot::Right => slot_area.right() - at.x,
            Slot::Left => at.x - slot_area.left(),
            Slot::Bottom => slot_area.bottom() - at.y,
        };
        ctx.data_mut(|d| {
            d.insert_temp(edge_id(slot), size);
            d.insert_temp(sized_id(slot), true);
        });
        ctx.request_repaint();
    }
}

fn widen_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_widen", slot.code()))
}

/// The pane that widened a strip and the width the strip had before, so the strip narrows again
/// when that pane is gone (a strip the person sized keeps its size).
fn widened_by_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_widened_by", slot.code()))
}

/// Notes what a pane's body used. A side pane whose content is wider than its
/// strip asks the strip to open wider (once per width; the person can still
/// drag it back), up to the most a strip may be. A table wider than that
/// scrolls sideways in the pane.
fn remember_want(ctx: &egui::Context, name: &str, slot: Slot, used: egui::Vec2, strip_width: f32) {
    let prev = wanted(ctx, name);
    ctx.data_mut(|d| d.insert_temp(wanted_id(name), used));
    if prev.is_none_or(|p| (p.y - used.y).abs() > 1.0) {
        ctx.request_repaint();
    }
    if slot == Slot::Bottom {
        return;
    }
    let need = used.x + 12.0;
    let most = SIDE_MAX.min(ctx.content_rect().width() * 0.5);
    // While a button is held the person may be dragging the strip's edge: content that is wider
    // than the strip must not push it back out (it clips or scrolls instead).
    let held = ctx.input(|i| i.pointer.any_down());
    // A strip the person sized stays that size: wider content clips or scrolls in it.
    let sized = ctx.data(|d| d.get_temp::<bool>(sized_id(slot)).unwrap_or(false));
    if !held
        && !sized
        && need > strip_width + 2.0
        && prev.is_none_or(|p| (p.x - used.x).abs() > 1.0)
    {
        let asked = need.min(most);
        if asked > strip_width + 2.0 {
            ctx.data_mut(|d| {
                d.insert_temp(widen_id(slot), asked);
                if d.get_temp::<(String, f32)>(widened_by_id(slot)).is_none() {
                    d.insert_temp(widened_by_id(slot), (name.to_owned(), strip_width));
                }
            });
            ctx.request_repaint();
        }
    }
}

/// Opens docked pane `name` as the fold arrow does under a lesson card: the other unpinned panes
/// of its stack fold up so it has the room it asked for. A floating pane is left alone.
pub(super) fn open_exclusive(ctx: &egui::Context, name: &str) {
    let Some(slot) = slot_of(ctx, name) else {
        return;
    };
    for other in pane(ctx, slot, name).1.iter().filter(|n| *n != name) {
        if !is_pinned(other) {
            set_folded(ctx, other, true);
        }
    }
    set_folded(ctx, name, false);
}

/// A pane that asked for the whole height of its slot (a long form with a
/// chat) gets it the first time it docks; a height the person gave it stays.
pub(super) fn open_tall(ctx: &egui::Context, name: &str) {
    let all: Vec<(String, f32)> = ctx
        .data_mut(|d| d.get_persisted(heights_id()))
        .unwrap_or_default();
    if !all.iter().any(|(n, _)| n == name) {
        set_pane_height(ctx, name, Some(PANE_MAX_HEIGHT));
    }
}

/// A pane gets `height` the first time it docks (a height the person gave it
/// stays). For forms that need more than the default but not the whole slot.
pub(super) fn open_at(ctx: &egui::Context, name: &str, height: f32) {
    let all: Vec<(String, f32)> = ctx
        .data_mut(|d| d.get_persisted(heights_id()))
        .unwrap_or_default();
    if !all.iter().any(|(n, _)| n == name) {
        set_pane_height(ctx, name, Some(height.min(PANE_MAX_HEIGHT)));
    }
}

/// Opens the bottom slot to at least `height` (at most half the window) for a
/// pane that needs the room, unless the person has dragged its edge.
pub(super) fn grow_bottom(ctx: &egui::Context, height: f32) {
    let slot = Slot::Bottom;
    let sized = ctx.data(|d| d.get_temp::<bool>(sized_id(slot)).unwrap_or(false));
    let wanted = height.min(ctx.content_rect().height() * 0.5);
    if !sized && slot_rect(ctx, slot).is_some_and(|r| r.height() + 1.0 < wanted) {
        ctx.data_mut(|d| d.insert_temp(edge_id(slot), wanted));
        ctx.request_repaint();
    }
}

/// Raises the height of pane `name` to at least `height` (it never shrinks).
pub(super) fn grow_to(ctx: &egui::Context, name: &str, height: f32) {
    if pane_height(ctx, name) < height {
        set_pane_height(ctx, name, Some(height));
    }
}

fn hand_id() -> egui::Id {
    egui::Id::new("dock_pane_hand_heights")
}

/// The height the person gave pane `name` by dragging its bottom edge, if they did. It is kept
/// apart from [`pane_height`] (what the layout rules are asked for), and applied after the
/// rules, so the rules never re-balance the panes around it. Persisted.
fn hand_height(ctx: &egui::Context, name: &str) -> Option<f32> {
    let all: Vec<(String, f32)> = ctx
        .data_mut(|d| d.get_persisted(hand_id()))
        .unwrap_or_default();
    all.into_iter().find(|(n, _)| n == name).map(|(_, h)| h)
}

/// The person gave pane `name` `height` by dragging its edge; `None` (a double click) gives
/// the layout rules their say again.
fn set_by_hand(ctx: &egui::Context, name: &str, height: Option<f32>) {
    let mut all: Vec<(String, f32)> = ctx
        .data_mut(|d| d.get_persisted(hand_id()))
        .unwrap_or_default();
    all.retain(|(n, _)| n != name);
    if let Some(h) = height {
        set_yielded(ctx, name, false);
        all.push((name.to_owned(), h.clamp(PANE_MIN_HEIGHT, PANE_MAX_HEIGHT)));
        if all.len() > MAX_ENTRIES {
            all.remove(0);
        }
    }
    ctx.data_mut(|d| d.insert_persisted(hand_id(), all));
}

/// The least a pane keeps when the one above it is dragged taller: its header and a strip of
/// its body (it scrolls).
const PANE_STRIP: f32 = HEADER + 1.0 + 40.0;

/// Panes the person sized by hand get exactly that height, whatever the rules gave them. A pane
/// dragged taller takes the room from the open panes below it that were not sized by hand, down
/// to a strip each, and what is still missing scrolls the stack; one dragged shorter gives the
/// room to the next such pane, or leaves it empty at the bottom. `rects` is the layout of the rules: `(top, height)` per pane.
fn apply_hand(rects: &mut [(f32, f32)], folded: &[bool], hand: &[Option<f32>], total: f32) -> f32 {
    let mut heights: Vec<f32> = rects.iter().map(|r| r.1).collect();
    for k in 0..heights.len() {
        let Some(want) = hand.get(k).copied().flatten().filter(|_| !folded[k]) else {
            continue;
        };
        let mut delta = want - heights[k];
        heights[k] = want;
        let below = |i: &usize| !folded[*i] && hand.get(*i).copied().flatten().is_none();
        if delta > 0.0 {
            for i in (k + 1..heights.len()).filter(below) {
                let take = delta.min((heights[i] - PANE_STRIP).max(0.0));
                heights[i] -= take;
                delta -= take;
            }
        } else if let Some(i) = (k + 1..heights.len()).find(below) {
            heights[i] -= delta;
        }
    }
    let mut top = 0.0;
    for (r, h) in rects.iter_mut().zip(&heights) {
        *r = (top, *h);
        top += h;
    }
    (top - total).max(0.0)
}

fn set_pane_height(ctx: &egui::Context, name: &str, height: Option<f32>) {
    let mut all: Vec<(String, f32)> = ctx
        .data_mut(|d| d.get_persisted(heights_id()))
        .unwrap_or_default();
    all.retain(|(n, _)| n != name);
    if let Some(h) = height {
        all.push((name.to_owned(), h.clamp(PANE_MIN_HEIGHT, PANE_MAX_HEIGHT)));
    }
    if all.len() > MAX_ENTRIES {
        all.remove(0);
    }
    ctx.data_mut(|d| d.insert_persisted(heights_id(), all));
}

fn pane_rect_id(name: &str) -> egui::Id {
    egui::Id::new(("dock_pane_rect", name))
}

/// What each side slot shows, for the scene dump: the panes in order with
/// their height, and `gap`, the empty room under the last open pane (0 when
/// the stack fills the slot).
pub(super) fn dump(ctx: &egui::Context) -> Vec<String> {
    let mut out = Vec::new();
    for slot in [Slot::Left, Slot::Right] {
        let Some(area) = slot_rect(ctx, slot) else {
            continue;
        };
        let shown = shown_before(ctx, slot);
        let panes: Vec<(String, egui::Rect)> = list(ctx)
            .into_iter()
            .filter(|(n, c)| *c == slot.code() && shown.contains(n))
            .filter_map(|(n, _)| {
                let r: egui::Rect = ctx.data(|d| d.get_temp(pane_rect_id(&n)))?;
                Some((n, r))
            })
            .collect();
        if panes.is_empty() {
            continue;
        }
        let bottom = panes
            .iter()
            .map(|(_, r)| r.bottom())
            .fold(f32::MIN, f32::max);
        let names: Vec<String> = panes
            .iter()
            .map(|(n, r)| format!("{n} {:.0}", r.height()))
            .collect();
        // A pinned pane (the lesson card) shorter than its guaranteed minimum is
        // flagged, for the QA guard scenarios.
        let pinned = panes
            .iter()
            .find(|(n, _)| is_pinned(n))
            .map(|(n, r)| {
                let least = PINNED_MIN.min(area.height() * PINNED_SHARE) - 1.0;
                // What its content needs (capped like the rule does): `fits` or `CUT`.
                let want = wanted(ctx, n)
                    .map_or(0.0, |w| w.y + FORM_CHROME)
                    .min(area.height() * PINNED_WANT_SHARE);
                match (r.height() >= least, r.height() >= want - 1.0) {
                    (true, true) => " pinned ok fits",
                    (true, false) => " pinned ok CUT",
                    (false, _) => " pinned SHORT",
                }
            })
            .unwrap_or("");
        // A window floating over the strip hides the panes under it (a lesson's Next button);
        // flagged for the QA guard scenarios when a pinned pane is shown.
        let covered = if pinned.is_empty() {
            ""
        } else {
            let over = ctx.memory(|m| {
                m.layer_ids()
                    .filter(|l| l.order == egui::Order::Middle)
                    .filter_map(|l| m.area_rect(l.id))
                    .any(|r| r.intersect(area).width() > 8.0 && r.intersect(area).height() > 8.0)
            });
            if over { " covered" } else { " clear" }
        };
        // A pane that clips (Live) with part of its content out of reach: `content CUT`.
        let cut: Vec<&str> = panes
            .iter()
            .filter(|(n, r)| clipped_need(ctx, n) > r.height() + 1.0 && !is_pinned(n))
            .map(|(n, _)| n.as_str())
            .collect();
        let content = if cut.is_empty() {
            // `content fits` when a pane that clips is shown and none hides content.
            if panes
                .iter()
                .any(|(n, _)| CONTENT_SIZED.contains(&n.as_str()))
            {
                " content fits".to_owned()
            } else {
                String::new()
            }
        } else {
            format!(" content CUT {}", cut.join("+"))
        };
        out.push(format!(
            "{} panes {} gap {:.0}{pinned}{covered}{content}",
            slot.name(),
            names.join(", "),
            (area.bottom() - bottom).max(0.0).round()
        ));
    }
    out
}

fn scroll_id(slot: Slot) -> egui::Id {
    egui::Id::new(("dock_stack_scroll", slot.code()))
}

fn stack_scroll(ctx: &egui::Context, slot: Slot) -> f32 {
    ctx.data(|d| d.get_temp(scroll_id(slot))).unwrap_or(0.0)
}

/// Shares `room` among panes that ask for `asked` heights (0 = none). When
/// they all fit each gets what it asked; otherwise the small ones keep their
/// size and the large ones split what is left equally, so a short form never
/// takes room a long form needs.
fn share(room: f32, asked: &[f32]) -> Vec<f32> {
    if asked.iter().sum::<f32>() <= room {
        return asked.to_vec();
    }
    // A pane that asks for the whole slot (a chat, a long report) takes what the
    // others leave, but never starves them: the others share up to
    // [`OTHERS_SHARE`] of the room, each at least [`PANE_MIN_HEIGHT`] and at
    // most what it asked for, so a form docked beside it stays usable.
    if asked.iter().any(|h| *h >= PANE_MAX_HEIGHT) {
        let fills = asked.iter().filter(|h| **h >= PANE_MAX_HEIGHT).count() as f32;
        let n_others = asked
            .iter()
            .filter(|h| **h < PANE_MAX_HEIGHT && **h > 0.0)
            .count();
        let each_other = if n_others == 0 {
            0.0
        } else {
            (room * OTHERS_SHARE / n_others as f32).max(PANE_MIN_HEIGHT)
        };
        let keep = |h: f32| if h > 0.0 { h.min(each_other) } else { 0.0 };
        let others: f32 = asked
            .iter()
            .filter(|h| **h < PANE_MAX_HEIGHT)
            .map(|h| keep(*h))
            .sum();
        let each = ((room - others) / fills).max(PANE_MIN_HEIGHT);
        return asked
            .iter()
            .map(|h| {
                if *h >= PANE_MAX_HEIGHT {
                    each
                } else {
                    keep(*h)
                }
            })
            .collect();
    }
    let mut order: Vec<usize> = (0..asked.len()).filter(|i| asked[*i] > 0.0).collect();
    order.sort_by(|a, b| asked[*a].total_cmp(&asked[*b]));
    let mut out = vec![0.0; asked.len()];
    let mut left = room;
    let mut n = order.len();
    for i in order {
        let fair = left / n as f32;
        let got = asked[i].min(fair);
        out[i] = got;
        left -= got;
        n -= 1;
    }
    out
}

/// A side slot's panes as a stack from the top: each pane with its offset from
/// the top of the stack and its height, and how much the stack is taller than
/// `total`. A folded pane is its header; the others have the height they ask
/// for, and when they do not all fit they shrink together (each keeps
/// [`PANE_MIN_HEIGHT`]) before the stack scrolls. The last open pane is
/// stretched to the end of the slot, so nothing is left empty below it.
/// `items` are the (asked height, folded) of the panes in order.
fn stack_layout(total: f32, items: &[(f32, bool)]) -> (Vec<(f32, f32)>, f32) {
    let header = HEADER + 1.0;
    let fixed: f32 = items.iter().filter(|(_, f)| *f).count() as f32 * header;
    let room = (total - fixed).max(0.0);
    let heights = share(
        room,
        &items
            .iter()
            .map(|(h, f)| if *f { 0.0 } else { *h })
            .collect::<Vec<_>>(),
    );
    let mut top = 0.0;
    let mut out = Vec::with_capacity(items.len());
    for ((h, folded), got) in items.iter().zip(heights) {
        let height = if *folded {
            header
        } else {
            got.max(PANE_MIN_HEIGHT.min(*h))
        };
        out.push((top, height));
        top += height;
    }
    // The last open pane takes what is left of the slot, so a docked stack
    // fills its height and a body with its own scroll area has the room
    // instead of a short cropped strip above an empty slot.
    if let Some(last) = items.iter().rposition(|(_, folded)| !*folded) {
        let spare = total - top;
        if spare > 0.0 {
            out[last].1 += spare;
            for entry in &mut out[last + 1..] {
                entry.0 += spare;
            }
            top += spare;
        }
    }
    (out, (top - total).max(0.0))
}

/// Panes a running lesson (or similar guided card) lives in: they keep a
/// guaranteed minimum height in a side stack, and the other panes fold up
/// (shown as their header, nothing persisted) or shrink before they take it.
const PINNED: &[&str] = &["lesson_card"];
/// The least height a pinned pane keeps: its text and the Next / Skip / Show me
/// buttons. Capped at [`PINNED_SHARE`] of a short slot.
const PINNED_MIN: f32 = 300.0;
/// The height a form keeps when a lesson step works in it.
const FORM_USABLE: f32 = 180.0;
const PINNED_SHARE: f32 = 0.6;
/// The least a lesson card shrinks to when its text needs less than [`PINNED_MIN`].
const PINNED_FLOOR: f32 = 240.0;
/// The most of a slot the pinned pane reserves for its content.
const PINNED_WANT_SHARE: f32 = 0.75;

fn is_pinned(name: &str) -> bool {
    PINNED.contains(&name)
}

/// Without a pinned pane: the open panes that state a need (the Live card with its Reset
/// button and operate rows) keep what they need, and the others share what is left, so
/// a tall Controller card and a docked panel beside it cannot squeeze Live to a sliver.
fn need_rule(total: f32, items: &[(f32, bool, bool)], needs: &[f32]) -> Vec<(f32, bool)> {
    let mut out: Vec<(f32, bool)> = items.iter().map(|(h, f, _)| (*h, *f)).collect();
    let header = HEADER + 1.0;
    let need_of = |i: usize| needs.get(i).copied().unwrap_or(0.0);
    let open: Vec<usize> = (0..items.len()).filter(|i| !items[*i].1).collect();
    let stated: Vec<usize> = open.iter().copied().filter(|i| need_of(*i) > 0.0).collect();
    let plain: Vec<usize> = open
        .iter()
        .copied()
        .filter(|i| need_of(*i) <= 0.0)
        .collect();
    if stated.is_empty() || plain.is_empty() {
        return out;
    }
    let folded = items.iter().filter(|(_, f, _)| *f).count() as f32;
    let kept: f32 = stated
        .iter()
        .map(|i| need_of(*i).min(items[*i].0).max(PANE_MIN_HEIGHT))
        .sum();
    let left = total - folded * header - kept;
    let each = (left / plain.len() as f32).max(PANE_MIN_HEIGHT);
    for i in plain {
        out[i].0 = out[i].0.min(each);
    }
    // A pane that stated a need asks for no more than it (a popped-out panel asking for its whole
    // body would otherwise squeeze the Live card above it, which the stack then shrinks).
    for &i in &stated {
        out[i].0 = out[i].0.min(need_of(i).max(PANE_MIN_HEIGHT));
    }
    // The plain panes keep their minimum, so the stated ones may not fit by a few points: the later
    // stated panes (a popped-out panel, a form) give that up, never the first one (the Live card).
    let used: f32 = open.iter().map(|i| out[*i].0).sum::<f32>() + folded * header;
    let mut over = used - total;
    for &i in stated.iter().skip(1).rev() {
        if over <= 0.0 {
            break;
        }
        let give = (out[i].0 - PANE_MIN_HEIGHT).clamp(0.0, over);
        out[i].0 -= give;
        over -= give;
    }
    out
}

/// Applies the pinned-pane rule to the (asked height, folded, pinned) of a
/// side stack: the pinned open pane is guaranteed [`PINNED_MIN`]; the other
/// open panes are capped to what is left and, when even [`PANE_MIN_HEIGHT`]
/// each does not fit, fold from the top down (the person's own fold state is
/// untouched). Returns the (asked, folded) for [`stack_layout`] and which panes
/// were folded by the rule.
#[cfg(test)]
fn pin_rule(
    total: f32,
    items: &[(f32, bool, bool)],
    pin_want: f32,
    needs: &[f32],
) -> (Vec<(f32, bool)>, Vec<bool>) {
    pin_rule_keep(total, items, pin_want, needs, None, false, false, None)
}

/// The pane whose Close button lives in its docked header.
const LIVE_CLOSE_PANE: &str = "live_card";
const LIVE_CLOSE_WIDTH: f32 = 64.0;

fn live_close_id() -> egui::Id {
    egui::Id::new("live_card_header_close")
}

/// True once when the Close button in the Live card's docked header was clicked.
pub(super) fn take_live_close(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(live_close_id()))
        .unwrap_or(false)
}

/// What the pane a lesson step works in wants when it states no need (Defects: Faulty device, Repair).
const KEEP_PANE_WANT: f32 = 270.0;

/// [`pin_rule`] that spares the pane at index `keep` (the one just opened) when it folds panes.
#[allow(clippy::too_many_arguments)]
fn pin_rule_keep(
    total: f32,
    items: &[(f32, bool, bool)],
    pin_want: f32,
    needs: &[f32],
    keep: Option<usize>,
    focused: bool,
    card_first: bool,
    form: Option<usize>,
) -> (Vec<(f32, bool)>, Vec<bool>) {
    let plain = || items.iter().map(|(h, f, _)| (*h, *f)).collect::<Vec<_>>();
    let none = vec![false; items.len()];
    let Some(pin) = items.iter().position(|(_, f, p)| *p && !*f) else {
        return (need_rule(total, items, needs), none);
    };
    // A step that works in the Learn card itself (a question with answers to pick) gives the card
    // its full height first: the other panes need no more than their minimum for now.
    let card_step = (focused && keep == Some(pin)) || card_first;
    let header = HEADER + 1.0;
    // The pinned pane keeps its minimum, and what its content needs (up to three quarters
    // of the slot): a card with three answer options must not be cut at the bottom by the
    // pane beside it.
    let mut least = PINNED_MIN.min(total * PINNED_SHARE);
    // A card whose text is shorter than its minimum does not hold the blank rest back from the
    // panes beside it (Compare revisions showed five rows under a half-empty card, B7-94).
    if pin_want > 0.0 {
        least = least.min(pin_want.max(PINNED_FLOOR));
    }
    let folded_now = items.iter().filter(|(_, f, _)| *f).count() as f32;
    // The panes beside it need their content too (a Live card with its Why? answer, a PLC
    // program with its Run button): the card yields what it wanted above its minimum to
    // them, so their controls stay on screen instead of below the fold.
    let need_of = |i: usize| {
        let mut need = needs.get(i).copied().unwrap_or(0.0);
        // The pane the step works in needs no more than its controls for the step (Defects: the
        // Faulty device field and Repair); the rest of its content scrolls and the card keeps its
        // How lines in view.
        if focused && !card_first && keep == Some(i) {
            need = need.min(KEEP_PANE_WANT);
        }
        if need > 0.0 {
            need.min(items[i].0).max(PANE_MIN_HEIGHT)
        } else {
            0.0
        }
    };
    // Panes with no stated need still keep PANE_MIN_HEIGHT.
    let others_need: f32 = (0..items.len())
        .filter(|i| *i != pin && !items[*i].1)
        .map(|i| match need_of(i) {
            // The pane the learner just opened and works in keeps what it needs even when the
            // card comes first.
            n if n > 0.0 && card_first && form == Some(i) => n.min(FORM_NEED_CAP),
            n if n > 0.0 && !card_step => n,
            // A pane with no need of its own (a library list, the Inspector) folds to its header
            // when the card comes first and the step does not work in it.
            0.0 if card_first && form != Some(i) => header,
            // Beside the form the step works in, the other panes give way to their headers.
            _ if card_first && form.is_some() && form != Some(i) => header,
            // The pane the step works in (Defects) keeps room for its field and button.
            0.0 if focused && !card_first && keep == Some(i) => KEEP_PANE_WANT,
            _ => PANE_MIN_HEIGHT,
        })
        .sum();
    let room_for_card = total - folded_now * header - others_need;
    // A step that asks a question gives the card the whole slot the others leave (the explanation
    // after the answer must not be cut by the Inspector below it); otherwise it stops at 3/4.
    let want_share = if card_step { 1.0 } else { PINNED_WANT_SHARE };
    let floor = least.max(pin_want.min(total * want_share).min(room_for_card));
    let mut out = plain();
    let mut auto = none;
    let mut open: Vec<usize> = (0..items.len())
        .filter(|i| *i != pin && !items[*i].1)
        .collect();
    let mut budget = total - floor - folded_now * header;
    let least_of = |i: usize| match need_of(i) {
        n if n > 0.0 => n,
        _ => PANE_MIN_HEIGHT,
    };
    // Fold from the top down, but a pane that states a need (Live) outlasts the ones that
    // only share (Inspector, Defects).
    while !open.is_empty() {
        let wanted_sum: f32 = open.iter().map(|i| least_of(*i)).sum();
        let spare = |i: &usize| Some(*i) != keep;
        // Beside the form the step works in, the other panes fold to their headers while the
        // card still wants more than it has.
        let at = if card_first
            && form.is_some()
            && pin_want.min(total * want_share) > floor + 1.0
            && open.iter().any(|i| Some(*i) != form && spare(i))
        {
            open.iter()
                .position(|i| Some(*i) != form && spare(i))
                .unwrap_or(0)
        } else if focused
            && !card_first
            && keep.is_some_and(|k| k != pin)
            && (pin_want.min(total * want_share) > floor + 1.0
                || keep.is_some_and(|k| {
                    // ... or the pane the step works in (Defects: Faulty device, Repair) would
                    // get less than it needs while the others keep more than their headers.
                    open.contains(&k)
                        && need_of(k).max(KEEP_PANE_WANT)
                            > budget - (open.len() as f32 - 1.0) * PANE_MIN_HEIGHT
                }))
            && open.iter().any(&spare)
        {
            // The step works in one other pane (Live) and the card is still cut: the panes the
            // step does not work in (Defects, the Inspector) give way to their headers, so the
            // card is whole when the two of them fit (Prove the repair, "Your first fault").
            open.iter().position(spare).unwrap_or(0)
        } else if !focused
            && keep.is_some_and(|k| {
                k != pin
                    && open.contains(&k)
                    && need_of(k) > budget - (open.len() as f32 - 1.0) * PANE_MIN_HEIGHT
            })
            && open.iter().any(&spare)
        {
            // A card the learner just opened by command gets what it needs: the other panes
            // (Defects, the Inspector) fold to their headers, a click opens them again.
            open.iter().position(spare).unwrap_or(0)
        } else if wanted_sum <= budget {
            break;
        } else if let Some(at) = open.iter().position(|i| need_of(*i) == 0.0 && spare(i)) {
            at
        } else if open.len() as f32 * PANE_MIN_HEIGHT > budget {
            open.iter().position(spare).unwrap_or(0)
        } else {
            break;
        };
        let i = open.remove(at);
        out[i].1 = true;
        auto[i] = true;
        budget -= header;
    }
    // Panes that state a need get it first (never taking the minimum of the others); the rest
    // split what is left.
    let mut left = budget;
    let mut rest: Vec<usize> = Vec::new();
    // Panes that state a need share what is left in proportion to it when it is not enough for
    // all (a Live card and a PLC program under a lesson card): none of them gets squeezed to
    // its minimum while another keeps all it asked for. A pane that was just opened is spared
    // when panes fold (above) but takes no more than its share.
    let needy: Vec<usize> = open.iter().copied().filter(|i| need_of(*i) > 0.0).collect();
    rest.extend(open.iter().copied().filter(|i| need_of(*i) == 0.0));
    let mut avail = (left - rest.len() as f32 * PANE_MIN_HEIGHT).max(0.0);
    // The pane the lesson step works in is served first and in full; the others share the rest.
    let mut needy = needy;
    if let Some(f) = keep.filter(|k| (focused || form == Some(*k)) && needy.contains(k)) {
        let others_min = (needy.len() - 1) as f32 * PANE_MIN_HEIGHT;
        let got = need_of(f).min(avail - others_min).max(PANE_MIN_HEIGHT);
        out[f].0 = out[f].0.min(got);
        left -= got;
        avail = (avail - got).max(0.0);
        needy.retain(|i| *i != f);
    }
    if focused {
        // A lesson runs: the panes the step does not work in share what is left in proportion.
        let sum: f32 = needy.iter().map(|i| need_of(*i)).sum();
        let scale = if sum > avail && sum > 0.0 {
            avail / sum
        } else {
            1.0
        };
        for i in &needy {
            let got = (need_of(*i) * scale).max(PANE_MIN_HEIGHT);
            out[*i].0 = out[*i].0.min(got);
            left -= got;
        }
    } else {
        // No lesson: in stack order, each pane gets its need before the next one.
        for (k, i) in needy.iter().enumerate() {
            let after = (needy.len() - k - 1) as f32 * PANE_MIN_HEIGHT;
            let got = need_of(*i).min(left - after).max(PANE_MIN_HEIGHT);
            out[*i].0 = out[*i].0.min(got);
            left -= got;
        }
    }
    if !rest.is_empty() {
        let each = (left / rest.len() as f32).max(PANE_MIN_HEIGHT);
        for i in rest {
            out[i].0 = out[i].0.min(each);
        }
    }
    // Room the card has no content for goes to the docked forms beside it (Preferences,
    // Project settings), which otherwise stop at their need and scroll in a strip while the
    // card under its text stands empty.
    if pin_want > 0.0 {
        let taken: f32 = (0..items.len())
            .filter(|i| *i != pin)
            .map(|i| if out[i].1 { header } else { out[i].0 })
            .sum();
        let mut spare = total - taken - pin_want.max(floor);
        for &i in &open {
            if spare <= 0.0 {
                break;
            }
            let more = (items[i].0 - out[i].0).min(spare);
            // The pane the learner just opened (a card asked for by command) takes it too.
            if (need_of(i) > 0.0 || keep == Some(i)) && more > 0.0 {
                out[i].0 += more;
                spare -= more;
            }
        }
        // What is still spare goes to any open pane that asked for more (a list, the Inspector),
        // instead of standing empty under the card.
        for &i in &open {
            if spare <= 0.0 {
                break;
            }
            let more = (items[i].0 - out[i].0).min(spare);
            if more > 0.0 {
                out[i].0 += more;
                spare -= more;
            }
        }
    }
    // The card asks for what the others leave of the slot (not the whole slot), so
    // `share` hands the others the heights set above untouched.
    let others: f32 = (0..items.len())
        .filter(|i| *i != pin)
        .map(|i| if out[i].1 { header } else { out[i].0 })
        .sum();
    let rest = total - others - 0.01;
    out[pin].0 = if rest + 1.0 >= floor {
        rest
    } else {
        PANE_MAX_HEIGHT
    };
    (out, auto)
}

/// Like [`split`], with folded panes taking only their header: the others
/// share what is left in proportion to their weights.
fn split_folded(rect: egui::Rect, slot: Slot, w: &[f32], folded: &[bool], at: usize) -> egui::Rect {
    if !folded.iter().any(|f| *f) {
        return split(rect, slot, w, at);
    }
    let total = match slot {
        Slot::Bottom => rect.width(),
        _ => rect.height(),
    };
    let fixed = match slot {
        Slot::Bottom => FOLDED_WIDTH,
        _ => HEADER + 1.0,
    };
    let n_folded = folded.iter().filter(|f| **f).count() as f32;
    let free = (total - fixed * n_folded).max(0.0);
    let live: f32 = w
        .iter()
        .zip(folded)
        .filter(|(_, f)| !**f)
        .map(|(w, _)| *w)
        .sum();
    let size_of = |i: usize| {
        if folded[i] {
            fixed
        } else if live > 0.0 {
            free * w[i] / live
        } else {
            0.0
        }
    };
    let before: f32 = (0..at).map(size_of).sum();
    let part = size_of(at);
    match slot {
        Slot::Bottom => egui::Rect::from_min_size(
            egui::pos2(rect.left() + before, rect.top()),
            egui::vec2(part, rect.height()),
        ),
        _ => egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + before),
            egui::vec2(rect.width(), part),
        ),
    }
}

/// The divider between pane `at` and the next one: dragged, it moves the
/// share of one pane to the other (each keeps a minimum); a double click gives
/// both equal shares again. `sub` is the pane `at`, `slot_area` the whole slot.
fn divider(
    ui: &mut egui::Ui,
    id: egui::Id,
    slot: Slot,
    slot_area: egui::Rect,
    sub: egui::Rect,
    at: usize,
    w: &[f32],
) {
    let ctx = ui.ctx().clone();
    let (grip, length, min, icon) = match slot {
        Slot::Bottom => (
            egui::Rect::from_x_y_ranges(sub.right() - DIVIDER..=sub.right(), sub.y_range()),
            slot_area.width(),
            PANE_MIN_WIDTH,
            egui::CursorIcon::ResizeHorizontal,
        ),
        Slot::Left | Slot::Right => (
            egui::Rect::from_x_y_ranges(sub.x_range(), sub.bottom() - DIVIDER..=sub.bottom()),
            slot_area.height(),
            PANE_MIN_HEIGHT,
            egui::CursorIcon::ResizeVertical,
        ),
    };
    let response = ui.interact(
        grip,
        id.with(("divider", at)),
        egui::Sense::click_and_drag(),
    );
    if response.hovered() || response.dragged() {
        ctx.set_cursor_icon(icon);
        let pal = crate::theme::ui_palette();
        ui.painter().rect_filled(grip, 0.0, pal.accent);
    }
    let mut w = w.to_vec();
    if response.double_clicked() {
        let pair = w[at] + w[at + 1];
        w[at] = pair / 2.0;
        w[at + 1] = pair / 2.0;
        set_weights(&ctx, slot, w);
    } else if response.dragged() {
        let delta = match slot {
            Slot::Bottom => response.drag_delta().x,
            _ => response.drag_delta().y,
        } / length.max(1.0);
        let pair = w[at] + w[at + 1];
        let floor = (min / length.max(1.0)).min(pair / 2.0);
        w[at] = (w[at] + delta).clamp(floor, pair - floor);
        w[at + 1] = pair - w[at];
        set_weights(&ctx, slot, w);
    }
}

/// The bottom edge of an unfolded pane of a side slot: dragged, it gives the
/// pane more or less height, whatever the layout rules would give it (the panes below give way
/// or leave empty space); a double click gives the rules their say again.
fn resize_handle(
    ui: &mut egui::Ui,
    id: egui::Id,
    ctx: &egui::Context,
    name: &str,
    sub: egui::Rect,
) {
    let grip = egui::Rect::from_x_y_ranges(sub.x_range(), sub.bottom() - DIVIDER..=sub.bottom());
    let response = ui.interact(grip, id.with("resize"), egui::Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
        ui.painter()
            .rect_filled(grip, 0.0, crate::theme::ui_palette().accent);
    }
    let start = egui::Id::new(("dock_hand_start", name));
    if response.double_clicked() {
        set_by_hand(ctx, name, None);
        set_pane_height(ctx, name, None);
    } else if response.drag_started()
        && let Some(pos) = ui.input(|i| i.pointer.press_origin())
    {
        // The height and the pointer at the start: the edge then follows the distance moved
        // from there, so the stack's scroll (which moves a pane's top as it shrinks) and egui's
        // held-back first points of a drag cannot make it run away.
        ctx.data_mut(|d| d.insert_temp(start, (sub.height(), pos.y)));
    } else if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && let Some((height, y)) = ctx.data(|d| d.get_temp::<(f32, f32)>(start))
    {
        set_by_hand(ctx, name, Some(height + pos.y - y));
    }
}

/// The slots that have a panel in them: each is a side or bottom panel of the
/// window, resizable by its edge (a double click on the edge resets it).
/// Call it once per frame, after the other side panels and drawers and
/// before the canvas, so the canvas is what is left.
#[cfg(test)]
pub(super) fn spacers(ui: &mut egui::Ui) {
    spacers_of(ui, None);
}

/// The side slots, shown before the bottom drawer so they keep the whole height beside it: a
/// Learn card docked right is not cut to the strip above an open Terminals or Cables drawer.
pub(super) fn spacers_sides(ui: &mut egui::Ui) {
    spacers_of(ui, Some(true));
}

/// The bottom slot, after the drawer (the side slots came first, see [`spacers_sides`]).
pub(super) fn spacers_bottom(ui: &mut egui::Ui) {
    spacers_of(ui, Some(false));
}

fn spacers_of(ui: &mut egui::Ui, sides_only: Option<bool>) {
    let ctx = ui.ctx().clone();
    let pal = crate::theme::ui_palette();
    for slot in Slot::ALL {
        if sides_only.is_some_and(|sides| sides != (slot != Slot::Bottom)) {
            continue;
        }
        // This pass's registrations are the next pass's "before".
        let now: Vec<String> = ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<String>>(shown_id(slot, false))
                .split_off(0)
        });
        ctx.data_mut(|d| d.insert_temp(shown_id(slot, true), now));
        if shown_before(&ctx, slot).is_empty() {
            ctx.data_mut(|d| d.remove::<egui::Rect>(rect_id(slot)));
            continue;
        }
        let screen = ctx.content_rect();
        // What the other side panels left, less a canvas worth working on: a
        // docked form next to the inspector must not squeeze the canvas to
        // a thumbnail.
        let side_max = SIDE_MAX
            .min(screen.width() * 0.5)
            .min(ui.available_width() - min_canvas(screen.width()))
            .max(SIDE_MIN);
        // The pane that widened the strip is gone: the strip goes back to the width it had.
        if slot != Slot::Bottom
            && let Some((by, before)) =
                ctx.data(|d| d.get_temp::<(String, f32)>(widened_by_id(slot)))
        {
            let sized = ctx.data(|d| d.get_temp::<bool>(sized_id(slot)).unwrap_or(false));
            let drawn = ctx.data(|d| {
                d.get_temp::<Vec<String>>(shown_id(slot, true))
                    .unwrap_or_default()
            });
            if sized {
                ctx.data_mut(|d| d.remove_temp::<(String, f32)>(widened_by_id(slot)));
            } else if !drawn.contains(&by) {
                // Another pane still in the strip is wider than the strip was (Calculations with its
                // tabs and table): it keeps the width, and the strip narrows when that pane goes.
                let still = drawn.iter().find(|n| {
                    wanted(&ctx, n).is_some_and(|w| w.x + 12.0 > before + 2.0 && !is_pinned(n))
                });
                if let Some(n) = still {
                    let n = n.clone();
                    ctx.data_mut(|d| d.insert_temp(widened_by_id(slot), (n, before)));
                } else {
                    ctx.data_mut(|d| {
                        d.remove_temp::<(String, f32)>(widened_by_id(slot));
                        d.insert_temp(widen_id(slot), before);
                    });
                }
            }
        }
        if let Some(asked) = ctx.data_mut(|d| d.remove_temp::<f32>(widen_id(slot)))
            && slot != Slot::Bottom
        {
            let asked = asked.min(side_max);
            let id = egui::Id::new(slot.name());
            if let Some(mut state) = egui::containers::panel::PanelState::load(&ctx, id) {
                let r = &mut state.outer_rect;
                if slot == Slot::Right {
                    r.min.x = r.max.x - asked;
                } else {
                    r.max.x = r.min.x + asked;
                }
                ctx.data_mut(|d| d.insert_persisted(id, state));
            }
        }
        if let Some(asked) = ctx.data_mut(|d| d.remove_temp::<f32>(edge_id(slot))) {
            let asked = if slot == Slot::Bottom {
                asked.clamp(BOTTOM_MIN, (screen.height() * 0.5).max(BOTTOM_MIN))
            } else {
                asked.clamp(SIDE_MIN, side_max)
            };
            let id = egui::Id::new(slot.name());
            if let Some(mut state) = egui::containers::panel::PanelState::load(&ctx, id) {
                let r = &mut state.outer_rect;
                match slot {
                    Slot::Right => r.min.x = r.max.x - asked,
                    Slot::Left => r.max.x = r.min.x + asked,
                    Slot::Bottom => r.min.y = r.max.y - asked,
                }
                ctx.data_mut(|d| d.insert_persisted(id, state));
            }
        }
        let panel = match slot {
            Slot::Left => egui::Panel::left(slot.name())
                .default_size(SIDE_DEFAULT.min(side_max))
                .size_range(SIDE_MIN..=side_max),
            Slot::Right => egui::Panel::right(slot.name())
                .default_size(SIDE_DEFAULT.min(side_max))
                .size_range(SIDE_MIN..=side_max),
            // In a short window the bottom pane opens lower, so the 3D view
            // and its panels above keep enough height to reach their buttons.
            Slot::Bottom => egui::Panel::bottom(slot.name())
                .default_size((screen.height() * 0.19).clamp(BOTTOM_MIN, BOTTOM_DEFAULT))
                .size_range(BOTTOM_MIN..=(screen.height() * 0.5).max(BOTTOM_MIN)),
        };
        let shown = panel
            .resizable(true)
            .frame(egui::Frame::NONE.fill(pal.panel))
            .show(ui, |ui| ui.set_min_size(ui.available_size()));
        let rect = shown.response.rect;
        ctx.data_mut(|d| d.insert_temp(rect_id(slot), rect));
    }
}

/// The canvas width the side slots leave at least (points).
const MIN_CANVAS: f32 = 560.0;

/// The canvas width a window of `screen_width` points leaves at least: in a small window (1366 x
/// 768 at 200 % interface size is 683 points) 560 would squeeze a docked pane down to its minimum,
/// cutting its title and values, so the canvas gives up to a share of the width instead.
fn min_canvas(screen_width: f32) -> f32 {
    MIN_CANVAS.min(screen_width * 0.45)
}

/// What a header button asked for.
enum Ask {
    Float,
    Move(Slot),
}

/// How a docked pane behaves: a close button, what its float button says, and
/// whether the pane scrolls its body or the content brings its own scrolling.
#[derive(Clone, Copy)]
pub(super) struct PaneOptions {
    pub closable: bool,
    pub float_tip: &'static str,
    pub scrolls: bool,
}

/// A docked panel: a pane of its slot with a header and a body that scrolls
/// (`scrolls`) or brings its own scrolling. `float_tip` names what the float
/// button does for this pane.
/// `None` for the one frame before the slot exists.
pub(super) fn show_docked<R>(
    ctx: &egui::Context,
    id: egui::Id,
    name: &str,
    title: &str,
    slot: Slot,
    opts: PaneOptions,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<egui::InnerResponse<Option<R>>> {
    register(ctx, slot, name);
    let Some(slot_area) = slot_rect(ctx, slot) else {
        // The slot appears with the next pass.
        ctx.request_repaint();
        return None;
    };
    let (at, order) = pane(ctx, slot, name);
    let of = order.len().max(1);
    let w = weights(ctx, slot, of);
    let folded: Vec<bool> = if order.is_empty() {
        vec![false]
    } else {
        order.iter().map(|n| is_folded(ctx, n)).collect()
    };
    let mut is_fold = folded.get(at).copied().unwrap_or(false);
    let mut auto_folded = false;
    let mut overflow = 0.0;
    let sub = if slot == Slot::Bottom {
        split_folded(slot_area, slot, &w, &folded, at)
    } else {
        // A side slot is a stack from the top: stable order, folded panes
        // are their header in place, an unfolded one grows downward.
        let raw: Vec<(f32, bool, bool)> = if order.is_empty() {
            vec![(pane_height(ctx, name), false, is_pinned(name))]
        } else {
            order
                .iter()
                .zip(&folded)
                .map(|(n, f)| (pane_height(ctx, n), *f, is_pinned(n)))
                .collect()
        };
        let pin_want = order
            .iter()
            .find(|n| is_pinned(n))
            .and_then(|n| wanted(ctx, n))
            .map_or(0.0, |w| w.y + FORM_CHROME);
        let needs: Vec<f32> = if order.is_empty() {
            vec![0.0]
        } else {
            order.iter().map(|n| stated_need(ctx, n)).collect()
        };
        let focus = lesson_focus(ctx).and_then(|f| {
            order
                .iter()
                .position(|n| *n == f || (f == "heat_panel" && n.ends_with("_heat_panel")))
        });
        let by_hand = hand_opened(ctx)
            .and_then(|h| order.iter().position(|n| *n == h))
            .filter(|k| !raw[*k].1);
        let keep = by_hand.or(focus).or_else(|| {
            last_opened(ctx)
                .and_then(|l| order.iter().position(|n| *n == l))
                .filter(|_| !order.is_empty())
        });
        let (mut raw, mut needs) = (raw, needs);
        // Three docked forms with no lesson card (Inspector, Macros, Edit macro parameters): the one
        // just opened stops at THREE_NEWEST so the form above it keeps THREE_FORM for its list
        // rows (macro.edit: the Macros list showed two rows and a half).
        if !order.iter().any(|n| is_pinned(n))
            && folded
                .iter()
                .zip(order.iter())
                .filter(|(f, _)| !**f)
                .count()
                >= 3
        {
            for (k, n) in order.iter().enumerate() {
                if !is_form(n) || folded.get(k).copied().unwrap_or(false) {
                    continue;
                }
                if keep == Some(k) {
                    needs[k] = needs[k].min(THREE_NEWEST);
                } else if needs[k] > 0.0 {
                    needs[k] = needs[k].max(THREE_FORM);
                }
            }
        }
        // The Live card scrolls its operate rows inside, so what it measures is what it was given.
        // With no lesson card pinned it asks for room for its Reset row and an operate row, beside
        // the Inspector and the Defects card (sim.defects).
        if !order.iter().any(|n| is_pinned(n))
            && let Some(live) = order.iter().position(|n| n == LIVE_CLOSE_PANE)
            && needs[live] > 0.0
        {
            needs[live] = needs[live].max(LIVE_NEED_MIN);
        }
        if order.iter().any(|n| is_pinned(n)) {
            for (k, n) in order.iter().enumerate() {
                if (is_form(n) && keep == Some(k)) || by_hand == Some(k) || asked_room(ctx, n) {
                    raw[k].0 = raw[k].0.max(OPENED_NEED);
                    needs[k] = needs[k].max(OPENED_NEED);
                } else if keep == Some(k) && !is_pinned(n) && !is_form(n) {
                    // A card the learner just opened by command (Protective devices) is asked
                    // for its content height, so it is not left a strip with its buttons cut.
                    if let Some(w) = wanted(ctx, n) {
                        let own = (w.y + FORM_CHROME).min(OPENED_NEED);
                        raw[k].0 = raw[k].0.max(own);
                        needs[k] = needs[k].max(own);
                    }
                }
            }
        } else if let Some(k) = order.iter().position(|n| n == WIZARD_PANE)
            && keep == Some(k)
        {
            // No lesson card: a kit wizard just opened still gets the room it asks for.
            raw[k].0 = raw[k].0.max(OPENED_NEED);
            needs[k] = needs[k].max(OPENED_NEED);
        }
        // A Defects card the learner just opened got what the Live card left over, about four
        // rows (walk rows B5-99, AL-11): Live yields down to the pane minimum. The lesson card
        // keeps what it had.
        if lesson_focus(ctx).is_none_or(|f| f == "lesson_card")
            && last_opened(ctx).as_deref() == Some("defects_card")
            && order.iter().any(|n| n == "defects_card")
            && let Some(live) = order.iter().position(|n| n == "live_card")
        {
            // With no lesson card pinned, Live keeps room for its Reset row (sim.defects).
            let floor = if order.iter().any(|n| is_pinned(n)) {
                PANE_MIN_HEIGHT
            } else {
                LIVE_NEED_MIN
            };
            needs[live] = needs[live].min(floor);
        }
        let (items, auto) = pin_rule_keep(
            slot_area.height(),
            &raw,
            pin_want,
            &needs,
            keep,
            focus.is_some(),
            // A step that works in no other pane (reading, a question, a click in the drawing)
            // gets the whole card before the Live card gets content that can scroll.
            // The pane the step points at is not open yet (Repair says "open the Defects
            // card"): the card is the pane to read now, so it gets the room too.
            focus.is_none() || lesson_focus(ctx).is_none_or(|f| f == "lesson_card"),
            by_hand.or_else(|| keep.filter(|k| order.get(*k).is_some_and(|n| is_form(n)))),
        );
        // A pane the person sized by hand is not folded by the rules of a short window: they
        // made it that tall, and it is what they asked to see. The rules still lay the stack out
        // with it folded (the Learn card keeps its room); its height comes after them.
        let mut auto = auto;
        let mut by_hand_open = vec![false; items.len()];
        // A pane opened by the person marks the hand-sized panes above it (see `yielded_id`).
        let opened = last_opened(ctx);
        let count = ctx
            .data(|d| d.get_temp::<u32>(opened_count_id()))
            .unwrap_or(0);
        if count
            != ctx
                .data(|d| d.get_temp::<u32>(yield_seen_id()))
                .unwrap_or(0)
        {
            ctx.data_mut(|d| d.insert_temp(yield_seen_id(), count));
            let at_open = opened
                .as_ref()
                .and_then(|l| order.iter().position(|n| n == l));
            if let Some(l) = at_open.filter(|l| {
                ctx.cumulative_frame_nr() > 30 && hand_height(ctx, &order[*l]).is_none()
            }) {
                for n in order.iter().take(l) {
                    if hand_height(ctx, n).is_some() {
                        set_yielded(ctx, n, true);
                    }
                }
            }
        }
        let hand_of = |_: usize, n: &str| hand_height(ctx, n).filter(|_| !yielded(ctx, n));
        for (i, n) in order.iter().enumerate() {
            if hand_of(i, n).is_some() && !folded.get(i).copied().unwrap_or(false) {
                by_hand_open[i] = true;
                if let Some(a) = auto.get_mut(i) {
                    *a = false;
                }
            }
        }
        if auto.get(at).copied().unwrap_or(false) {
            is_fold = true;
            auto_folded = true;
        }
        let (mut rects, mut over) = stack_layout(slot_area.height(), &items);
        let hand: Vec<Option<f32>> = if order.is_empty() {
            vec![None]
        } else {
            order
                .iter()
                .enumerate()
                .map(|(i, n)| hand_of(i, n))
                .collect()
        };
        if hand.iter().any(Option::is_some) {
            let shut: Vec<bool> = items
                .iter()
                .enumerate()
                .map(|(i, (_, f))| *f && !by_hand_open[i])
                .collect();
            over = apply_hand(&mut rects, &shut, &hand, slot_area.height());
        }
        overflow = over;
        let scroll = stack_scroll(ctx, slot).clamp(0.0, over);
        let (top, height) = rects.get(at).copied().unwrap_or((0.0, slot_area.height()));
        egui::Rect::from_min_size(
            egui::pos2(slot_area.left(), slot_area.top() + top - scroll),
            egui::vec2(slot_area.width(), height),
        )
    };
    let clip = sub.intersect(slot_area);
    let pal = crate::theme::ui_palette();
    let PaneOptions {
        closable,
        float_tip,
        scrolls,
    } = opts;
    let mut ask = None;
    let mut closed = false;
    let mut fold_clicked = false;
    let add = |ui: &mut egui::Ui| super::window_help::scope(ctx, name, || add(ui));
    let mut out = egui::Area::new(id.with("docked"))
        .order(egui::Order::Background)
        .fixed_pos(sub.min)
        .constrain(false)
        // The area covers the slot's edge; a click sense there would beat the slot's resize
        // handle underneath it for every drag, so the area only hovers.
        .sense(egui::Sense::hover())
        .show(ctx, |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(sub), |ui| {
                ui.set_clip_rect(clip);
                ui.painter().rect_filled(sub, 0.0, pal.panel);
                let header = egui::Rect::from_min_size(sub.min, egui::vec2(sub.width(), HEADER));
                ui.painter().rect_filled(header, 0.0, pal.raised);
                ui.painter().hline(
                    sub.x_range(),
                    header.bottom(),
                    egui::Stroke::new(1.0, pal.border_subtle),
                );
                ui.painter().vline(
                    if slot == Slot::Right {
                        sub.left()
                    } else {
                        sub.right()
                    },
                    sub.y_range(),
                    egui::Stroke::new(1.0, pal.border_subtle),
                );
                let fold_rect = egui::Rect::from_center_size(
                    header.left_center() + egui::vec2(4.0 + BUTTON / 2.0, 0.0),
                    egui::vec2(BUTTON, BUTTON),
                );
                let fold = ui
                    .put(
                        fold_rect,
                        egui::Button::new(if is_fold {
                            novo_theme::icons::CARET_RIGHT
                        } else {
                            novo_theme::icons::CARET_DOWN
                        })
                        .frame(false),
                    )
                    .on_hover_text(if is_fold { "Unfold" } else { "Fold up" });
                let fold = fold.named(if is_fold { "Unfold" } else { "Fold up" });
                fold_clicked = fold.clicked();
                let help = super::window_help::text(ctx, name);
                let title_x = if let Some(help) = &help {
                    super::window_help::header_button(
                        ui,
                        egui::Rect::from_center_size(
                            header.left_center() + egui::vec2(4.0 + BUTTON * 1.5, 0.0),
                            egui::vec2(BUTTON, BUTTON),
                        ),
                        help,
                    );
                    8.0 + BUTTON * 2.0
                } else {
                    8.0 + BUTTON
                };
                // The buttons on the right (the other slots, float and close) keep their room;
                // a longer title is cut with an ellipsis instead of running over them.
                let title_room = (header.width()
                    - title_x
                    - BUTTON * 5.0
                    - 12.0
                    - if name == LIVE_CLOSE_PANE {
                        LIVE_CLOSE_WIDTH
                    } else {
                        0.0
                    })
                .max(40.0);
                let title_font = egui::FontId::proportional(13.0);
                let shown = fit_title(ui, title, &title_font, title_room);
                // A label, not painted text: the title is in the widget tree (screen
                // readers, QA `expect`), as it is on a floating panel.
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_size(
                            header.min + egui::vec2(title_x, 0.0),
                            egui::vec2(title_room, HEADER),
                        ))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        // A click on the title folds or unfolds the pane like the
                        // arrow at its left (people click the name).
                        let title = ui.add(
                            egui::Label::new(
                                egui::RichText::new(shown)
                                    .font(title_font)
                                    .color(pal.text_strong),
                            )
                            .selectable(false)
                            .sense(egui::Sense::click()),
                        );
                        fold_clicked |= title.clicked();
                    },
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(header.shrink2(egui::vec2(4.0, 3.0)))
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    |ui| {
                        if closable
                            && ui
                                .add(
                                    egui::Button::new(novo_theme::icons::X)
                                        .frame(false)
                                        .min_size(egui::vec2(BUTTON, BUTTON)),
                                )
                                .on_hover_text("Close")
                                .named("Close pane")
                                .clicked()
                        {
                            closed = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(novo_theme::icons::CORNERS_OUT)
                                    .frame(false)
                                    .min_size(egui::vec2(BUTTON, BUTTON)),
                            )
                            .on_hover_text(float_tip)
                            .named(float_tip)
                            .clicked()
                        {
                            ask = Some(Ask::Float);
                        }
                        for to in Slot::ALL.into_iter().rev().filter(|s| *s != slot) {
                            if ui
                                .add(
                                    egui::Button::new(to.icon())
                                        .frame(false)
                                        .min_size(egui::vec2(BUTTON, BUTTON)),
                                )
                                .on_hover_text(to.tip())
                                .named(to.tip())
                                .clicked()
                            {
                                ask = Some(Ask::Move(to));
                            }
                        }
                        // The Live card's Close sits in its header, not on a row of its own: that
                        // row cost a short stack the room for the card's last rows.
                        if name == LIVE_CLOSE_PANE
                            && ui
                                .add(egui::Button::new("× Close").frame(false))
                                .on_hover_text("Close the live view")
                                .clicked()
                        {
                            ctx.data_mut(|d| d.insert_temp(live_close_id(), true));
                        }
                    },
                );
                let body = egui::Rect::from_min_max(
                    egui::pos2(sub.left(), header.bottom() + 1.0),
                    sub.max,
                )
                .shrink(6.0);
                // `scrolls`: the pane scrolls its body; otherwise the content
                // brings its own scrolling (the Pages list and its header).
                let mut used = None;
                let inner = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                        if is_fold {
                            // Folded: only the header shows; the body is
                            // not built (a hidden window costs nothing).
                            None
                        } else if scrolls {
                            // The scroll area hands its content unlimited width, so
                            // rows never wrapped and long text ran off the edge:
                            // the content gets the pane's width, and only a widget
                            // of a fixed, larger width still scrolls sideways.
                            let wrap_at = (body.width() - 12.0).max(120.0);
                            // A solid bar (not the floating one that shows on hover) is there only while the content
                            // overflows, and says so without the pointer over it.
                            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                            let mut area = egui::ScrollArea::both().auto_shrink([false, false]);
                            if ctx
                                .data_mut(|d| d.remove_temp::<()>(to_top_id(name)))
                                .is_some()
                            {
                                area = area.vertical_scroll_offset(0.0);
                            }
                            let out = area.show(ui, |ui| {
                                ui.set_max_width(wrap_at);
                                add(ui)
                            });
                            // The solid bar beside a scrolling body takes its width from the content:
                            // a pane that asks for room for content this wide must ask for the bar too,
                            // or the content overshoots by the bar and scrolls sideways for nothing.
                            let bar = if out.content_size.y > out.inner_rect.height() + 0.5 {
                                ui.spacing().scroll.allocated_width()
                            } else {
                                0.0
                            };
                            used = Some(egui::vec2(out.content_size.x + bar, out.content_size.y));
                            Some(out.inner)
                        } else {
                            ui.set_clip_rect(body);
                            let r = add(ui);
                            used = Some(ui.min_rect().size());
                            Some(r)
                        }
                    })
                    .inner;
                if let Some(used) = used {
                    ctx.data_mut(|d| d.insert_temp(scrolls_id(name), scrolls));
                    remember_want(ctx, name, slot, used, slot_area.width());
                }
                if slot == Slot::Bottom {
                    if at + 1 < of && !is_fold && !folded.get(at + 1).copied().unwrap_or(false) {
                        divider(ui, id, slot, slot_area, sub, at, &w);
                    }
                } else if !is_fold {
                    resize_handle(ui, id, ctx, name, sub);
                }
                edge_grip(ui, id, slot, sub, slot_area);
                // The wheel over a header scrolls a stack taller than its slot.
                if overflow > 0.0 && ui.rect_contains_pointer(header.intersect(slot_area)) {
                    let dy = ctx.input(|i| i.smooth_scroll_delta.y);
                    if dy != 0.0 {
                        let now = stack_scroll(ctx, slot);
                        ctx.data_mut(|d| {
                            d.insert_temp(scroll_id(slot), (now - dy).clamp(0.0, overflow));
                        });
                    }
                }
                inner
            })
            .inner
        });
    if fold_clicked {
        if is_fold {
            ctx.data_mut(|d| d.insert_temp(hand_opened_id(), name.to_owned()));
            set_yielded(ctx, name, false);
        }
        if auto_folded {
            // Folded by the pinned-pane rule: open this one and fold the other
            // unpinned panes of the stack, so it has the room it asked for.
            for other in pane(ctx, slot, name).1.iter().filter(|n| *n != name) {
                if !is_pinned(other) {
                    set_folded(ctx, other, true);
                }
            }
            set_folded(ctx, name, false);
        } else {
            set_folded(ctx, name, !is_fold);
        }
    }
    match ask {
        Some(Ask::Float) => set(ctx, name, None),
        Some(Ask::Move(to)) => set(ctx, name, Some(to)),
        None => {}
    }
    if closed {
        ctx.data_mut(|d| d.insert_temp(id.with("closed"), true));
    }
    // The pane fills its share of the slot whatever its content used.
    ctx.data_mut(|d| d.insert_temp(pane_rect_id(name), sub));
    out.response.rect = sub;
    Some(egui::InnerResponse::new(out.inner, out.response))
}

/// `text` cut in the middle with an ellipsis until it is at most `room` points wide.
fn fit_title(ui: &egui::Ui, text: &str, font: &egui::FontId, room: f32) -> String {
    let width = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    if width(text) <= room {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let tail_len = chars.len().min(8);
    let tail: String = chars[chars.len() - tail_len..].iter().collect();
    for head_len in (1..chars.len() - tail_len).rev() {
        let head: String = chars[..head_len].iter().collect();
        let cut = format!("{head}\u{2026}{tail}");
        if width(&cut) <= room {
            return cut;
        }
    }
    format!("\u{2026}{tail}")
}

/// The dock buttons in the title bar of a floating panel: painted on the
/// window's own layer and hit-tested by hand, since egui's title bar has no
/// room for more buttons of ours. Returns the slot that was clicked.
pub(super) fn title_buttons(
    ctx: &egui::Context,
    id: egui::Id,
    name: &str,
    order: egui::Order,
) -> Option<Slot> {
    let title = ctx.read_response(id.with("__title_click"))?;
    // A folded window is only as wide as its title: the buttons would lie over the words.
    // Unfolding (the arrow) brings them back.
    let folded = egui::collapsing_header::CollapsingState::load(ctx, id.with("collapsing"))
        .is_some_and(|state| !state.is_open());
    if folded {
        return None;
    }
    let layer = egui::LayerId::new(order, id);
    let pal = crate::theme::ui_palette();
    let painter = ctx.layer_painter(layer);
    let right = title.rect.right() - 4.0;
    let mut chosen = None;
    if let Some(help) = super::window_help::text(ctx, name) {
        let rect = egui::Rect::from_center_size(
            egui::pos2(right - BUTTON / 2.0 - 2.0 * BUTTON, title.rect.center().y),
            egui::vec2(BUTTON, BUTTON),
        );
        super::window_help::title_button(ctx, layer, name, rect, &help);
    }
    for (k, slot) in [Slot::Right, Slot::Left].into_iter().enumerate() {
        let rect = egui::Rect::from_center_size(
            egui::pos2(
                right - BUTTON / 2.0 - k as f32 * BUTTON,
                title.rect.center().y,
            ),
            egui::vec2(BUTTON, BUTTON),
        );
        // A real widget on the window's layer (not hand hit-testing), so it
        // has an accessible name the QA harness and screen readers can use.
        let ui = egui::Ui::new(
            ctx.clone(),
            id.with(("dock_ui", slot.code())),
            egui::UiBuilder::new().layer_id(layer).max_rect(rect),
        );
        let response = ui
            .interact(
                rect,
                id.with(("dock_button", slot.code())),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(slot.tip());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, slot.tip()));
        let hovered = response.hovered();
        if hovered {
            painter.rect_filled(rect, 4.0, pal.hover);
        }
        if response.clicked() {
            chosen = Some(slot);
        }
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            slot.icon(),
            egui::FontId::proportional(14.0),
            if hovered {
                pal.text_strong
            } else {
                pal.text_secondary
            },
        );
    }
    chosen
}

/// The snap zones of a canvas: a strip along its left and right edges and
/// along the bottom. Painted while the title bar of a dockable panel is
/// dragged; the slot under the pointer when the drag ends is where the panel
/// docks. The sides win in the corners.
pub(super) fn snap_zones(
    ctx: &egui::Context,
    canvas: egui::Rect,
    dragging: bool,
    stopped: bool,
) -> Option<Slot> {
    if !dragging && !stopped {
        return None;
    }
    // A lifting finger takes `latest_pos` away in the release frame.
    let pointer = ctx.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()))?;
    let zones = [
        (
            Slot::Left,
            egui::Rect::from_min_size(canvas.min, egui::vec2(ZONE, canvas.height())),
        ),
        (
            Slot::Right,
            egui::Rect::from_min_size(
                egui::pos2(canvas.right() - ZONE, canvas.top()),
                egui::vec2(ZONE, canvas.height()),
            ),
        ),
        (
            Slot::Bottom,
            egui::Rect::from_min_size(
                egui::pos2(canvas.left(), canvas.bottom() - ZONE),
                egui::vec2(canvas.width(), ZONE),
            ),
        ),
    ];
    let over = zones
        .iter()
        .find(|(_, rect)| rect.contains(pointer))
        .map(|(slot, _)| *slot);
    if dragging {
        let pal = crate::theme::ui_palette();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("dock_zones"),
        ));
        for (slot, rect) in zones {
            let on = over == Some(slot);
            painter.rect_filled(
                rect,
                4.0,
                pal.accent.gamma_multiply(if on { 0.35 } else { 0.12 }),
            );
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(if on { 2.0 } else { 1.0 }, pal.accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                slot.tip(),
                egui::FontId::proportional(13.0),
                pal.text_strong,
            );
        }
    }
    if stopped { over } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::panel::{self, Panel, Side};

    const SCREEN: egui::Vec2 = egui::vec2(1366.0, 768.0);

    /// The window of the tests: dock slots, then a canvas, then dockable
    /// panels on it, as `app.rs` lays them out.
    struct Harness {
        ctx: egui::Context,
        t: f64,
        /// The panels fit their content, like the small cards do.
        fit: bool,
        /// A body of this size instead of one label.
        body: Option<egui::Vec2>,
        /// The window size, 1366 x 768 unless a test sets another.
        screen: egui::Vec2,
    }

    struct Out {
        canvas: egui::Rect,
        panels: Vec<Option<egui::Rect>>,
    }

    impl Harness {
        fn new() -> Self {
            let ctx = egui::Context::default();
            Self {
                ctx,
                t: 100.0,
                fit: false,
                body: None,
                screen: SCREEN,
            }
        }

        fn frame(&mut self, names: &[&'static str], events: Vec<egui::Event>) -> Out {
            self.t += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.screen)),
                time: Some(self.t),
                events,
                ..Default::default()
            };
            let mut out = Out {
                canvas: egui::Rect::NOTHING,
                panels: Vec::new(),
            };
            let mut full = self.ctx.run_ui(input, |ui| {
                spacers(ui);
                let canvas = egui::CentralPanel::no_frame()
                    .show(ui, |_| {})
                    .response
                    .rect;
                let ctx = ui.ctx().clone();
                out.canvas = canvas;
                for name in names {
                    let panel = Panel::new(name, *name, canvas, Side::Right, 300.0).dockable();
                    let panel = if self.fit { panel.fit() } else { panel };
                    let body = self.body;
                    let shown = panel.show(&ctx, |ui| match body {
                        Some(size) => {
                            ui.allocate_space(size);
                        }
                        None => {
                            ui.label("body");
                        }
                    });
                    out.panels.push(shown.map(|r| r.response.rect));
                }
            });
            full.textures_delta.clear();
            out
        }

        fn settle(&mut self, names: &[&'static str]) -> Out {
            let mut out = self.frame(names, vec![]);
            for _ in 0..4 {
                out = self.frame(names, vec![]);
            }
            out
        }

        fn click(&mut self, names: &[&'static str], at: egui::Pos2) {
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(names, vec![egui::Event::PointerMoved(at)]);
            self.frame(names, vec![press(true)]);
            self.frame(names, vec![press(false)]);
        }

        fn drag(&mut self, names: &[&'static str], from: egui::Pos2, to: egui::Pos2) {
            let press = |at, pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(names, vec![egui::Event::PointerMoved(from)]);
            self.frame(names, vec![press(from, true)]);
            for step in 1..=6 {
                let at = from + (to - from) * (step as f32 / 6.0);
                self.frame(names, vec![egui::Event::PointerMoved(at)]);
            }
            self.frame(names, vec![press(to, false)]);
            self.settle(names);
        }
    }

    const ONE: &[&str] = &["dock_test_a"];
    const TWO: &[&str] = &["dock_test_a", "dock_test_b"];

    #[test]
    fn a_floating_panel_takes_nothing_from_the_canvas() {
        let mut h = Harness::new();
        let out = h.settle(ONE);
        assert_eq!(out.canvas.left(), 0.0);
        assert!(out.canvas.right() > SCREEN.x - 1.0);
        assert!(out.panels[0].is_some());
    }

    #[test]
    fn a_docked_pane_keeps_its_default_width_in_a_683_point_window() {
        // 1366 x 768 at 200 % interface size: a canvas of 560 points left the pane its minimum
        // (220), which cut the title of Preferences and its values.
        let mut h = Harness::new();
        h.screen = egui::vec2(683.0, 384.0);
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Right));
        let out = h.settle(ONE);
        let pane = out.panels[0].expect("the docked panel is shown");
        assert!(pane.width() >= SIDE_DEFAULT - 2.0, "{pane:?}");
        assert!(out.canvas.width() >= 683.0 * 0.45 - 2.0, "{:?}", out.canvas);
    }

    #[test]
    fn a_panel_docked_left_fills_a_strip_and_the_canvas_is_what_is_left() {
        let mut h = Harness::new();
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        let out = h.settle(ONE);
        let pane = out.panels[0].expect("the docked panel is shown");
        assert!(
            (out.canvas.left() - SIDE_DEFAULT).abs() < 2.0,
            "{:?}",
            out.canvas
        );
        assert!(
            pane.left() < 1.0 && (pane.width() - SIDE_DEFAULT).abs() < 2.0,
            "{pane:?}"
        );
        // Top-anchored, and the only pane fills the strip to its end.
        assert!(pane.top() < 1.0, "{pane:?}");
        assert!(
            (pane.bottom() - out.canvas.bottom()).abs() < 2.0,
            "{pane:?} {:?}",
            out.canvas
        );
    }

    #[test]
    fn a_pane_grows_to_its_content_and_widens_for_a_wider_form() {
        // A form taller than the default pane opens as tall as it needs (its
        // buttons used to sit below the cut).
        let mut h = Harness::new();
        h.body = Some(egui::vec2(100.0, 520.0));
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        let pane = h.settle(ONE).panels[0].expect("the docked panel is shown");
        assert!(pane.height() > PANE_DEFAULT_HEIGHT + 100.0, "{pane:?}");
        // A body a little wider than the strip widens the strip.
        let mut h = Harness::new();
        h.body = Some(egui::vec2(400.0, 100.0));
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        let pane = h.settle(ONE).panels[0].expect("the docked panel is shown");
        assert!(pane.width() >= 400.0, "{pane:?}");
        // One wider than a strip may ever be keeps the widest strip and scrolls.
        let mut h = Harness::new();
        h.body = Some(egui::vec2(900.0, 100.0));
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        let pane = h.settle(ONE).panels[0].expect("the docked panel is shown");
        assert_eq!(slot_of(&h.ctx, "dock_test_a"), Some(Slot::Left));
        assert!(
            pane.width() > 400.0 && pane.width() <= SIDE_MAX + 1.0,
            "{pane:?}"
        );
    }

    #[test]
    fn a_card_that_fits_its_content_docks_and_floats_again() {
        let mut h = Harness::new();
        h.fit = true;
        let home = h.settle(ONE).panels[0].unwrap();
        assert!(
            home.height() < 120.0,
            "floats at its content's height: {home:?}"
        );
        // The title bar buttons work on a fitted card too.
        let title = h
            .ctx
            .read_response(panel::id("dock_test_a").with("__title_click"))
            .expect("a title bar")
            .rect;
        let at = egui::pos2(
            title.right() - 4.0 - BUTTON / 2.0 - BUTTON,
            title.center().y,
        );
        h.click(ONE, at);
        assert_eq!(slot_of(&h.ctx, "dock_test_a"), Some(Slot::Left));
        let out = h.settle(ONE);
        let pane = out.panels[0].expect("the docked card is shown");
        assert!((pane.width() - SIDE_DEFAULT).abs() < 2.0, "{pane:?}");
        assert!(pane.top() < 1.0, "{pane:?}");
        assert!(
            (pane.bottom() - out.canvas.bottom()).abs() < 2.0,
            "{pane:?}"
        );
        set(&h.ctx, "dock_test_a", None);
        let back = h.settle(ONE).panels[0].unwrap();
        assert!((back.min - home.min).length() < 3.0, "{home:?} {back:?}");
    }

    #[test]
    fn right_and_bottom_slots_take_their_own_edge() {
        let mut h = Harness::new();
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Right));
        let out = h.settle(ONE);
        assert!(
            (SCREEN.x - out.canvas.right() - SIDE_DEFAULT).abs() < 2.0,
            "{:?}",
            out.canvas
        );
        set(&h.ctx, "dock_test_a", Some(Slot::Bottom));
        let out = h.settle(ONE);
        let pane = out.panels[0].unwrap();
        assert!(out.canvas.right() > SCREEN.x - 1.0, "{:?}", out.canvas);
        assert!(pane.width() > out.canvas.width() - 2.0, "{pane:?}");
        assert!(pane.bottom() <= SCREEN.y + 0.5, "{pane:?}");
        assert!(
            out.canvas.bottom() <= pane.top() + 1.0,
            "{:?} {pane:?}",
            out.canvas
        );
    }

    #[test]
    fn floating_a_docked_panel_gives_the_canvas_back() {
        let mut h = Harness::new();
        let home = h.settle(ONE).panels[0].unwrap();
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", None);
        let out = h.settle(ONE);
        assert_eq!(out.canvas.left(), 0.0, "{:?}", out.canvas);
        let back = out.panels[0].unwrap();
        assert!((back.min - home.min).length() < 3.0, "{home:?} {back:?}");
    }

    #[test]
    fn two_panels_in_a_side_slot_stack_from_the_top() {
        let mut h = Harness::new();
        h.settle(TWO);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        set(&h.ctx, "dock_test_b", Some(Slot::Left));
        let out = h.settle(TWO);
        let (a, b) = (out.panels[0].unwrap(), out.panels[1].unwrap());
        assert!((a.top() - out.canvas.top()).abs() < 2.0, "{a:?}");
        assert!((a.bottom() - b.top()).abs() < 2.0, "{a:?} {b:?}");
        assert!((a.height() - PANE_DEFAULT_HEIGHT).abs() < 2.0, "{a:?}");
        // Along the bottom they sit side by side.
        set(&h.ctx, "dock_test_a", Some(Slot::Bottom));
        set(&h.ctx, "dock_test_b", Some(Slot::Bottom));
        let out = h.settle(TWO);
        let (a, b) = (out.panels[0].unwrap(), out.panels[1].unwrap());
        assert!((a.width() - b.width()).abs() < 2.0, "{a:?} {b:?}");
        assert!(a.right() <= b.left() + 1.0, "{a:?} {b:?}");
    }

    #[test]
    fn dragging_a_title_bar_to_a_snap_zone_docks_the_panel() {
        let mut h = Harness::new();
        let home = h.settle(ONE).panels[0].unwrap();
        // The title bar, away from its buttons.
        let grab = home.center_top() + egui::vec2(-60.0, 10.0);
        h.drag(ONE, grab, egui::pos2(24.0, 300.0));
        assert_eq!(slot_of(&h.ctx, "dock_test_a"), Some(Slot::Left));
        let out = h.settle(ONE);
        assert!(
            (out.canvas.left() - SIDE_DEFAULT).abs() < 2.0,
            "{:?}",
            out.canvas
        );
    }

    #[test]
    fn a_drag_that_ends_off_the_zones_only_moves_the_panel() {
        let mut h = Harness::new();
        let home = h.settle(ONE).panels[0].unwrap();
        let grab = home.center_top() + egui::vec2(-60.0, 10.0);
        h.drag(ONE, grab, egui::pos2(500.0, 300.0));
        assert_eq!(slot_of(&h.ctx, "dock_test_a"), None);
        let moved = h.settle(ONE).panels[0].unwrap();
        assert!(
            (moved.min - home.min).length() > 100.0,
            "{home:?} {moved:?}"
        );
    }

    #[test]
    fn a_change_of_slot_asks_for_one_refit_a_few_frames_later() {
        let mut h = Harness::new();
        let ctx = h.ctx.clone();
        assert!(!take_changed(&ctx), "nothing changed yet");
        set(&ctx, "dock_test_a", Some(Slot::Left));
        let mut asked = Vec::new();
        for _ in 0..8 {
            asked.push(take_changed(&ctx));
        }
        assert_eq!(asked.iter().filter(|a| **a).count(), 1, "{asked:?}");
        assert!(
            !asked[0],
            "not on the same frame: the strip is not there yet"
        );
        // The same slot again changes nothing; floating does.
        set(&ctx, "dock_test_a", Some(Slot::Left));
        assert!((0..8).all(|_| !take_changed(&ctx)));
        set(&ctx, "dock_test_a", None);
        assert!((0..8).any(|_| take_changed(&ctx)));
        // Reset panel layout with nothing docked asks for nothing.
        reset(&ctx);
        assert!((0..8).all(|_| !take_changed(&ctx)));
        let _ = &mut h;
    }

    #[test]
    fn the_title_bar_buttons_dock_left_and_right() {
        let mut h = Harness::new();
        h.settle(ONE);
        for (k, slot) in [(1.0, Slot::Left), (0.0, Slot::Right)] {
            set(&h.ctx, "dock_test_a", None);
            h.settle(ONE);
            let title = h
                .ctx
                .read_response(panel::id("dock_test_a").with("__title_click"))
                .expect("a title bar")
                .rect;
            let at = egui::pos2(
                title.right() - 4.0 - BUTTON / 2.0 - k * BUTTON,
                title.center().y,
            );
            h.click(ONE, at);
            assert_eq!(slot_of(&h.ctx, "dock_test_a"), Some(slot), "{slot:?}");
        }
    }

    #[test]
    fn reset_panel_layout_floats_every_panel() {
        let mut h = Harness::new();
        h.settle(TWO);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        set(&h.ctx, "dock_test_b", Some(Slot::Bottom));
        h.settle(TWO);
        panel::reset_layout(&h.ctx);
        let out = h.settle(TWO);
        assert_eq!(slot_of(&h.ctx, "dock_test_a"), None);
        assert_eq!(slot_of(&h.ctx, "dock_test_b"), None);
        assert_eq!(out.canvas.left(), 0.0, "{:?}", out.canvas);
        assert!(out.canvas.right() > SCREEN.x - 1.0);
    }

    #[test]
    fn a_slot_is_dragged_wider_and_a_double_click_on_its_edge_resets_it() {
        let mut h = Harness::new();
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Left));
        let out = h.settle(ONE);
        let edge = egui::pos2(out.canvas.left() - 2.0, 300.0);
        h.drag(ONE, edge, edge + egui::vec2(100.0, 0.0));
        let wide = h.settle(ONE).canvas.left();
        assert!(wide > SIDE_DEFAULT + 60.0, "{wide}");
        assert!(wide <= SIDE_MAX + 1.0, "{wide}");
        // The app calls this once a frame; the slot's edge is in EDGE_PANELS.
        let edge = egui::pos2(wide - 2.0, 300.0);
        let press = |pressed| egui::Event::PointerButton {
            pos: edge,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        h.frame(ONE, vec![egui::Event::PointerMoved(edge)]);
        for (i, _) in [0, 1, 2, 3].iter().enumerate() {
            h.frame(ONE, vec![press(i % 2 == 0)]);
        }
        panel::splitters_reset(&h.ctx);
        let back = h.settle(ONE).canvas.left();
        assert!((back - SIDE_DEFAULT).abs() < 2.0, "{back}");
    }

    /// A right pane whose body is taller (and maybe wider) than the pane: the left edge still drags.
    fn edge_drag_with_body(body: egui::Vec2, grow: bool) -> (f32, f32) {
        let mut h = Harness::new();
        h.body = Some(body);
        h.settle(ONE);
        set(&h.ctx, "dock_test_a", Some(Slot::Right));
        let out = h.settle(ONE);
        let before = out.canvas.right();
        let edge = egui::pos2(before + 1.0, 300.0);
        let to = if grow { -80.0 } else { 80.0 };
        h.drag(ONE, edge, edge + egui::vec2(to, 0.0));
        (before, h.settle(ONE).canvas.right())
    }

    #[test]
    fn the_right_edge_drags_whatever_the_body_holds() {
        for body in [
            egui::vec2(100.0, 40.0),
            egui::vec2(100.0, 3000.0),
            egui::vec2(260.0, 3000.0),
            egui::vec2(900.0, 3000.0),
        ] {
            let (before, narrow) = edge_drag_with_body(body, false);
            assert!(
                narrow > before + 40.0,
                "{body:?} narrower: {before} -> {narrow}"
            );
            // A strip already at its widest (the wide body asked for it) cannot grow.
            let (before, wide) = edge_drag_with_body(body, true);
            if before > SCREEN.x - SIDE_MAX + 1.0 {
                assert!(wide < before - 40.0, "{body:?} wider: {before} -> {wide}");
            }
        }
    }

    /// Two panes stacked in the right slot and the point on the divider.
    fn stacked(h: &mut Harness) -> (Out, egui::Pos2) {
        h.settle(TWO);
        set(&h.ctx, "dock_test_a", Some(Slot::Right));
        set(&h.ctx, "dock_test_b", Some(Slot::Right));
        let out = h.settle(TWO);
        let top = out.panels[0].expect("first pane");
        let at = egui::pos2(top.center().x, top.bottom() - DIVIDER / 2.0);
        (out, at)
    }

    #[test]
    fn dragging_a_pane_edge_resizes_it_and_the_panes_below_move_along() {
        let mut h = Harness::new();
        let (before, at) = stacked(&mut h);
        h.drag(TWO, at, at + egui::vec2(0.0, 80.0));
        let after = h.settle(TWO);
        let (a0, b0) = (before.panels[0].unwrap(), before.panels[1].unwrap());
        let (a1, b1) = (after.panels[0].unwrap(), after.panels[1].unwrap());
        assert!(
            (a1.height() - a0.height() - 80.0).abs() < 3.0,
            "{a0:?} {a1:?}"
        );
        assert!((b1.top() - b0.top() - 80.0).abs() < 3.0, "{b0:?} {b1:?}");
        // The last pane fills the rest of the slot, so it gives the room up.
        assert!(
            (b1.height() - (b0.height() - 80.0)).abs() < 3.0,
            "{b0:?} {b1:?}"
        );
        assert!((b1.bottom() - b0.bottom()).abs() < 3.0, "{b0:?} {b1:?}");
    }

    #[test]
    fn a_pane_keeps_a_minimum_when_its_edge_is_dragged_far_up() {
        let mut h = Harness::new();
        let (_, at) = stacked(&mut h);
        h.drag(TWO, at, egui::pos2(at.x, 0.0));
        let after = h.settle(TWO);
        let a = after.panels[0].unwrap();
        assert!(a.height() >= PANE_MIN_HEIGHT - 2.0, "{a:?}");
        assert!(a.height() <= PANE_MIN_HEIGHT + 2.0, "{a:?}");
    }

    #[test]
    fn a_double_click_on_a_pane_edge_gives_the_default_height_again() {
        let mut h = Harness::new();
        let (before, at) = stacked(&mut h);
        h.drag(TWO, at, at + egui::vec2(0.0, 80.0));
        let moved = h.settle(TWO).panels[0].unwrap();
        let at = egui::pos2(at.x, moved.bottom() - DIVIDER / 2.0);
        h.click(TWO, at);
        h.click(TWO, at);
        let after = h.settle(TWO);
        let (a0, a1) = (before.panels[0].unwrap(), after.panels[0].unwrap());
        assert!((a0.height() - a1.height()).abs() < 3.0, "{a0:?} {a1:?}");
    }

    const CARD3: &[&str] = &["lesson_card", "dock_test_a", "dock_test_b", "dock_test_c"];

    /// A lesson card and three panes docked at the right of a tall window, each with a body
    /// taller than it gets.
    fn card_and_three(h: &mut Harness) -> Out {
        h.screen = egui::vec2(1920.0, 1800.0);
        h.body = Some(egui::vec2(200.0, 400.0));
        h.settle(CARD3);
        for n in CARD3 {
            set(&h.ctx, n, Some(Slot::Right));
        }
        h.settle(CARD3)
    }

    fn heights(o: &Out) -> Vec<f32> {
        o.panels.iter().map(|r| r.unwrap().height()).collect()
    }

    fn edge_of(o: &Out, k: usize) -> egui::Pos2 {
        let r = o.panels[k].unwrap();
        egui::pos2(r.center().x, r.bottom() - DIVIDER / 2.0)
    }

    #[test]
    fn a_divider_follows_the_mouse_one_to_one_both_ways_under_a_lesson_card() {
        for dy in [100.0f32, -100.0, 30.0, -30.0] {
            let mut h = Harness::new();
            let before = card_and_three(&mut h);
            let at = edge_of(&before, 1);
            h.drag(CARD3, at, at + egui::vec2(0.0, dy));
            let (b, a) = (heights(&before), heights(&h.settle(CARD3)));
            assert!((a[1] - b[1] - dy).abs() < 2.0, "dy {dy}: {b:?} -> {a:?}");
            assert!((a[2] - b[2] + dy).abs() < 2.0, "dy {dy}: {b:?} -> {a:?}");
            assert!((a[0] - b[0]).abs() < 1.0, "card unchanged: {b:?} -> {a:?}");
            assert!(
                (a[3] - b[3]).abs() < 1.0,
                "pane below unchanged: {b:?} -> {a:?}"
            );
        }
    }

    #[test]
    fn dragging_a_pane_far_down_squeezes_the_next_to_a_strip_then_the_one_after() {
        let mut h = Harness::new();
        let before = card_and_three(&mut h);
        let at = edge_of(&before, 1);
        h.drag(CARD3, at, at + egui::vec2(0.0, 800.0));
        let a = heights(&h.settle(CARD3));
        let b = heights(&before);
        assert!((a[2] - PANE_STRIP).abs() < 2.0, "next pane: {a:?}");
        assert!(
            (a[3] - PANE_STRIP).abs() < 2.0,
            "the one after gives way too: {a:?}"
        );
        assert!(a[1] > b[1] + 400.0, "{b:?} -> {a:?}");
    }

    const FOUR: &[&str] = &["lesson_card", "dock_test_a", "dock_test_b", "dock_test_c"];

    /// Card, A and B docked; A dragged 250 px taller by hand; then C opened. At both window sizes.
    fn a_by_hand_then_c_opened(screen: egui::Vec2) -> (Harness, f32) {
        let mut h = Harness::new();
        h.screen = screen;
        h.body = Some(egui::vec2(200.0, 400.0));
        let three: &[&'static str] = &["lesson_card", "dock_test_a", "dock_test_b"];
        h.settle(three);
        for n in three {
            set(&h.ctx, n, Some(Slot::Right));
        }
        let o = h.settle(three);
        for _ in 0..40 {
            h.frame(three, vec![]);
        }
        let at = edge_of(&o, 1);
        h.drag(three, at, at + egui::vec2(0.0, 250.0));
        let hand = heights(&h.settle(three))[1];
        assert!(hand_height(&h.ctx, "dock_test_a").is_some(), "drag took");
        set(&h.ctx, "dock_test_c", Some(Slot::Right));
        (h, hand)
    }

    fn in_view(o: &Out) -> bool {
        let c = o.panels[3].unwrap();
        c.height() > 150.0 && c.top() < o.canvas.bottom() - 100.0
    }

    const SIZES: [(f32, f32); 2] = [(1366.0, 1250.0), (1920.0, 1500.0)];

    #[test]
    fn a_pane_opened_after_a_hand_drag_above_it_keeps_the_room_the_rules_gave_it() {
        for (w, hh) in SIZES {
            let (mut h, hand) = a_by_hand_then_c_opened(egui::vec2(w, hh));
            let o = h.settle(FOUR);
            assert!(in_view(&o), "{w}: the new pane is in view: {:?}", o.panels);
            assert!(
                heights(&o)[1] < hand - 100.0,
                "{w}: A gave way: {:?}",
                heights(&o)
            );
            assert!(
                hand_height(&h.ctx, "dock_test_a").is_some(),
                "{w}: size kept"
            );
        }
    }

    #[test]
    fn dragging_another_edge_does_not_bring_a_yielded_size_back() {
        for (w, hh) in SIZES {
            let (mut h, _) = a_by_hand_then_c_opened(egui::vec2(w, hh));
            let o = h.settle(FOUR);
            let before = heights(&o);
            // The edge above A is the card's, the one below A is A's own, the one below C is C's.
            for k in [0usize, 2, 3] {
                let o = h.settle(FOUR);
                let at = edge_of(&o, k);
                h.drag(FOUR, at, at + egui::vec2(0.0, 10.0));
                let o = h.settle(FOUR);
                assert!(
                    yielded(&h.ctx, "dock_test_a"),
                    "{w}: edge {k} left A's mark alone: {before:?} -> {:?}",
                    heights(&o)
                );
                assert!(in_view(&o), "{w}: edge {k}: C stays in view {:?}", o.panels);
            }
        }
    }

    #[test]
    fn dragging_the_yielded_pane_own_edge_ends_the_mark_and_follows_the_mouse() {
        for (w, hh) in SIZES {
            let (mut h, _) = a_by_hand_then_c_opened(egui::vec2(w, hh));
            let o = h.settle(FOUR);
            let before_a = heights(&o)[1];
            let at = edge_of(&o, 1);
            h.drag(FOUR, at, at + egui::vec2(0.0, 20.0));
            let o = h.settle(FOUR);
            assert!(!yielded(&h.ctx, "dock_test_a"), "{w}: mark ended");
            assert!(
                (heights(&o)[1] - before_a - 20.0).abs() < 2.0,
                "{w}: the edge follows the mouse from where A is: {before_a} -> {:?}",
                heights(&o)
            );
        }
    }

    #[test]
    fn a_pane_closed_and_opened_again_marks_the_hand_panes_above_it() {
        for (w, hh) in SIZES {
            let (mut h, _) = a_by_hand_then_c_opened(egui::vec2(w, hh));
            h.settle(FOUR);
            // A's own edge ends the mark.
            let o = h.settle(FOUR);
            let at = edge_of(&o, 1);
            h.drag(FOUR, at, at + egui::vec2(0.0, 250.0));
            h.settle(FOUR);
            assert!(!yielded(&h.ctx, "dock_test_a"), "{w}: mark ended");
            // C is closed and opened again.
            set(&h.ctx, "dock_test_c", None);
            h.settle(&FOUR[..3]);
            set(&h.ctx, "dock_test_c", Some(Slot::Right));
            let o = h.settle(FOUR);
            assert!(yielded(&h.ctx, "dock_test_a"), "{w}: reopening marks A");
            assert!(
                in_view(&o),
                "{w}: C in view after reopening: {:?}",
                o.panels
            );
        }
    }

    #[test]
    fn a_smaller_window_keeps_hand_sizes_and_marks() {
        let (mut h, _) = a_by_hand_then_c_opened(egui::vec2(1366.0, 1250.0));
        h.settle(FOUR);
        h.screen = egui::vec2(1366.0, 900.0);
        let o = h.settle(FOUR);
        assert!(hand_height(&h.ctx, "dock_test_a").is_some());
        assert!(yielded(&h.ctx, "dock_test_a"), "mark survives");
        assert!(o.panels[1].is_some());
    }

    #[test]
    fn panes_opened_in_the_first_frames_mark_nothing() {
        let mut h = Harness::new();
        h.screen = egui::vec2(1366.0, 1250.0);
        h.body = Some(egui::vec2(200.0, 400.0));
        set_by_hand(&h.ctx, "dock_test_a", Some(500.0));
        h.settle(FOUR);
        for n in FOUR {
            set(&h.ctx, n, Some(Slot::Right));
        }
        h.settle(FOUR);
        assert!(
            !yielded(&h.ctx, "dock_test_a"),
            "a start is not the person opening a pane"
        );
    }

    #[test]
    fn reset_panel_layout_forgets_marks() {
        let (mut h, _) = a_by_hand_then_c_opened(egui::vec2(1366.0, 1250.0));
        h.frame(FOUR, vec![]);
        assert!(yielded(&h.ctx, "dock_test_a"));
        reset(&h.ctx);
        assert!(!yielded(&h.ctx, "dock_test_a"));
    }

    #[test]
    fn a_size_given_by_hand_stays_when_a_pane_body_changes() {
        let mut h = Harness::new();
        let before = card_and_three(&mut h);
        let at = edge_of(&before, 1);
        h.drag(CARD3, at, at + egui::vec2(0.0, 80.0));
        let first = heights(&h.settle(CARD3));
        h.body = Some(egui::vec2(200.0, 900.0));
        let later = heights(&h.settle(CARD3));
        assert!((first[1] - later[1]).abs() < 1.0, "{first:?} -> {later:?}");
        h.body = Some(egui::vec2(200.0, 40.0));
        let small = heights(&h.settle(CARD3));
        assert!(
            (first[1] - small[1]).abs() < 1.0,
            "empty space, not a smaller pane: {first:?} -> {small:?}"
        );
    }

    #[test]
    fn a_last_pane_dragged_shorter_leaves_empty_space_below_it() {
        let mut h = Harness::new();
        h.screen = egui::vec2(1920.0, 1800.0);
        h.body = Some(egui::vec2(200.0, 60.0));
        let names: &[&'static str] = &["dock_test_a", "dock_test_b"];
        h.settle(names);
        for n in names {
            set(&h.ctx, n, Some(Slot::Right));
        }
        let before = h.settle(names);
        let at = edge_of(&before, 1);
        h.drag(names, at, at - egui::vec2(0.0, 300.0));
        let after = h.settle(names);
        let last = after.panels[1].unwrap();
        assert!(
            last.height() < before.panels[1].unwrap().height() - 250.0,
            "the last pane is shorter by hand and the slot is not refilled: {last:?}"
        );
        assert!(last.bottom() < after.canvas.bottom() - 250.0, "{last:?}");
    }

    #[test]
    fn a_pane_sized_by_hand_is_not_folded_by_a_short_window() {
        let mut h = Harness::new();
        h.screen = egui::vec2(1366.0, 768.0);
        h.body = Some(egui::vec2(200.0, 400.0));
        h.settle(CARD3);
        for n in CARD3 {
            set(&h.ctx, n, Some(Slot::Right));
        }
        let out = h.settle(CARD3);
        // The window is short: the rules fold the panes under the card on their own.
        assert!(
            out.panels[1].unwrap().height() <= HEADER + 2.0,
            "{:?}",
            heights(&out)
        );
        let card = heights(&out)[0];
        set_by_hand(&h.ctx, "dock_test_a", Some(250.0));
        let out = h.settle(CARD3);
        assert!(
            (heights(&out)[1] - 250.0).abs() < 2.0,
            "{:?}",
            heights(&out)
        );
        assert!(
            (heights(&out)[0] - card).abs() < 1.0,
            "the card keeps its room: {card} -> {:?}",
            heights(&out)
        );
        assert!(heights(&out)[0] >= PINNED_FLOOR, "{:?}", heights(&out));
    }

    #[test]
    fn reset_panel_layout_forgets_the_sizes_given_by_hand() {
        let mut h = Harness::new();
        let before = card_and_three(&mut h);
        let at = edge_of(&before, 1);
        h.drag(CARD3, at, at + egui::vec2(0.0, 120.0));
        h.settle(CARD3);
        panel::reset_layout(&h.ctx);
        let mut h2 = Harness::new();
        let again = card_and_three(&mut h2);
        for n in CARD3 {
            set(&h.ctx, n, Some(Slot::Right));
        }
        let after = h.settle(CARD3);
        let (a, b) = (heights(&after), heights(&again));
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() < 2.0, "{a:?} vs a fresh start {b:?}");
        }
    }

    #[test]
    fn a_pane_dragged_shorter_in_a_scrolled_stack_follows_the_mouse() {
        let mut h = Harness::new();
        h.screen = egui::vec2(1366.0, 700.0);
        h.body = Some(egui::vec2(200.0, 600.0));
        let names: &[&'static str] = &["dock_test_a", "dock_test_b", "dock_test_c"];
        h.settle(names);
        for n in names {
            set(&h.ctx, n, Some(Slot::Right));
        }
        let first = h.settle(names);
        // Make the stack taller than the slot and scroll to its end.
        let at = edge_of(&first, 2);
        h.drag(names, at, at + egui::vec2(0.0, 300.0));
        h.settle(names);
        h.ctx
            .data_mut(|d| d.insert_temp(scroll_id(Slot::Right), 5000.0f32));
        let scrolled = h.settle(names);
        let last = scrolled.panels[2].unwrap();
        let at = egui::pos2(last.center().x, last.bottom() - DIVIDER / 2.0);
        let b = last.height();
        h.drag(names, at, at - egui::vec2(0.0, 10.0));
        let a = h.settle(names).panels[2].unwrap().height();
        assert!((a - (b - 10.0)).abs() < 2.0, "{b} -> {a}");
    }

    #[test]
    fn a_double_click_on_a_hand_sized_edge_gives_the_rules_their_say_again() {
        let mut h = Harness::new();
        let before = card_and_three(&mut h);
        let at = edge_of(&before, 1);
        h.drag(CARD3, at, at + egui::vec2(0.0, 90.0));
        let moved = h.settle(CARD3);
        let at = edge_of(&moved, 1);
        h.click(CARD3, at);
        h.click(CARD3, at);
        let after = heights(&h.settle(CARD3));
        let b = heights(&before);
        assert!((after[1] - b[1]).abs() < 2.0, "{b:?} -> {after:?}");
    }

    const THREE: &[&str] = &["dock_test_a", "dock_test_b", "dock_test_c"];

    /// Panes `a`, `b`, `c` docked at the right, in that order.
    fn three_docked(h: &mut Harness) {
        h.settle(THREE);
        for n in THREE {
            set(&h.ctx, n, Some(Slot::Right));
        }
    }

    /// The panes are one stack from the top of the slot, in the order they
    /// were docked, whatever is folded: no gap, no pane pushed to the bottom.
    fn assert_top_stack(out: &Out, folded: &[bool]) {
        let mut y = out.canvas.top();
        for (i, r) in out.panels.iter().enumerate() {
            let r = r.expect("pane");
            assert!(
                (r.top() - y).abs() < 2.0,
                "pane {i} at {r:?}, expected top {y}"
            );
            if folded[i] {
                assert!(r.height() <= HEADER + 2.0, "pane {i} folded: {r:?}");
            }
            y = r.bottom();
        }
        assert!(y <= out.canvas.bottom() + 1.0, "stack ends at {y}");
    }

    #[test]
    fn a_new_lesson_step_unfolds_its_pane_once() {
        let ctx = egui::Context::default();
        set_folded(&ctx, "defects_card", true);
        set_lesson_focus(&ctx, Some("repair"), Some("defects_card"));
        assert!(!is_folded(&ctx, "defects_card"), "the step opens its pane");
        // The person folds it while the step runs: it stays folded.
        set_folded(&ctx, "defects_card", true);
        set_lesson_focus(&ctx, Some("repair"), Some("defects_card"));
        assert!(is_folded(&ctx, "defects_card"));
        set_lesson_focus(&ctx, Some("repair-again"), Some("defects_card"));
        assert!(
            !is_folded(&ctx, "defects_card"),
            "the next step opens it again"
        );
    }

    #[test]
    fn folding_and_unfolding_keeps_the_stack_top_aligned_and_in_order() {
        let mut h = Harness::new();
        three_docked(&mut h);
        assert_top_stack(&h.settle(THREE), &[false; 3]);
        let heights = |o: &Out| {
            o.panels
                .iter()
                .map(|r| r.unwrap().height())
                .collect::<Vec<_>>()
        };
        for pattern in [
            [true, true, true],
            [true, false, true],
            [false, true, false],
            [true, true, false],
            [false, false, false],
        ] {
            for (n, f) in THREE.iter().zip(pattern) {
                set_folded(&h.ctx, n, f);
            }
            assert_top_stack(&h.settle(THREE), &pattern);
        }
        // Unfolding the last pane grows it downward: the others stay put.
        for n in THREE {
            set_folded(&h.ctx, n, true);
        }
        let all_folded = h.settle(THREE);
        set_folded(&h.ctx, "dock_test_c", false);
        let out = h.settle(THREE);
        for i in 0..2 {
            assert!(
                (out.panels[i].unwrap().top() - all_folded.panels[i].unwrap().top()).abs() < 1.0
            );
        }
        assert!(heights(&out)[2] > HEADER * 3.0);
    }

    #[test]
    fn a_folded_pane_between_two_open_ones_stays_where_it_is() {
        let mut h = Harness::new();
        three_docked(&mut h);
        set_folded(&h.ctx, "dock_test_b", true);
        let out = h.settle(THREE);
        let (a, b, c) = (
            out.panels[0].unwrap(),
            out.panels[1].unwrap(),
            out.panels[2].unwrap(),
        );
        assert!((a.height() - PANE_DEFAULT_HEIGHT).abs() < 3.0 || a.height() < PANE_DEFAULT_HEIGHT);
        assert!(b.height() <= HEADER + 2.0 && (b.top() - a.bottom()).abs() < 2.0);
        assert!((c.top() - b.bottom()).abs() < 2.0, "{b:?} {c:?}");
    }

    #[test]
    fn a_shortage_is_taken_from_the_long_pane_not_the_short_one() {
        // A short form (200) and a long one (700) in a slot of 600: the short
        // one keeps its size, the long one gets the rest.
        let (rects, over) = stack_layout(600.0, &[(200.0, false), (700.0, false)]);
        assert_eq!(over, 0.0);
        assert!((rects[0].1 - 200.0).abs() < 0.01, "{rects:?}");
        assert!((rects[1].1 - 400.0).abs() < 0.01, "{rects:?}");
        // Two long ones share equally.
        let (rects, _) = stack_layout(600.0, &[(700.0, false), (700.0, false)]);
        assert!((rects[0].1 - 300.0).abs() < 0.01 && (rects[1].1 - 300.0).abs() < 0.01);
    }

    #[test]
    fn a_pinned_pane_keeps_its_minimum_and_the_others_fold_first() {
        // 1366x768: a slot of about 600. Inspector, Heat and Defects ask for a lot.
        let big = (PANE_MAX_HEIGHT, false, false);
        let pin = (PANE_MAX_HEIGHT, false, true);
        for total in [560.0_f32, 600.0, 900.0] {
            for raw in [
                vec![big, pin],
                vec![big, big, pin],
                vec![big, big, big, pin],
                vec![pin, big, big, big],
            ] {
                let (items, auto) = pin_rule(total, &raw, 0.0, &[]);
                let (rects, over) = stack_layout(total, &items);
                let at = raw.iter().position(|r| r.2).unwrap();
                assert!(
                    rects[at].1 >= PINNED_MIN.min(total * PINNED_SHARE) - 0.5,
                    "total {total} {raw:?}: pinned got {:?}",
                    rects[at]
                );
                assert_eq!(over, 0.0, "total {total} {raw:?} scrolls");
                assert!(!auto[at]);
            }
        }
        // Nothing pinned: the rule changes nothing.
        let (items, auto) = pin_rule(
            600.0,
            &[(340.0, false, false), (340.0, true, false)],
            0.0,
            &[],
        );
        assert_eq!(items, vec![(340.0, false), (340.0, true)]);
        assert!(auto.iter().all(|a| !a));
    }

    #[test]
    fn a_pinned_pane_also_keeps_the_height_its_content_needs() {
        // 1366x768: slot about 640. The card needs 420; Bench output beside it must not cut it.
        let big = (PANE_MAX_HEIGHT, false, false);
        let pin = (PANE_MAX_HEIGHT, false, true);
        let (items, _) = pin_rule(640.0, &[pin, big], 420.0, &[]);
        let (rects, over) = stack_layout(640.0, &items);
        assert!(rects[0].1 >= 420.0 - 0.5, "card got {:?}", rects[0]);
        assert_eq!(over, 0.0);
        // Content taller than three quarters of the slot is capped there.
        let (items, _) = pin_rule(640.0, &[pin, big], 900.0, &[]);
        let (rects, _) = stack_layout(640.0, &items);
        assert!(
            (rects[0].1 - 640.0 * PINNED_WANT_SHARE).abs() <= 1.0,
            "card got {:?}",
            rects[0]
        );
        // And the pane beside it keeps a usable height.
        assert!(rects[1].1 >= PANE_MIN_HEIGHT.min(640.0 * (1.0 - PINNED_WANT_SHARE)) - 1.0);
    }

    #[test]
    fn a_pinned_pane_yields_to_the_content_of_the_panes_beside_it() {
        // 1366x768: slot about 640. The card wants 480; Live needs 330 (its Why? answer is open).
        let pin = (PANE_MAX_HEIGHT, false, true);
        let live = (330.0, false, false);
        let (items, _) = pin_rule(640.0, &[pin, live], 480.0, &[0.0, 330.0]);
        let (rects, over) = stack_layout(640.0, &items);
        assert_eq!(over, 0.0);
        assert!(rects[1].1 >= 330.0 - 1.0, "live got {:?}", rects[1]);
        assert!(rects[0].1 >= PINNED_MIN - 1.0, "card got {:?}", rects[0]);
        // Nothing beside it needs much: the card keeps what its content wants.
        let (items, _) = pin_rule(640.0, &[pin, live], 480.0, &[0.0, 100.0]);
        let (rects, _) = stack_layout(640.0, &items);
        assert!(rects[0].1 >= 480.0 - 1.0, "card got {:?}", rects[0]);
    }

    #[test]
    fn a_pane_that_states_a_need_keeps_it_beside_tall_panes() {
        // 1366x768: Live needs 330; the Controller card and a popped panel ask for the whole slot.
        let big = (PANE_MAX_HEIGHT, false, false);
        let live = (330.0, false, false);
        let (items, auto) = pin_rule(640.0, &[live, big, big], 0.0, &[330.0, 0.0, 0.0]);
        assert!(auto.iter().all(|a| !a));
        let (rects, over) = stack_layout(640.0, &items);
        assert_eq!(over, 0.0, "{rects:?}");
        assert!(rects[0].1 >= 330.0 - 1.0, "live got {:?}", rects[0]);
        assert!(rects[1].1 >= PANE_MIN_HEIGHT - 1.0 && rects[2].1 >= PANE_MIN_HEIGHT - 1.0);
        // No stated need anywhere: nothing changes.
        let (items, _) = pin_rule(640.0, &[big, big], 0.0, &[0.0, 0.0]);
        assert_eq!(
            items,
            vec![(PANE_MAX_HEIGHT, false), (PANE_MAX_HEIGHT, false)]
        );
    }

    #[test]
    fn a_pinned_pane_yields_to_a_docked_form_with_action_rows() {
        // 1366x768: slot about 640. The card wants 480; a Macros form needs 200 (capped), asks 520.
        let pin = (PANE_MAX_HEIGHT, false, true);
        let form = (520.0, false, false);
        let (items, _) = pin_rule(640.0, &[pin, form], 480.0, &[0.0, FORM_NEED_CAP]);
        let (rects, over) = stack_layout(640.0, &items);
        assert_eq!(over, 0.0);
        // The form gets its need (it is 120 pt without the rule); the card keeps its minimum.
        assert!(rects[1].1 >= FORM_NEED_CAP - 1.0, "form got {:?}", rects[1]);
        assert!(rects[0].1 >= PINNED_MIN - 1.0, "card got {:?}", rects[0]);
        // A roomier slot gives the form its whole need.
        let (items, _) = pin_rule(760.0, &[pin, form], 480.0, &[0.0, FORM_NEED_CAP]);
        let (rects, _) = stack_layout(760.0, &items);
        assert!(rects[1].1 >= FORM_NEED_CAP - 1.0, "form got {:?}", rects[1]);
    }

    #[test]
    fn a_docked_form_takes_the_room_the_pinned_card_has_no_content_for() {
        // 1920x1080: slot about 950. The card's text needs 340; Project settings asks 640.
        let pin = (PANE_MAX_HEIGHT, false, true);
        let form = (640.0, false, false);
        let (items, _) = pin_rule(950.0, &[pin, form], 340.0, &[0.0, FORM_NEED_CAP]);
        let (rects, over) = stack_layout(950.0, &items);
        assert_eq!(over, 0.0);
        assert!(rects[0].1 >= 340.0 - 1.0, "card got {:?}", rects[0]);
        assert!(rects[1].1 >= 600.0, "form got {:?}", rects[1]);
    }

    #[test]
    fn a_stack_taller_than_its_slot_shrinks_then_scrolls() {
        let (rects, over) = stack_layout(700.0, &[(340.0, false), (340.0, false)]);
        assert_eq!(over, 0.0);
        assert!((rects[1].0 - 340.0).abs() < 0.01);
        // Three open panes shrink together to fit.
        let (rects, over) = stack_layout(700.0, &[(340.0, false); 3]);
        assert_eq!(over, 0.0, "{rects:?}");
        assert!((rects[2].0 + rects[2].1 - 700.0).abs() < 0.5, "{rects:?}");
        // Six cannot keep their minimum: the stack scrolls.
        let (rects, over) = stack_layout(700.0, &[(340.0, false); 6]);
        assert!(over > 0.0, "{rects:?}");
        assert!(rects.iter().all(|(_, h)| *h >= PANE_MIN_HEIGHT - 0.01));
        // Folded panes keep to their header.
        let (rects, _) = stack_layout(700.0, &[(340.0, true), (340.0, false), (340.0, true)]);
        assert!((rects[1].0 - (HEADER + 1.0)).abs() < 0.01);
        // The open pane takes what the slot has left; the folded one sits under it.
        assert!(
            (rects[2].0 - (700.0 - (HEADER + 1.0))).abs() < 0.01,
            "{rects:?}"
        );
    }

    #[test]
    fn the_shares_are_equal_again_when_the_number_of_panes_changes() {
        let ctx = egui::Context::default();
        set_weights(&ctx, Slot::Left, vec![0.7, 0.3]);
        assert_eq!(weights(&ctx, Slot::Left, 2), vec![0.7, 0.3]);
        let three = weights(&ctx, Slot::Left, 3);
        assert!(
            three.iter().all(|w| (w - 1.0 / 3.0).abs() < 1e-6),
            "{three:?}"
        );
    }

    /// One frame of a window with the dock strips and a command dialog and a
    /// settings form (modal) in it; `open` is the dialog's open flag.
    fn dialog_frame(
        h: &mut Harness,
        open: &mut bool,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, Option<egui::Rect>, Option<egui::Rect>) {
        h.t += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            time: Some(h.t),
            events,
            ..Default::default()
        };
        let mut canvas = egui::Rect::NOTHING;
        let mut dialog = None;
        let mut form = None;
        let mut full = h.ctx.run_ui(input, |ui| {
            spacers(ui);
            canvas = egui::CentralPanel::no_frame()
                .show(ui, |_| {})
                .response
                .rect;
            let ctx = ui.ctx().clone();
            if *open {
                dialog = panel::dialog(&ctx, "Dock test dialog", [420.0, 300.0])
                    .open(open)
                    .show(&ctx, |ui| {
                        ui.label("dialog body");
                    })
                    .map(|r| r.response.rect);
            }
            // A form docks, a question does not.
            let f = panel::modal(&ctx, "page_form", "New pages", [380.0, 0.0], |ui| {
                ui.label("form body");
            });
            let _ = f;
            form = ctx.memory(|m| m.area_rect(egui::Id::new(("modal", "page_form"))));
        });
        full.textures_delta.clear();
        (canvas, dialog, form)
    }

    #[test]
    fn a_command_dialog_docks_at_the_right_edge_when_it_opens() {
        let mut h = Harness::new();
        set_dialogs_dock_by_default(&h.ctx, true);
        let mut open = true;
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        let (canvas, dialog, _) = dialog_frame(&mut h, &mut open, vec![]);
        let pane = dialog.expect("the dialog is shown");
        assert_eq!(
            slot_of(&h.ctx, "window:Dock test dialog"),
            Some(Slot::Right)
        );
        assert!(
            pane.right() > SCREEN.x - 2.0 && canvas.right() < SCREEN.x - 200.0,
            "{pane:?} {canvas:?}"
        );
    }

    #[test]
    fn a_tall_dialog_asks_for_the_whole_slot_once_and_keeps_a_height_the_person_set() {
        let ctx = egui::Context::default();
        assert_eq!(pane_height(&ctx, "window:Ask Claude"), PANE_DEFAULT_HEIGHT);
        open_tall(&ctx, "window:Ask Claude");
        assert_eq!(pane_height(&ctx, "window:Ask Claude"), PANE_MAX_HEIGHT);
        set_pane_height(&ctx, "window:Ask Claude", Some(400.0));
        open_tall(&ctx, "window:Ask Claude");
        assert_eq!(pane_height(&ctx, "window:Ask Claude"), 400.0);
        // Alone in the slot, it is laid out as tall as the slot.
        let (rects, _) = stack_layout(700.0, &[(PANE_MAX_HEIGHT, false)]);
        assert_eq!(rects[0], (0.0, 700.0), "{rects:?}");
        // With a second pane docked, that one keeps a usable height (about
        // 45 % of the slot), not a title row, and nothing scrolls.
        let (rects, over) = stack_layout(
            700.0,
            &[(PANE_MAX_HEIGHT, false), (PANE_DEFAULT_HEIGHT, false)],
        );
        assert!(rects[1].1 >= 300.0, "{rects:?}");
        assert!(rects[0].1 >= 350.0 && over < 1.0, "{rects:?} {over}");
        // A form of 560 beside it (Electrical inputs under Standards check)
        // in a 680 slot keeps at least 300, never ~100.
        let (rects, _) = stack_layout(680.0, &[(PANE_MAX_HEIGHT, false), (560.0, false)]);
        assert!(rects[1].1 >= 300.0, "{rects:?}");
    }

    #[test]
    fn a_form_opens_at_its_height_once_and_keeps_one_the_person_set() {
        let ctx = egui::Context::default();
        open_at(&ctx, "modal:plc_card", 520.0);
        assert_eq!(pane_height(&ctx, "modal:plc_card"), 520.0);
        set_pane_height(&ctx, "modal:plc_card", Some(400.0));
        open_at(&ctx, "modal:plc_card", 520.0);
        assert_eq!(pane_height(&ctx, "modal:plc_card"), 400.0);
    }

    #[test]
    fn a_float_from_earlier_work_does_not_keep_a_window_floating_during_a_lesson() {
        let ctx = egui::Context::default();
        // The person floated the Inspector in earlier work.
        set(&ctx, "inspector", Some(Slot::Right));
        set(&ctx, "inspector", None);
        assert!(was_floated(&ctx, "inspector"));
        // A lesson runs: the card is docked and was drawn last pass.
        set(&ctx, "lesson_card", Some(Slot::Right));
        ctx.data_mut(|d| {
            d.insert_temp(shown_id(Slot::Right, true), vec!["lesson_card".to_owned()]);
        });
        assert!(!was_floated(&ctx, "inspector"), "docks again in the lesson");
        // A float made in the lesson stays until the lesson ends.
        set(&ctx, "inspector", Some(Slot::Right));
        set(&ctx, "inspector", None);
        assert!(was_floated(&ctx, "inspector"));
    }

    #[test]
    fn a_dialog_floats_when_docking_by_default_is_off() {
        let mut h = Harness::new();
        let mut open = true;
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        let (canvas, dialog, _) = dialog_frame(&mut h, &mut open, vec![]);
        assert!(dialog.is_some());
        assert_eq!(slot_of(&h.ctx, "window:Dock test dialog"), None);
        assert!(canvas.right() > SCREEN.x - 1.0);
    }

    #[test]
    fn a_floated_dialog_stays_floating_until_the_layout_is_reset() {
        let mut h = Harness::new();
        set_dialogs_dock_by_default(&h.ctx, true);
        let mut open = true;
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        set(&h.ctx, "window:Dock test dialog", None);
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        assert_eq!(slot_of(&h.ctx, "window:Dock test dialog"), None);
        reset(&h.ctx);
        for _ in 0..3 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        assert_eq!(
            slot_of(&h.ctx, "window:Dock test dialog"),
            Some(Slot::Right)
        );
    }

    #[test]
    fn the_close_button_of_a_docked_dialog_closes_it() {
        let mut h = Harness::new();
        set_dialogs_dock_by_default(&h.ctx, true);
        let mut open = true;
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        let (_, dialog, _) = dialog_frame(&mut h, &mut open, vec![]);
        let pane = dialog.unwrap();
        // The close button is the right-most one in the header.
        let at = egui::pos2(pane.right() - 4.0 - BUTTON / 2.0, pane.top() + HEADER / 2.0);
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        dialog_frame(&mut h, &mut open, vec![egui::Event::PointerMoved(at)]);
        dialog_frame(&mut h, &mut open, vec![press(true)]);
        dialog_frame(&mut h, &mut open, vec![press(false)]);
        dialog_frame(&mut h, &mut open, vec![]);
        assert!(!open, "the close button closes the docked dialog");
    }

    #[test]
    fn a_folded_pane_keeps_only_its_header_and_the_one_below_moves_up() {
        let mut h = Harness::new();
        h.settle(TWO);
        set(&h.ctx, "dock_test_a", Some(Slot::Right));
        set(&h.ctx, "dock_test_b", Some(Slot::Right));
        let both = h.settle(TWO);
        set_folded(&h.ctx, "dock_test_a", true);
        let out = h.settle(TWO);
        let (a, b) = (out.panels[0].unwrap(), out.panels[1].unwrap());
        assert!(a.height() <= HEADER + 2.0, "folded pane: {a:?}");
        assert!((a.top() - out.canvas.top()).abs() < 2.0, "{a:?}");
        assert!((b.top() - a.bottom()).abs() < 2.0, "{a:?} {b:?}");
        assert!(b.top() < both.panels[1].unwrap().top() - 100.0);
        set_folded(&h.ctx, "dock_test_a", false);
        let out = h.settle(TWO);
        assert!(out.panels[0].unwrap().height() > HEADER * 3.0);
    }

    #[test]
    fn a_settings_form_can_dock_but_a_question_stays_modal() {
        assert!(!panel::MODAL_QUESTIONS_FOR_TEST.contains(&"page_form"));
        assert!(panel::MODAL_QUESTIONS_FOR_TEST.contains(&"save_changes"));
        let mut h = Harness::new();
        set_dialogs_dock_by_default(&h.ctx, true);
        let mut open = false;
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        assert_eq!(slot_of(&h.ctx, "modal:page_form"), Some(Slot::Right));
    }

    #[test]
    fn escape_closes_the_window_docked_last() {
        let mut h = Harness::new();
        set_dialogs_dock_by_default(&h.ctx, true);
        // The form of the test frame stays out of the way: the dialog is the
        // window docked last.
        set(&h.ctx, "modal:page_form", None);
        let mut open = true;
        for _ in 0..6 {
            dialog_frame(&mut h, &mut open, vec![]);
        }
        assert!(open);
        let esc = |pressed| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        dialog_frame(&mut h, &mut open, vec![esc(true), esc(false)]);
        assert!(!open, "Escape closes the docked dialog");
    }
}

#[cfg(test)]
mod long_report_tests {
    use super::*;

    #[test]
    fn a_long_report_under_a_lesson_card_folds_the_panes_before_it() {
        let ctx = egui::Context::default();
        let slot = Slot::Right;
        let before = [
            "lesson_card",
            "live_card",
            "inspector",
            "window:Electrical inputs",
        ];
        ctx.data_mut(|d| {
            let list: Vec<String> = before.iter().map(|s| (*s).to_owned()).collect();
            d.insert_temp(shown_id(slot, true), list);
        });
        // Without a lesson card docked nothing folds.
        make_room_under_lesson(&ctx, slot, "window:Standards check");
        assert!(!is_folded(&ctx, "live_card"));
        set(&ctx, "lesson_card", Some(slot));
        make_room_under_lesson(&ctx, slot, "window:Calculations");
        assert!(!is_folded(&ctx, "live_card"), "not a long report");
        make_room_under_lesson(&ctx, slot, "window:Standards check");
        for name in &before[1..] {
            assert!(is_folded(&ctx, name), "{name}");
        }
        assert!(!is_folded(&ctx, "lesson_card"));
    }

    #[test]
    fn a_form_the_step_works_in_gets_its_need_before_the_live_card_under_a_lesson_card() {
        // Card (pinned), Live (need 306), a program box just opened (need 360): the box keeps its
        // room, Live scrolls (AL-14).
        let items = [
            (4000.0, false, true),
            (306.0, false, false),
            (340.0, false, false),
        ];
        let (out, _) = pin_rule_keep(
            645.0,
            &items,
            288.0,
            &[0.0, 306.0, 360.0],
            Some(2),
            false,
            true,
            Some(2),
        );
        assert!(out[2].0 >= 220.0, "form {}", out[2].0);
        assert!(out[1].0 >= PANE_MIN_HEIGHT - 0.01, "live {}", out[1].0);
        // A step with a question gives the card more than three quarters of the slot.
        let (out, _) = pin_rule_keep(
            645.0,
            &[(4000.0, false, true), (200.0, false, false)],
            600.0,
            &[0.0, 0.0],
            None,
            false,
            true,
            None,
        );
        assert!(out[0].0 > 645.0 * PINNED_WANT_SHARE, "card {}", out[0].0);
    }

    #[test]
    fn a_pane_with_a_stated_need_does_not_ask_for_more_than_it_beside_live() {
        // Live (need 298), a Controller card with no need, a popped-out panel that asks for its
        // whole 603 pt body but needs 200: Live keeps its 298 (guard 616262).
        let items = [
            (298.0, false, false),
            (950.0, false, false),
            (603.0, false, false),
        ];
        let out = need_rule(645.0, &items, &[298.0, 0.0, 200.0]);
        assert!(out[0].0 >= 298.0 - 0.01, "live {}", out[0].0);
        assert!(out[2].0 <= 200.0 + 0.01, "panel {}", out[2].0);
        assert!(out.iter().map(|o| o.0).sum::<f32>() <= 645.0 + 0.5);
    }

    #[test]
    fn beside_the_form_a_step_works_in_the_other_panes_fold_while_the_card_wants_more() {
        // Card (wants 380), a Macros library (need 200), the Edit window just opened (need 360):
        // the library folds to its header, the card grows past its minimum (KOP-409).
        let items = [
            (4000.0, false, true),
            (300.0, false, false),
            (340.0, false, false),
        ];
        let (out, auto) = pin_rule_keep(
            645.0,
            &items,
            600.0,
            &[0.0, 200.0, 360.0],
            Some(2),
            false,
            true,
            Some(2),
        );
        assert!(auto[1] && out[1].1, "library folded");
        assert!(!out[2].1 && out[2].0 >= 200.0, "form {}", out[2].0);
        assert!(out[0].0 > PINNED_MIN, "card {}", out[0].0);
    }

    #[test]
    fn defects_keeps_room_for_faulty_device_beside_live_and_the_card() {
        // KOP-402 "Repair it": card, Live potentials (need 260), Defects (no stated need) in a
        // slot of 950 px. The step works in Defects: Faulty device and Repair stay on screen.
        let items = [
            (4000.0, false, true),
            (400.0, false, false),
            (700.0, false, false),
        ];
        {
            let (focused, card_first) = (true, false);
            let (out, _) = pin_rule_keep(
                950.0,
                &items,
                420.0,
                &[0.0, 260.0, 0.0],
                Some(2),
                focused,
                card_first,
                None,
            );
            let defects = if out[2].1 { HEADER } else { out[2].0 };
            eprintln!("card_first {card_first}: {out:?}");
            assert!(
                defects >= KEEP_PANE_WANT,
                "card_first {card_first} defects {defects}"
            );
        }
    }
}

#[cfg(test)]
mod touch_dock_tests {
    use super::*;

    #[test]
    fn a_window_dragged_by_finger_docks_where_it_lifts() {
        let ctx = egui::Context::default();
        let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let at = egui::pos2(4.0, 300.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut slot = None;
        for (stopped, events) in [
            (false, vec![egui::Event::PointerMoved(at), button(true)]),
            (true, vec![button(false), egui::Event::PointerGone]),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(canvas),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                slot = snap_zones(ui.ctx(), canvas, false, stopped);
            });
            out.textures_delta.clear();
        }
        assert_eq!(slot, Some(Slot::Left));
    }
}
