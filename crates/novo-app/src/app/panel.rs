//! The one place that decides how a floating panel behaves: roomy by default,
//! dragged by its title bar, resized from its edges and corners, and put back
//! where the person left it after a restart.
//!
//! Two shapes:
//!
//! * [`dialog`] for panels the person opens (Parts, Standards, Bench output):
//!   a window that keeps clear of the screen edge and never starts smaller
//!   than its content needs.
//! * [`Panel`] for panels that sit on the canvas (the inspectors, the lesson
//!   card, the 3D toolbar): the same window, placed beside the canvas edge
//!   until the person moves it, then left where they put it.
//!
//! Position and size are egui's own area memory, which eframe saves with the
//! settings. "Reset panel layout" (`view.reset_panels`) clears it and the
//! moved marks below.

use std::collections::BTreeMap;

use eframe::egui;

/// Gap between a panel and the canvas edge.
pub(super) const MARGIN: f32 = 12.0;
/// Space kept above a panel for the top bar, and below it for the status bar.
const TOP: f32 = 48.0;
const BOTTOM: f32 = 60.0;
/// What a window's title bar and frame take from its `max_height`.
const TITLE_ROOM: f32 = 40.0;
/// The narrowest a panel can be dragged to.
const MIN_WIDTH: f32 = 260.0;
/// The shortest a panel can be dragged to.
const MIN_HEIGHT: f32 = 120.0;
/// A panel the person opens starts at least this wide.
const DIALOG_MIN_WIDTH: f32 = 380.0;
/// A dialog or modal cannot be dragged shorter than this (clamped to the
/// window): its title, a full content row and the footer buttons stay in view.
const DIALOG_MIN_HEIGHT: f32 = 240.0;
/// The status bar along the bottom edge: a dialog is kept above it.
const STATUS_BAR: f32 = 26.0;
/// Width of the card that parks in the bottom right corner (the lesson card).
pub(super) const CORNER_CARD_WIDTH: f32 = 316.0;

/// Which end of the canvas a panel starts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
    BottomLeft,
    BottomRight,
}

/// The egui id of the panel named `name`, for code that asks where it is.
pub(super) fn id(name: &str) -> egui::Id {
    egui::Id::new(("panel", name))
}

fn bare_id() -> egui::Id {
    egui::Id::new("panels_bare")
}

/// While set, panels and dialogs are not drawn: a pane of a split view that
/// does not have the focus shows its view and no floating cards (app/split).
pub(super) fn set_bare(ctx: &egui::Context, bare: bool) {
    ctx.data_mut(|d| d.insert_temp(bare_id(), bare));
}

pub(super) fn is_bare(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(bare_id()).unwrap_or(false))
}

/// A panel on the canvas: where it starts, how big, and what it is called.
/// The title bar is the handle for dragging; the id keeps the position
/// between runs.
pub(super) struct Panel {
    id: &'static str,
    title: String,
    canvas: egui::Rect,
    side: Side,
    width: f32,
    collapsible: bool,
    scroll_bar: bool,
    top: f32,
    bottom: f32,
    height: Option<f32>,
    fit: bool,
    scroll: bool,
    title_bar: bool,
    above_card: bool,
    flyout: bool,
    low: bool,
    own_scroll: bool,
    closable: bool,
    dockable: bool,
    dock_by_default: bool,
}

impl Panel {
    pub(super) fn new(
        id: &'static str,
        title: impl Into<String>,
        canvas: egui::Rect,
        side: Side,
        width: f32,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            canvas,
            side,
            width,
            collapsible: true,
            scroll_bar: false,
            top: TOP,
            bottom: 0.0,
            height: None,
            fit: false,
            scroll: false,
            title_bar: true,
            above_card: false,
            flyout: false,
            low: false,
            own_scroll: false,
            closable: false,
            dockable: false,
            dock_by_default: false,
        }
    }

    /// Gives the window a close button in its title bar. The click is read
    /// with [`take_closed`]; the panel itself stays until the caller stops
    /// showing it.
    pub(super) fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// The panel can be docked at the left, the right or the bottom of the
    /// canvas: two buttons in its title bar, and snap zones while it is
    /// dragged (see `panel_dock`). A card that fits its content floats at its
    /// own size and fills its strip once docked. Not for cards that have no
    /// title bar.
    /// A dockable panel opens docked in the right strip until the person floats it:
    /// the default belongs to the dock, not to each panel.
    pub(super) fn dockable(mut self) -> Self {
        self.dockable = true;
        self.dock_by_default = true;
        self
    }

    /// Opens docked in the right strip until the person floats it (the app
    /// turns default docking on at start, as for command windows). For cards
    /// that are always present, so that nothing floats over the canvas.
    pub(super) fn dock_by_default(mut self) -> Self {
        self.dock_by_default = true;
        self
    }

    /// Starts this far below the canvas top instead of under the top bar.
    pub(super) fn top(mut self, offset: f32) -> Self {
        self.top = offset;
        self
    }

    /// Keeps this much of the canvas bottom free (another panel lives there),
    /// so the panel starts no taller than the rest.
    pub(super) fn bottom_room(mut self, room: f32) -> Self {
        self.bottom = room;
        self
    }

    /// Starts this tall (capped to the canvas). egui's own default is 420 for
    /// any window, however little it holds.
    pub(super) fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// As tall and wide as its content (up to the canvas) instead of
    /// resizable: for toolbars and cards. It can still be dragged.
    pub(super) fn fit(mut self) -> Self {
        self.fit = true;
        self
    }

    /// A fitted panel whose content can outgrow the canvas scrolls instead of
    /// being cut at the bottom (cards with a list of unknown length).
    pub(super) fn scrolls(mut self) -> Self {
        self.scroll = true;
        self
    }

    /// No title bar (a card without one cannot be docked). No card in the app
    /// uses it any more: every chip and card has a title bar and docks.
    #[cfg(test)]
    pub(super) fn bare(mut self) -> Self {
        self.title_bar = false;
        self
    }

    /// Starts clear of a card in the bottom right corner (the lesson card)
    /// instead of under it: for the panels that open on every selection.
    pub(super) fn above_card(mut self) -> Self {
        self.above_card = true;
        self
    }

    /// This panel is the outline flyout itself: it does not start beside it.
    pub(super) fn flyout(mut self) -> Self {
        self.flyout = true;
        self
    }

    /// May reach down to the canvas's bottom edge instead of stopping above
    /// the status bar's room: for a tall list (the navigator).
    pub(super) fn reach_bottom(mut self) -> Self {
        self.low = true;
        self
    }

    /// The content scrolls itself (a list with its own scroll area), so the
    /// window does not add one around it.
    pub(super) fn own_scroll(mut self) -> Self {
        self.own_scroll = true;
        self
    }

    /// A panel that cannot be rolled up to its title.
    pub(super) fn fixed_open(mut self) -> Self {
        self.collapsible = false;
        self
    }

    /// The scroll bar is always drawn, so a form that continues below the
    /// fold shows that there is more.
    pub(super) fn scroll_bar_always(mut self) -> Self {
        self.scroll_bar = true;
        self
    }

    /// The corner the panel hangs from and where that corner starts: against
    /// its side of the canvas, so the panel's own size never matters.
    fn start(&self, ctx: &egui::Context, flyout: f32) -> (egui::Align2, egui::Pos2) {
        let top = self.canvas.top() + self.top;
        let bottom = self.canvas.bottom() - BOTTOM - MARGIN;
        let left = self.canvas.left() + MARGIN + flyout;
        let right = self
            .canvas
            .right()
            .min(super::panel_dock::right_strip_left(ctx).unwrap_or(f32::MAX))
            - MARGIN;
        match self.side {
            Side::Left => (egui::Align2::LEFT_TOP, egui::pos2(left, top)),
            Side::Right => (egui::Align2::RIGHT_TOP, egui::pos2(right, top)),
            Side::BottomLeft => (egui::Align2::LEFT_BOTTOM, egui::pos2(left, bottom)),
            Side::BottomRight => (egui::Align2::RIGHT_BOTTOM, egui::pos2(right, bottom)),
        }
    }

    /// Shows the panel; the body scrolls only when the panel is shorter than
    /// its content. Returns what `add` returned, and None while rolled up.
    pub(super) fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<egui::InnerResponse<Option<R>>> {
        if is_bare(ctx) {
            return None;
        }
        let id = id(self.id);
        note_seen(ctx, self.id);
        // Cards that have no title bar or are flyouts cannot be docked,
        // whatever was asked for.
        let dockable = self.dockable && self.title_bar && !self.flyout;
        if dockable
            && self.dock_by_default
            && super::panel_dock::slot_of(ctx, self.id).is_none()
            && docks_by_default(ctx, self.id)
        {
            super::panel_dock::set(ctx, self.id, Some(super::panel_dock::Slot::Right));
        }
        // Docked: a pane of its slot, not a window.
        if dockable && let Some(slot) = super::panel_dock::slot_of(ctx, self.id) {
            // A body that scrolls itself cannot tell the pane how tall it wants to be:
            // it asks for the slot, and the stack shares the room.
            if self.own_scroll {
                super::panel_dock::open_tall(ctx, self.id);
            }
            return super::panel_dock::show_docked(
                ctx,
                id,
                self.id,
                &self.title,
                slot,
                super::panel_dock::PaneOptions {
                    closable: self.closable,
                    float_tip: "Float this panel",
                    scrolls: !self.own_scroll,
                },
                add,
            );
        }
        let add = |ui: &mut egui::Ui| super::window_help::scope(ctx, self.id, || add(ui));
        // A layout preset that was just opened puts the panel where that
        // layout left it, or back at its side when the layout never moved it.
        let taken = take_place(ctx, id);
        let placed = match taken {
            Some(Some(at)) => {
                mark_moved(ctx, id);
                Some(egui::pos2(at[0] as f32, at[1] as f32))
            }
            Some(None) => {
                clear_moved(ctx, id);
                None
            }
            None => None,
        };
        // A double click on the title bar maximises the panel to its canvas,
        // and back. A card that fits its content has nothing to maximise.
        let maximise = (self.title_bar && !self.fit)
            .then(|| maximise_step(ctx, id, self.canvas.shrink(MARGIN), self.collapsible))
            .flatten();
        let placed = match maximise {
            Some(target) => {
                mark_moved(ctx, id);
                Some(target.min)
            }
            None => placed,
        };
        let moved = is_moved(ctx, id);
        // The outline flyout (Pages, Issues) hangs over the left edge of the
        // canvas; a panel on that side starts beside it, not under it.
        let flyout = if moved || self.flyout {
            0.0
        } else {
            reserved_left(ctx)
        };
        let (pivot, start) = self.start(ctx, flyout);
        // A panel that has not been moved never covers the selection (window
        // framework v2 rule): it steps aside, and stays on the canvas.
        let start = if moved || self.flyout {
            start
        } else {
            clear_of_selection(ctx, id, self.canvas, pivot, start)
        };
        // A panel hanging from the right edge stays clear of a card in the
        // bottom right corner, unless the person has moved it.
        let mut corner = if self.above_card && self.side == Side::Right && !moved {
            reserved_bottom_right(ctx)
        } else {
            0.0
        };
        let below = if self.low { MARGIN } else { BOTTOM };
        // In a small window a lesson card can be nearly as tall as the canvas: above it the panel
        // had room for two fields and still lay on the card's buttons. It stands beside it then.
        let above = self.canvas.height() - self.top - below - self.bottom - corner;
        let room_beside = self.canvas.width() >= CORNER_CARD_WIDTH + self.width + 3.0 * MARGIN;
        let mut start = start;
        if corner > 0.0 && above < MIN_HEIGHT_ABOVE_CARD && room_beside {
            corner = 0.0;
            start.x = start
                .x
                .min(self.canvas.max.x - CORNER_CARD_WIDTH - 2.0 * MARGIN);
        }
        let max_height = if is_maximised(ctx, id) {
            self.canvas.height() - 2.0 * MARGIN
        } else {
            (self.canvas.height() - self.top - below - self.bottom - corner).max(MIN_HEIGHT)
        };
        // The "?" of a window sits at the right of the title bar, over the
        // centred title: trailing em spaces move the text clear of it.
        let title = title_clear_of_help(
            &self.title,
            super::window_help::text(ctx, self.id).is_some(),
        );
        let mut window = egui::Window::new(&title)
            .id(id)
            .order(egui::Order::Middle)
            .resizable(!self.fit)
            .collapsible(self.collapsible)
            .title_bar(self.title_bar)
            .default_width(self.width)
            .min_width(MIN_WIDTH.min(self.width))
            .min_height(MIN_HEIGHT.min(max_height))
            .max_height(max_height)
            .scroll([false, !self.fit && !self.own_scroll]);
        if self.fit {
            // Without resizing the width is the content's; wrapped rows wrap here.
            window = window.max_width(self.width);
        }
        if let Some(h) = self.height {
            window = window.default_height(h.min(max_height));
            // A card in the corner changes height from step to step. A panel
            // that was squeezed above a tall card keeps that small size in
            // egui's memory; when the room changes it is brought back to the
            // height it was made for, as far as the room allows. A person's
            // own resizing stays until then.
            let key = id.with("corner_seen");
            let seen: Option<f32> = ctx.data(|d| d.get_temp(key));
            ctx.data_mut(|d| d.insert_temp(key, corner));
            if seen.is_some_and(|c| (c - corner).abs() > 0.5) && !self.fit {
                window = window.min_height(h.min(max_height));
            }
        }
        if !self.fit && size_reset_due(ctx, id) {
            let h = self.height.unwrap_or(420.0).min(max_height);
            window = window.fixed_size([self.width, h]);
        }
        if let Some(target) = maximise {
            window = window.fixed_size(target.size());
        }
        // Placed by us until the first drag (egui would shift a tall window
        // up while it is still sizing); kept on the canvas once it is dragged.
        window = if moved {
            let window = window
                .constrain_to(self.canvas)
                .constrain(maximise.is_none());
            // egui keeps the position of the corner the window hangs from. A
            // panel at the right or bottom edge hung from that corner until
            // the person dragged it; from then on it hangs from its top left.
            // The kept point is turned into that corner once the drag is over
            // (switching in the middle of it made the panel jump by its own
            // size).
            let state = egui::AreaState::load(ctx, id);
            let dragging = ctx.input(|i| i.pointer.any_down());
            match (placed, state) {
                (Some(at), _) => window.pivot(egui::Align2::LEFT_TOP).current_pos(at),
                (None, Some(state)) if dragging => window.pivot(state.pivot),
                (None, Some(state)) if state.pivot != egui::Align2::LEFT_TOP => window
                    .pivot(egui::Align2::LEFT_TOP)
                    .current_pos(state.left_top_pos()),
                (None, _) => window.pivot(egui::Align2::LEFT_TOP),
            }
        } else {
            window.constrain(false).pivot(pivot).current_pos(start)
        };
        // A window dragged by its title bar keeps the position it had before
        // the frame and ignores the one given here. For the one frame that a
        // layout places it, or that its side of the canvas has moved (a strip
        // appeared above the view), it may be dragged from anywhere, which
        // makes the position given here count (not while a button is down: that may
        // be the person dragging it).
        let drifted = !moved
            && !ctx.input(|i| i.pointer.any_down())
            && ctx
                .memory(|m| m.area_rect(id))
                .is_some_and(|r| corner_of(r, pivot).distance(start) > 1.0);
        if taken.is_some() || drifted || maximise.is_some() {
            window = window.drag_area(egui::containers::WindowDrag::Anywhere);
        }
        // The window's own scroll area has no bar setting, so a solid
        // (non-floating) bar is asked for through the style while it is built.
        let before = self.scroll_bar.then(|| ctx.global_style().spacing.scroll);
        if self.scroll_bar {
            ctx.global_style_mut(|st| st.spacing.scroll = egui::style::ScrollStyle::solid());
        }
        let scrolls = self.fit && self.scroll;
        if scrolls {
            // egui would offer a card only its 420 default; the scroll area below
            // shrinks it back to its content.
            window = window.default_height(max_height);
        }
        let bare = !self.title_bar;
        let mut open = true;
        if self.closable {
            window = window.open(&mut open);
        }
        let shown = window.show(ctx, |ui| {
            if bare {
                // Dragged by its body: a label that can be selected would take
                // the drag for itself and the card would not move from its text.
                ui.style_mut().interaction.selectable_labels = false;
            }
            if scrolls {
                // The card is as tall as its content up to the canvas, then scrolls
                // (the window's own scroll area would start at egui's 420 default).
                egui::ScrollArea::vertical()
                    .max_height((max_height - TITLE_ROOM).max(MIN_HEIGHT))
                    .auto_shrink([true, true])
                    .show(ui, add)
                    .inner
            } else {
                add(ui)
            }
        });
        if let Some(scroll) = before {
            ctx.global_style_mut(|st| st.spacing.scroll = scroll);
        }
        if self.closable && !open {
            ctx.data_mut(|d| d.insert_temp(id.with("closed"), true));
        }
        // Only a drag in which the pointer moved counts: a click on a button
        // inside it presses on the window too, and that must not pin it
        // where it was (it would stop following its side of the canvas).
        // With a title bar, egui moves a window by the response of its title
        // (the id `__title_click` under the window's id, an egui internal that
        // 0.36 does not export), not by the area's own response; the
        // `a_dragged_panel_stays_until_the_layout_is_reset` test fails if an
        // egui update renames it.
        let grabbed = shown.as_ref().is_some_and(|r| r.response.dragged())
            || ctx
                .read_response(id.with("__title_click"))
                .is_some_and(|r| r.dragged());
        let pulled = shown.is_some()
            && grabbed
            && ctx.input(|i| {
                i.pointer
                    .press_origin()
                    .zip(i.pointer.latest_pos())
                    .is_some_and(|(from, to)| from.distance(to) > 1.0)
            });
        if pulled {
            mark_moved(ctx, id);
        }
        if dockable && shown.is_some() {
            // The title bar buttons dock it at once; a drag that ends over a
            // snap zone docks it there.
            let stopped = ctx
                .read_response(id.with("__title_click"))
                .is_some_and(|r| r.drag_stopped());
            let slot = super::panel_dock::title_buttons(ctx, id, self.id, egui::Order::Middle)
                .or_else(|| super::panel_dock::snap_zones(ctx, self.canvas, pulled, stopped));
            if let Some(slot) = slot {
                super::panel_dock::set(ctx, self.id, Some(slot));
            }
        }
        shown
    }
}

/// `start` shifted by what the framework rules ask of the panel: out from under
/// the selection, and back onto the canvas. Judged on where the panel would be
/// at `start`, never where it was last drawn: a panel that had stepped aside no
/// longer overlapped, stepped back, and flickered between the two (B5-91).
fn clear_of_selection(
    ctx: &egui::Context,
    id: egui::Id,
    canvas: egui::Rect,
    pivot: egui::Align2,
    start: egui::Pos2,
) -> egui::Pos2 {
    let (Some(selection), Some(last)) = (
        super::window2::selection::get(ctx),
        ctx.memory(|m| m.area_rect(id)),
    ) else {
        return start;
    };
    let size = last.size();
    let home = egui::Rect::from_min_size(
        egui::pos2(
            start.x - size.x * pivot.x().to_factor(),
            start.y - size.y * pivot.y().to_factor(),
        ),
        size,
    );
    let aside = super::window2::rules::avoid_selection(home, selection, canvas);
    let kept = super::window2::rules::keep_on_screen(aside, canvas);
    if kept.size() != size {
        return start;
    }
    start + (kept.min - home.min)
}

/// With less room than this above a parked lesson card, a panel stands beside the card instead.
const MIN_HEIGHT_ABOVE_CARD: f32 = 260.0;

/// A window narrower than this does not dock its always-present cards by
/// default: the strip would take too much of the picture.
pub(super) const DOCK_BY_DEFAULT_FROM: f32 = 1100.0;

/// Whether a panel that docks by default goes to a dock column when it opens. Beside a docked
/// lesson card the column is already there, so a small window docks too: floating, the Inspector
/// covered the drawing the step works in (B7-318, PC2-300).
fn docks_by_default(ctx: &egui::Context, name: &str) -> bool {
    (ctx.content_rect().width() >= DOCK_BY_DEFAULT_FROM
        || super::panel_dock::lesson_card_shown(ctx))
        && super::panel_dock::dialogs_dock_by_default(ctx)
        && !super::panel_dock::was_floated(ctx, name)
}

/// Whether the dockable, docking by default panel `name` stands (or will stand) in a dock
/// column, where it takes no room from the canvas it would otherwise float over.
pub(super) fn stands_docked(ctx: &egui::Context, name: &str) -> bool {
    super::panel_dock::slot_of(ctx, name).is_some() || docks_by_default(ctx, name)
}

/// `title` with room for the "?" icon at the right of the title bar when the
/// window has help (the title is centred, so the pad shifts it left).
fn title_clear_of_help(title: &str, has_help: bool) -> String {
    if has_help {
        format!("{title}\u{2003}\u{2003}\u{2003}\u{2003}")
    } else {
        title.to_owned()
    }
}

/// A card without a title bar (the tool dock, the 3D tool cards): it sits at
/// `at` until the person drags it by its background, then stays where they
/// put it, kept on the canvas. Like [`Panel`], View > Reset panel layout
/// and the layout presets know it by `name`.
pub(super) struct Float {
    name: &'static str,
    canvas: egui::Rect,
    pivot: egui::Align2,
    at: egui::Pos2,
    order: egui::Order,
    /// The title of the pane it docks as: the strip opens docked in the
    /// right strip (see [`Float::dock`]).
    dock: Option<&'static str>,
}

impl Float {
    /// `pivot` is the corner of the card that sits at `at`.
    pub(super) fn new(
        name: &'static str,
        canvas: egui::Rect,
        pivot: egui::Align2,
        at: egui::Pos2,
    ) -> Self {
        Self {
            name,
            canvas,
            pivot,
            at,
            order: egui::Order::Middle,
            dock: None,
        }
    }

    /// The card is a pane when docked, with this title: it opens docked in
    /// the right strip (folds, floats, moves to another edge) until the
    /// person floats it, so a tool strip does not float over the canvas.
    pub(super) fn dock(mut self, title: &'static str) -> Self {
        self.dock = Some(title);
        self
    }

    /// Above the other cards, for a strip that must stay in reach.
    pub(super) fn foreground(mut self) -> Self {
        self.order = egui::Order::Foreground;
        self
    }

    pub(super) fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<R> {
        if is_bare(ctx) {
            return None;
        }
        let id = id(self.name);
        note_seen(ctx, self.name);
        if let Some(title) = self.dock {
            if super::panel_dock::dialogs_dock_by_default(ctx)
                && super::panel_dock::slot_of(ctx, self.name).is_none()
                && !super::panel_dock::was_floated(ctx, self.name)
            {
                super::panel_dock::set(ctx, self.name, Some(super::panel_dock::Slot::Right));
            }
            if let Some(slot) = super::panel_dock::slot_of(ctx, self.name) {
                return super::panel_dock::show_docked(
                    ctx,
                    id,
                    self.name,
                    title,
                    slot,
                    super::panel_dock::PaneOptions {
                        closable: false,
                        float_tip: "Float this panel",
                        scrolls: true,
                    },
                    add,
                )
                .and_then(|r| r.inner);
            }
        }
        match take_place(ctx, id) {
            Some(Some(at)) => {
                mark_moved(ctx, id);
                set_float_pos(ctx, id, egui::pos2(at[0] as f32, at[1] as f32));
            }
            Some(None) => clear_moved(ctx, id),
            None => {}
        }
        let last = ctx.memory(|m| m.area_rect(id));
        // Where the card is drawn: its place at the side until it has been
        // dragged, then wherever it was dropped, kept on the canvas. Every
        // frame says where, so the card never drifts.
        let (pivot, at) = match float_pos(ctx, id).filter(|_| is_moved(ctx, id)) {
            Some(pos) => {
                let size = last.map_or(egui::Vec2::ZERO, |r| r.size());
                let max = (self.canvas.max - size).max(self.canvas.min);
                (egui::Align2::LEFT_TOP, pos.clamp(self.canvas.min, max))
            }
            None => (self.pivot, self.at),
        };
        let shown = egui::Area::new(id)
            .order(self.order)
            .pivot(pivot)
            .fixed_pos(at)
            .show(ctx, |ui| {
                // The card's background is the handle. It is made before the
                // content, which comes on top of it, so buttons and fields
                // inside still answer the pointer.
                let grip = last.map(|r| ui.interact(r, id.with("grip"), egui::Sense::drag()));
                let inner = add(ui);
                (inner, grip)
            });
        let (inner, grip) = shown.inner;
        // A press on the card is "dragged" from the first moment; it moves
        // the card only once the pointer moves.
        let delta = ctx.input(|i| i.pointer.delta());
        if let Some(grip) = grip
            && grip.dragged()
            && delta != egui::Vec2::ZERO
            && let Some(rect) = last
        {
            let base = float_pos(ctx, id)
                .filter(|_| is_moved(ctx, id))
                .unwrap_or(rect.min);
            let max = (self.canvas.max - rect.size()).max(self.canvas.min);
            set_float_pos(ctx, id, (base + delta).clamp(self.canvas.min, max));
            mark_moved(ctx, id);
        }
        Some(inner)
    }
}

fn float_pos_id(id: egui::Id) -> egui::Id {
    id.with("float_pos")
}

fn float_pos(ctx: &egui::Context, id: egui::Id) -> Option<egui::Pos2> {
    ctx.data_mut(|d| d.get_persisted::<[f32; 2]>(float_pos_id(id)))
        .map(|p| egui::pos2(p[0], p[1]))
}

fn set_float_pos(ctx: &egui::Context, id: egui::Id, pos: egui::Pos2) {
    ctx.data_mut(|d| d.insert_persisted(float_pos_id(id), [pos.x, pos.y]));
}

/// Whether the close button of the panel `name` (a [`Panel::closable`] one)
/// was clicked since the last call.
pub(super) fn take_closed(ctx: &egui::Context, name: &str) -> bool {
    let key = id(name).with("closed");
    ctx.data_mut(|d| d.remove_temp::<bool>(key))
        .unwrap_or(false)
}

/// The point of `rect` that `pivot` names: the corner a panel hangs from.
fn corner_of(rect: egui::Rect, pivot: egui::Align2) -> egui::Pos2 {
    egui::pos2(
        rect.min.x + pivot.x().to_factor() * rect.width(),
        rect.min.y + pivot.y().to_factor() * rect.height(),
    )
}

/// How much a dialog's default size grows on a screen wider than the 1366
/// points its sizes were drawn for: in proportion, up to 1.5 times, so a
/// large screen shows more of a table or form instead of scrolling it.
pub(super) fn grow(screen_width: f32) -> f32 {
    (screen_width / 1366.0).clamp(1.0, 1.5)
}

/// A window the person opens from a command: movable by its title bar,
/// resizable, kept on screen and never shorter than a usable minimum.
/// `size` is the default (a height of 0 fits the content); once the person
/// resizes it that is remembered.
pub(super) fn dialog<'a>(
    ctx: &egui::Context,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
) -> Dialog<'a> {
    let title = title.into();
    let name = format!("window:{}", title.text());
    let plain_title = title.text().to_owned();
    let default_id = egui::Id::new(Some(title.text()));
    let wide = size[0] > WIDE_DIALOG;
    let window = dialog_window(ctx, title, size);
    Dialog {
        ctx: ctx.clone(),
        window,
        name,
        title: plain_title,
        id: default_id,
        open: None,
        scrolls: true,
        floats: wide,
        tall: size[1] >= 1000.0,
        order: egui::Order::Middle,
    }
}

/// Wide windows that keep floating beside a lesson card: docked under it they hide what the
/// step asks about (R2B36-1/2, R2B37-7: the Bench output window).
const FLOATS_BESIDE_A_LESSON: &[&str] = &["window:Bench output"];

/// The windows that ask something and must be answered before anything else
/// happens: they stay modal and have no dock buttons.
const MODAL_QUESTIONS: &[&str] = &[
    "save_changes",
    "outline_confirm",
    "restore_ask",
    "handover_ask",
    "issue_revision",
    "recovery",
    "crash_report",
    "pin_offer",
    "company_pin_offer",
    "addon_install_prompt",
    "about",
    "about_numbers",
    "site_generate_job",
];

#[cfg(test)]
pub(super) const MODAL_QUESTIONS_FOR_TEST: &[&str] = MODAL_QUESTIONS;

/// Dialogs wider than this open as floating windows; narrower ones dock at
/// the right edge when they open (the strip is at most 520 points wide).
const WIDE_DIALOG: f32 = 640.0;

/// A window the person opens from a command (see [`dialog`]): it docks as a
/// pane at the right edge when it opens (unless it is a wide one), folds up,
/// and can be floated or sent to the left or bottom edge with the buttons in
/// its title bar. Built like an `egui::Window`: the same calls, in the same
/// order, then `show`.
pub(super) struct Dialog<'a> {
    ctx: egui::Context,
    window: egui::Window<'a>,
    /// The name the dock list and the fold state know it by.
    name: String,
    title: String,
    /// The window's id (egui's, from the title unless `id` set another).
    id: egui::Id,
    open: Option<&'a mut bool>,
    scrolls: bool,
    /// A window that opens floating (wide ones, or `floating`).
    floats: bool,
    /// Asked for "as tall as the screen allows": docked, it opens that tall
    /// instead of at the default pane height.
    tall: bool,
    /// The layer it floats on: the title bar buttons (?, dock) are painted on the same one.
    order: egui::Order,
}

impl<'a> Dialog<'a> {
    /// Docked, this window opens as tall as its slot (a window whose buttons sit
    /// below a list: at the default pane height they were cut off and unreachable).
    /// Floating, it keeps the size it was asked for.
    pub(super) fn tall(mut self) -> Self {
        self.tall = true;
        self
    }

    pub(super) fn id(mut self, id: egui::Id) -> Self {
        self.id = id;
        // A window with an id of its own keeps its dock place when its title
        // changes (counts, names); one without is known by its title.
        self.name = format!("window:{id:?}");
        // Escape finds the window by this id ([`esc`] is handed to `open` after this).
        self.window = self.window.id(keep_id(&self.ctx, id));
        self
    }

    pub(super) fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    pub(super) fn default_pos(mut self, pos: impl Into<egui::Pos2>) -> Self {
        self.window = self.window.default_pos(pos);
        self
    }

    pub(super) fn scroll(mut self, scroll: impl Into<egui::Vec2b>) -> Self {
        let scroll = scroll.into();
        self.scrolls = scroll.y;
        self.window = self.window.scroll(scroll);
        self
    }

    /// Which layer it floats on; a window drawn above the live view's marks
    /// stays a floating one (a pane cannot be above the canvas marks).
    pub(super) fn order(mut self, order: egui::Order) -> Self {
        self.window = self.window.order(order);
        self.order = order;
        self.floats = true;
        self
    }

    /// Opens floating, not docked; the buttons in the title bar still dock it.
    pub(super) fn floating(mut self) -> Self {
        self.floats = true;
        self
    }

    pub(super) fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<egui::InnerResponse<Option<R>>> {
        let Dialog {
            ctx: _,
            window,
            name,
            title,
            id,
            open,
            scrolls,
            floats,
            tall,
            order,
        } = self;
        let pane_id = self::id(&name);
        // A wide window that opens while a lesson runs docks beside the card too: floating, it
        // covers the card or the drawing the step points at (Safety functions, Calculations).
        if (!floats
            || (super::panel_dock::lesson_card_shown(ctx)
                && !FLOATS_BESIDE_A_LESSON.contains(&name.as_str())))
            && super::panel_dock::dialogs_dock_by_default(ctx)
            && super::panel_dock::slot_of(ctx, &name).is_none()
            && !super::panel_dock::was_floated(ctx, &name)
        {
            super::panel_dock::set(ctx, &name, Some(super::panel_dock::Slot::Right));
        }
        if let Some(slot) = super::panel_dock::slot_of(ctx, &name) {
            if tall {
                super::panel_dock::open_tall(ctx, &name);
            }
            let shown = super::panel_dock::show_docked(
                ctx,
                pane_id,
                &name,
                &title,
                slot,
                super::panel_dock::PaneOptions {
                    closable: open.is_some(),
                    float_tip: "Float this window",
                    scrolls,
                },
                add,
            );
            // Escape closes the window docked last, like it closes the
            // floating one on top (not while a text field has the keyboard).
            let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape))
                && !ctx.egui_wants_keyboard_input()
                && !novo_theme::widgets::popup_owns_escape(ctx)
                && !popup_was_open_at_frame_start(ctx)
                && super::panel_dock::last_window(ctx).as_deref() == Some(name.as_str());
            if (take_closed(ctx, &name) || escape)
                && let Some(open) = open
            {
                *open = false;
            }
            return shown;
        }
        let window = match open {
            Some(open) => window.open(open),
            None => window,
        };
        let shown = window.show(ctx, |ui| super::window_help::scope(ctx, &name, || add(ui)));
        if shown.is_some() {
            dock_controls(ctx, id, &name, order);
        }
        shown
    }
}

/// Whether the [`dialog`] titled `title` is a pane of the dock rather than a floating window.
pub(super) fn is_docked(ctx: &egui::Context, title: &str) -> bool {
    super::panel_dock::slot_of(ctx, &format!("window:{title}")).is_some()
}

/// The dock buttons in the title bar of a floating window and the snap zones
/// that light up while it is dragged; docks the window `name` (whose egui id
/// is `id`, on the layer `order`) where the person sends it.
fn dock_controls(ctx: &egui::Context, id: egui::Id, name: &str, order: egui::Order) {
    let title_click = ctx.read_response(id.with("__title_click"));
    let pulled = title_click.as_ref().is_some_and(|r| r.dragged())
        && ctx.input(|i| {
            i.pointer
                .press_origin()
                .zip(i.pointer.latest_pos())
                .is_some_and(|(from, to)| from.distance(to) > 1.0)
        });
    let stopped = title_click.is_some_and(|r| r.drag_stopped());
    let screen = ctx.content_rect();
    let canvas = egui::Rect::from_min_max(
        egui::pos2(screen.min.x, screen.min.y + TOP),
        egui::pos2(screen.max.x, screen.max.y - STATUS_BAR),
    );
    let slot = super::panel_dock::title_buttons(ctx, id, name, order)
        .or_else(|| super::panel_dock::snap_zones(ctx, canvas, pulled, stopped));
    if let Some(slot) = slot {
        super::panel_dock::set(ctx, name, Some(slot));
    }
}

/// Beside a lesson card a dialog keeps a little more clear of it: the ring that points at the
/// dialog reaches past its edge and lay over the card's Back and Do it for me (PC2-18).
fn ring_room(ctx: &egui::Context) -> f32 {
    if super::panel_dock::lesson_card_shown(ctx) {
        10.0
    } else {
        0.0
    }
}

fn dialog_window<'a>(
    ctx: &egui::Context,
    title: egui::WidgetText,
    size: [f32; 2],
) -> egui::Window<'a> {
    // egui derives the window's id from `Some(title text)`; `esc` reads it
    // back. The test `escape_closes_the_dialog_on_top` catches a change.
    ctx.data_mut(|d| d.insert_temp(pending_id(), egui::Id::new(Some(title.text()))));
    let full = ctx.content_rect().shrink(MARGIN);
    let size = [size[0] * grow(full.width()), size[1] * grow(full.width())];
    let mut screen = full;
    // A dialog stays left of the parked corner card, so it does not open over
    // the card (Protection at 1366 covered it); one too wide for that is
    // capped at what is left of the screen.
    if reserved_bottom_right(ctx) > 0.0 {
        screen.max.x = (full.max.x - CORNER_CARD_WIDTH - MARGIN).max(full.min.x + DIALOG_MIN_WIDTH);
    }
    // Docked panes along the right (a lesson's Learn card among them) are a strip of the
    // window: a dialog opens beside it, not over it (Assembly at 1366 and Parts at 1920
    // covered the docked card and its Next button).
    if let Some(strip) = super::panel_dock::right_strip_left(ctx) {
        screen.max.x = screen
            .max
            .x
            .min(strip - MARGIN - ring_room(ctx))
            .max(screen.min.x + DIALOG_MIN_WIDTH);
    }
    // While the outline flyout (Pages, Issues) is open the dialog is kept
    // beside it, so the flyout does not cut off the dialog's left edge.
    screen.min.x = (screen.min.x + reserved_left(ctx) + reserved_dock(ctx))
        .max(reserved_bottom_left(ctx))
        .min(screen.max.x - DIALOG_MIN_WIDTH);
    // The tool rail at the left edge is a panel of its own: a dialog opens
    // beside it, not over its buttons (Parts at 1366 covered the rail).
    screen.min.x = screen
        .min
        .x
        .max(reserved_rail(ctx) + MARGIN)
        .min(screen.max.x - DIALOG_MIN_WIDTH);
    let width = size[0].max(DIALOG_MIN_WIDTH).min(screen.width());
    let window_title = title.text().to_owned();
    // Every dialog stays under the top bar (menu, workspaces): EMC check, Protection,
    // Factory builder and others opened over the menu names (PW-C-055).
    let top = super::TOP_BAR
        .max(screen.min.y)
        .min(screen.max.y - DIALOG_MIN_HEIGHT);
    let limits = egui::Rect::from_min_max(
        egui::pos2(screen.min.x, top),
        egui::pos2(
            screen.max.x,
            (screen.max.y - STATUS_BAR).max(screen.min.y + DIALOG_MIN_HEIGHT),
        ),
    );
    // Maximised by the person it takes the whole window, the top bar included.
    let whole = egui::Rect::from_min_max(screen.min, limits.max);
    let window = egui::Window::new(title)
        .resizable(true)
        .collapsible(true)
        .min_width(DIALOG_MIN_WIDTH.min(width))
        .min_height(DIALOG_MIN_HEIGHT.min((screen.height() - TOP - BOTTOM).max(MIN_HEIGHT)))
        .max_height((screen.height() - TOP - BOTTOM).max(MIN_HEIGHT))
        // Kept above the status bar (BOTTOM already leaves its room in the
        // height of a window that starts at the top).
        .constrain_to(limits)
        .scroll([false, true]);
    // A height of 0 means "as tall as the content", up to the screen (egui
    // starts a window at 420 and grows it to fit what is inside).
    let reset = size_reset_due(ctx, egui::Id::new(Some(window_title.clone())));
    let height = if size[1] > 0.0 {
        size[1].min((screen.height() - TOP).max(MIN_HEIGHT))
    } else {
        420.0_f32.min((screen.height() - TOP).max(MIN_HEIGHT))
    };
    let window = if reset {
        window.fixed_size([width, height])
    } else if size[1] > 0.0 {
        window.default_size([width, height])
    } else {
        window.default_width(width)
    };
    // A double click on the title bar maximises the dialog to the window,
    // and back; a maximised dialog may be as tall as the window.
    let wid = egui::Id::new(Some(window_title.clone()));
    let window = if is_maximised(ctx, wid) {
        window.max_height(whole.height()).constrain_to(whole)
    } else {
        window
    };
    match maximise_step(ctx, egui::Id::new(Some(window_title)), whole, true) {
        Some(target) => window
            .max_height(whole.height())
            // egui sizes a window no bigger than its constraint, even when unconstrained.
            .constrain_to(whole)
            .fixed_size(target.size())
            .pivot(egui::Align2::LEFT_TOP)
            .current_pos(target.min)
            .constrain(false)
            .drag_area(egui::containers::WindowDrag::Anywhere),
        None => window,
    }
}

/// The size [`dialog`] opens at for this screen, the one a dialog that has
/// been squeezed by a smaller window goes back to.
pub(super) fn dialog_default_size(ctx: &egui::Context, size: [f32; 2]) -> Option<egui::Vec2> {
    let full = ctx.content_rect().shrink(MARGIN);
    let g = grow(full.width());
    let width = (size[0] * g).max(DIALOG_MIN_WIDTH).min(full.width());
    let height = (size[1] * g).min((full.height() - TOP).max(MIN_HEIGHT));
    (size[1] > 0.0).then(|| egui::vec2(width, height))
}

/// For a dialog that sets its own window id: pass the id through here so
/// [`esc`] finds the window.
pub(super) fn keep_id(ctx: &egui::Context, id: egui::Id) -> egui::Id {
    ctx.data_mut(|d| d.insert_temp(pending_id(), id));
    id
}

fn esc_off_id() -> egui::Id {
    egui::Id::new("panel_dialog_esc_off")
}

/// Turns [`esc`] off or on. The lesson replay presses Escape between
/// lessons to clear the canvas and must not close the dialogs the lessons
/// leave open (the enclosure lesson's ring check depends on one of them).
#[cfg(test)]
pub(super) fn set_esc_closes(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(esc_off_id(), !on));
}

fn pending_id() -> egui::Id {
    egui::Id::new("panel_dialog_pending")
}

/// Whether a dialog window is on top, which is then the one Escape belongs
/// to ([`esc`] closes it on the same key press).
pub(super) fn dialog_on_top(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<egui::Id>(pending_id()))
        .is_some_and(|id| {
            let layer = egui::LayerId::new(egui::Order::Middle, id);
            top_middle_layer(ctx) == Some(layer)
        })
}

fn popup_at_start_id() -> egui::Id {
    egui::Id::new("popup_open_at_frame_start")
}

fn popup_frame_id() -> egui::Id {
    egui::Id::new("popup_open_at_frame_start_frame")
}

fn popup_at_end_id() -> egui::Id {
    egui::Id::new("popup_open_at_frame_end")
}

/// Remembers whether a menu or popup is open as the frame ends (call it last, every pass): egui
/// closes a menu on Escape while the next frame is read in, so only the end of the one before
/// still knows it was open.
pub(super) fn note_popup_at_frame_end(ctx: &egui::Context) {
    let open = egui::Popup::is_any_open(ctx);
    ctx.data_mut(|d| d.insert_temp(popup_at_end_id(), open));
}

/// Takes what the last frame ended with as the state this frame began with (call it first, every
/// pass: a frame can run several passes and only the first one counts).
pub(super) fn note_popup_at_frame_start(ctx: &egui::Context) {
    ctx.on_end_pass(
        "popup_open_at_frame_end",
        std::sync::Arc::new(|ui: &mut egui::Ui| note_popup_at_frame_end(ui.ctx())),
    );
    let frame = ctx.cumulative_frame_nr();
    if ctx.data(|d| d.get_temp::<u64>(popup_frame_id())) == Some(frame) {
        return;
    }
    let was_open = ctx
        .data(|d| d.get_temp::<bool>(popup_at_end_id()))
        .unwrap_or(false);
    ctx.data_mut(|d| {
        d.insert_temp(popup_frame_id(), frame);
        d.insert_temp(popup_at_start_id(), was_open);
    });
}

/// Whether a menu or popup was open as this frame began: Escape was for it, not for a window.
pub(super) fn popup_was_open_at_frame_start(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(popup_at_start_id()))
        .unwrap_or(false)
}

/// Whether a form or command window docked as a pane would take Escape
/// (the drawing must leave the key to it).
pub(super) fn docked_form_takes_escape(ctx: &egui::Context) -> bool {
    super::panel_dock::last_window(ctx).is_some()
        && !egui::Popup::is_any_open(ctx)
        && !popup_was_open_at_frame_start(ctx)
        && !ctx.egui_wants_keyboard_input()
}

/// The floating window on top that was drawn last frame. A window that was
/// closed keeps its remembered layer (and its place on top of the others),
/// so the area order alone would leave Escape
/// with nothing to close once the top one is gone.
fn top_middle_layer(ctx: &egui::Context) -> Option<egui::LayerId> {
    ctx.memory(|m| {
        let layers: Vec<_> = m.layer_ids().collect();
        layers
            .into_iter()
            .rev()
            .find(|layer| layer.order == egui::Order::Middle && m.areas().visible_last_frame(layer))
    })
}

/// Escape closes the dialog on top: wrap the `open` flag handed to
/// `.open(..)` right after [`dialog`]. Does nothing while a text field has
/// the keyboard (Escape is theirs then) or when another floating window is on
/// top of the dialog.
pub(super) fn esc<'a>(ctx: &egui::Context, open: &'a mut bool) -> &'a mut bool {
    let id = ctx.data(|d| d.get_temp::<egui::Id>(pending_id()));
    if let Some(id) = id
        && !ctx.data(|d| d.get_temp::<bool>(esc_off_id()).unwrap_or(false))
        && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && !ctx.egui_wants_keyboard_input()
        && !popup_was_open_at_frame_start(ctx)
        && top_middle_layer(ctx) == Some(egui::LayerId::new(egui::Order::Middle, id))
    {
        *open = false;
    }
    open
}

/// The side and bottom panels whose edge can be dragged (the navigator, the
/// report list, the drawer, the detail columns). Reset panel layout gives
/// them their usual size back.
const EDGE_PANELS: &[&str] = &[
    "outline",
    "outline_right",
    "reports_list",
    "reports_list_right",
    "drawer",
    "dock_left",
    "dock_right",
    "dock_bottom",
    "cabinet_unplaced",
    "cabinet_side",
    "cabinet_unplaced_strip",
    "parts_detail",
    "parts_duplicates_detail",
    "parts_review_detail",
    "parts_quality_detail",
];

/// True once for each Reset panel layout, per window: that frame the window
/// is given its default size, which egui keeps for the frames after it (the
/// size a window was dragged to is egui's own state, out of reach otherwise).
fn size_reset_due(ctx: &egui::Context, window: egui::Id) -> bool {
    let key = window.with("size_epoch");
    ctx.data_mut(|d| {
        let epoch: u32 = d.get_persisted(epoch_id()).unwrap_or(0);
        let seen: u32 = d.get_persisted(key).unwrap_or(0);
        d.insert_persisted(key, epoch);
        seen != epoch
    })
}

/// True while the window `id` is maximised by [`maximise_step`].
fn is_maximised(ctx: &egui::Context, id: egui::Id) -> bool {
    let epoch: u32 = ctx.data_mut(|d| d.get_persisted(epoch_id())).unwrap_or(0);
    ctx.data(|d| d.get_temp::<(u32, egui::Rect)>(id.with("restore")))
        .is_some_and(|(e, _)| e == epoch)
}

/// What a double click on a window's title bar does: the window takes the
/// whole `area` (the canvas for a panel, the screen for a dialog), and a
/// second double click gives back the place and size it had. Returns the
/// rect the window takes this frame. Call it once per frame per window,
/// before the window is built; `collapsible` is whether the window folds up
/// by a double click on its title (egui's own habit, undone here so the
/// double click does one thing).
fn maximise_step(
    ctx: &egui::Context,
    id: egui::Id,
    area: egui::Rect,
    collapsible: bool,
) -> Option<egui::Rect> {
    let title = ctx.read_response(id.with("__title_click"))?;
    title_hint(ctx, id, &title);
    let hit = ctx.input(|i| {
        i.pointer
            .button_double_clicked(egui::PointerButton::Primary)
            && i.pointer
                .interact_pos()
                .is_some_and(|p| title.rect.contains(p))
    });
    if !hit || ctx.layer_id_at(title.rect.center()) != Some(title.layer_id) {
        return None;
    }
    let state_id = id.with("collapsing");
    if collapsible {
        let state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ctx, state_id, true);
        // A folded window opens again, as it always did.
        if !state.is_open() {
            return None;
        }
        // egui folds the window on this very double click; this makes that
        // toggle a no-op.
        let mut state = state;
        state.set_open(false);
        state.store(ctx);
    }
    let current = ctx.memory(|m| m.area_rect(id))?;
    let key = id.with("restore");
    let epoch: u32 = ctx.data_mut(|d| d.get_persisted(epoch_id())).unwrap_or(0);
    let before: Option<(u32, egui::Rect)> = ctx.data(|d| d.get_temp(key));
    Some(match before {
        Some((e, rect)) if e == epoch => {
            ctx.data_mut(|d| d.remove::<(u32, egui::Rect)>(key));
            rect
        }
        _ => {
            ctx.data_mut(|d| d.insert_temp(key, (epoch, current)));
            area
        }
    })
}

/// The words that say a double click on the title bar does something: shown
/// while the pointer rests on the title, but not over the buttons at its right
/// end (they have their own).
fn title_hint(ctx: &egui::Context, id: egui::Id, title: &egui::Response) {
    const BUTTONS: f32 = 140.0;
    const DELAY: f32 = 0.5;
    let (pointer, rested, down) = ctx.input(|i| {
        (
            i.pointer.hover_pos(),
            i.pointer.time_since_last_movement() > DELAY,
            i.pointer.any_down(),
        )
    });
    let Some(pointer) = pointer else { return };
    if down
        || !rested
        || !title.rect.contains(pointer)
        || pointer.x >= title.rect.right() - BUTTONS.min(title.rect.width() * 0.3)
        || ctx.layer_id_at(pointer) != Some(title.layer_id)
    {
        return;
    }
    let epoch: u32 = ctx.data_mut(|d| d.get_persisted(epoch_id())).unwrap_or(0);
    let before: Option<(u32, egui::Rect)> = ctx.data(|d| d.get_temp(id.with("restore")));
    let text = if before.is_some_and(|(e, _)| e == epoch) {
        "Double click to restore"
    } else {
        "Double click to maximise"
    };
    egui::Tooltip::always_open(
        ctx.clone(),
        title.layer_id,
        id.with("title_hint"),
        egui::PopupAnchor::Pointer,
    )
    .show(|ui| ui.label(text));
}

/// What [`modal`] hands back: what the content returned, and whether the
/// person asked to close the window.
pub(super) struct ModalOut<R> {
    pub inner: R,
    ctx: egui::Context,
    clicked_outside: bool,
    /// The close button of the docked pane was pressed (never a click on the ground).
    pane_closed: bool,
    escape_ok: bool,
    /// Escape is taken once; later calls in the frame give the same answer.
    escape_taken: std::cell::Cell<bool>,
}

impl<R> ModalOut<R> {
    /// Like [`should_close`](Self::should_close), but a click beside the window does not close
    /// it: a long form (the crane wizard) would lose every answer to one stray click. Escape and
    /// the close button of a docked pane still do.
    pub(super) fn should_close_keeping_clicks_outside(&self) -> bool {
        if self.pane_closed || self.escape_taken.get() {
            return true;
        }
        let taken = self.escape_ok
            && self
                .ctx
                .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        self.escape_taken.set(taken);
        taken
    }

    /// A click outside the window, or Escape while it is on top and no menu
    /// is open. Call it only when Escape should close the window: it takes
    /// the key.
    pub(super) fn should_close(&self) -> bool {
        if self.clicked_outside || self.escape_taken.get() {
            return true;
        }
        let taken = self.escape_ok
            && self
                .ctx
                .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        self.escape_taken.set(taken);
        taken
    }
}

/// A window that asks something and blocks the rest of the program until it
/// is answered (what `egui::Modal` was), but that can be dragged by its
/// title bar and resized from its edges like every other window. It opens
/// centered; once moved or resized it stays where it was left, and View >
/// Reset panel layout centers it again. `size` is the default: a height of 0
/// fits the content.
pub(super) fn modal<R: Default>(
    ctx: &egui::Context,
    name: &'static str,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> ModalOut<R> {
    modal_impl(ctx, name, title, size, true, add)
}

/// A [`modal`] with a size of its own whose content lays itself out in the
/// window: the window does not scroll, so a scroll area inside it sized with
/// [`fill_above`] leaves the footer (buttons) in view at every window size.
pub(super) fn modal_fill<R: Default>(
    ctx: &egui::Context,
    name: &'static str,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> ModalOut<R> {
    modal_impl(ctx, name, title, size, false, add)
}

fn lesson_card_id() -> egui::Id {
    egui::Id::new("lesson_card_for_dialogs")
}

/// Where the lesson card was drawn this pass: a dialog is centred beside it
/// when it fits there, so its How list stays readable (B7-109).
pub(super) fn note_lesson_card(ctx: &egui::Context, rect: egui::Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(lesson_card_id(), (pass, rect)));
}

/// The left edge of a lesson card on the right half of `full`, drawn this
/// pass or the one before.
fn lesson_card_left(ctx: &egui::Context, full: egui::Rect) -> Option<f32> {
    let (pass, rect) = ctx.data(|d| d.get_temp::<(u64, egui::Rect)>(lesson_card_id()))?;
    (ctx.cumulative_pass_nr() <= pass + 1 && rect.left() > full.center().x).then_some(rect.left())
}

fn docked_form_id() -> egui::Id {
    egui::Id::new("docked_form_content")
}

fn natural_height_id() -> egui::Id {
    egui::Id::new("docked_form_natural_height")
}

/// A vertical scroll area for the body of a [`modal_fill`] window: it takes
/// the height that is left above `footer` points of buttons.
pub(super) fn fill_above<R>(
    ui: &mut egui::Ui,
    footer: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    // Both ways: a row wider than the window scrolls sideways instead of
    // widening the window's own area, which pushed the footer buttons off.
    let out = egui::ScrollArea::both()
        .max_height((ui.available_height() - footer).max(60.0))
        .auto_shrink([false, false])
        .show(ui, add);
    // Docked, the pane is sized from the content: tell it how tall the form
    // really is, not how tall this scroll area happens to be.
    ui.ctx().data_mut(|d| {
        if d.get_temp::<bool>(docked_form_id()).unwrap_or(false) {
            d.insert_temp(natural_height_id(), out.content_size.y + footer);
        }
    });
    out.inner
}

fn modal_impl<R: Default>(
    ctx: &egui::Context,
    name: &'static str,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
    own_scroll: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> ModalOut<R> {
    let title = title.into();
    let id = egui::Id::new(("modal", name));
    // Forms and settings windows can be docked as a pane (then they no longer
    // block the program); a question that must be answered cannot.
    let dock_name = format!("modal:{name}");
    let dockable = !MODAL_QUESTIONS.contains(&name);
    if dockable
        && size[0] <= WIDE_DIALOG
        && super::panel_dock::dialogs_dock_by_default(ctx)
        && super::panel_dock::slot_of(ctx, &dock_name).is_none()
        && !super::panel_dock::was_floated(ctx, &dock_name)
    {
        super::panel_dock::set(ctx, &dock_name, Some(super::panel_dock::Slot::Right));
    }
    if dockable && let Some(slot) = super::panel_dock::slot_of(ctx, &dock_name) {
        // A form docks as tall as its content the first time (a height the
        // person gave it stays): the first frame measures it, the next one
        // sets the height. A long form is kept to what the slot can give by
        // the stack, which shares a shortage so a short form keeps its size.
        let measure_id = egui::Id::new(("form_content_height", name));
        if !own_scroll {
            // A form that scrolls its own body (`modal_fill`) would measure
            // only the strip its scroll area was given: it docks as tall as
            // the window it would have been, and the stack trims that.
            super::panel_dock::open_at(ctx, &dock_name, size[1].max(120.0));
        }
        // Otherwise the pane opens as tall as the form is, measured every pass
        // until the person sizes it (see `panel_dock::pane_height`): a height
        // fixed from the first pass was too short once the strip widened and
        // the form's text wrapped differently.
        let shown = super::panel_dock::show_docked(
            ctx,
            self::id(&dock_name),
            &dock_name,
            title.text(),
            slot,
            super::panel_dock::PaneOptions {
                closable: true,
                float_tip: "Float this window",
                // A form that lays itself out (modal_fill) keeps its footer in
                // view and scrolls its own body; the others scroll whole.
                scrolls: own_scroll,
            },
            |ui| {
                // A `fill_above` scroll area sizes from the pane's height,
                // which is measured from the content: it reports the real
                // height of the form instead (else it locks at a few rows).
                // Nothing is wider than the pane: the footer buttons stay in it.
                ui.set_max_width(ui.available_width());
                let flag = docked_form_id();
                ui.ctx().data_mut(|d| {
                    d.insert_temp(flag, true);
                    d.remove::<f32>(natural_height_id());
                });
                let out = add(ui);
                let natural = ui.ctx().data_mut(|d| {
                    d.insert_temp(flag, false);
                    d.get_temp::<f32>(natural_height_id())
                });
                let h = natural.unwrap_or_else(|| ui.min_rect().height());
                ui.ctx().data_mut(|d| d.insert_temp(measure_id, h));
                out
            },
        );
        let closed = take_closed(ctx, &dock_name);
        return ModalOut {
            inner: shown.and_then(|r| r.inner).unwrap_or_default(),
            ctx: ctx.clone(),
            // The close button of the pane answers like a click outside.
            clicked_outside: closed,
            pane_closed: closed,
            // Escape closes the form docked last (no popup open, no text
            // field holding the keyboard).
            escape_ok: super::panel_dock::last_window(ctx).as_deref() == Some(dock_name.as_str())
                && !egui::Popup::is_any_open(ctx)
                && !popup_was_open_at_frame_start(ctx)
                && !ctx.egui_wants_keyboard_input(),
            escape_taken: Default::default(),
        };
    }
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let screen = ctx.content_rect();
    let mut full = screen.shrink(MARGIN);
    full.max.y = (full.max.y - STATUS_BAR).max(full.min.y + DIALOG_MIN_HEIGHT);
    let (top_modal, any_popup) = {
        let top = ctx.memory_mut(|m| {
            m.set_modal_layer(layer);
            m.top_modal_layer() == Some(layer)
        });
        (top, egui::Popup::is_any_open(ctx))
    };
    // The dimmed ground. It only paints: the window's layer is the modal
    // layer, so nothing underneath answers the pointer.
    egui::Area::new(id.with("backdrop"))
        .order(egui::Order::Foreground)
        .interactable(false)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, 0.0, egui::Color32::from_black_alpha(100));
        });
    let moved = is_moved(ctx, id);
    let last = ctx.memory(|m| m.area_rect(id));
    let width = size[0]
        .min(full.width())
        .max(DIALOG_MIN_WIDTH.min(full.width()));
    let tall = if is_maximised(ctx, id) {
        full.height()
    } else {
        (full.height() - 2.0 * MARGIN).max(MIN_HEIGHT)
    };
    let mut window = egui::Window::new(title)
        .id(id)
        .order(egui::Order::Foreground)
        .collapsible(false)
        .min_width(DIALOG_MIN_WIDTH.min(width))
        .min_height(DIALOG_MIN_HEIGHT.min(full.height() - 2.0 * MARGIN))
        .max_height(tall)
        .constrain_to(full)
        // A window with a size of its own scrolls and resizes both ways. One
        // that fits its content is only made wider or narrower: it starts too
        // short for a scroll area to show anything, and taller would be empty.
        .scroll([false, own_scroll && size[1] > 0.0])
        .resizable([true, size[1] > 0.0]);
    let height = if size[1] > 0.0 {
        size[1].min(full.height() - 2.0 * MARGIN)
    } else {
        0.0
    };
    // A height of 0 starts as short as the content.
    window = window.default_size([width, height]);
    if size_reset_due(ctx, id) {
        window = window.fixed_size([width, height]);
    }
    // A double click on the title bar maximises the window, and back.
    let maximise = maximise_step(ctx, id, full, false);
    if let Some(target) = maximise {
        mark_moved(ctx, id);
        // Not kept inside the window for this frame: egui would clamp the
        // new place by the old size and leave a restored window in a corner.
        window = window
            .fixed_size(target.size())
            .pivot(egui::Align2::LEFT_TOP)
            .current_pos(target.min)
            .constrain(false)
            .drag_area(egui::containers::WindowDrag::Anywhere);
    }
    // Centered by us until the person moves it: the window's size is only
    // known after its first frame (that frame is not drawn).
    if !moved && maximise.is_none() {
        let half = last.map_or(egui::vec2(width / 2.0, 0.0), |r| r.size() / 2.0);
        let mut target = full.center() - half;
        if let Some(card) = lesson_card_left(ctx, full) {
            let beside = card - MARGIN - half.x * 2.0;
            if beside >= full.left() {
                target.x = target.x.min(beside);
            }
        }
        // A window moved by its title bar ignores the position given while it
        // is only sized; for the frame that recenters it may be moved from
        // anywhere, which makes ours count (not while a button is down: that
        // may be the person dragging it).
        let drifted = last.is_some_and(|r| (r.min - target).length() > 1.0)
            && !ctx.input(|i| i.pointer.any_down());
        window = window.current_pos(target);
        if drifted {
            window = window.drag_area(egui::containers::WindowDrag::Anywhere);
        }
    }
    let shown = window.show(ctx, |ui| {
        super::window_help::scope(ctx, &dock_name, || add(ui))
    });
    if dockable && shown.is_some() {
        dock_controls(ctx, id, &dock_name, egui::Order::Foreground);
    }
    let rect = shown.as_ref().map(|r| r.response.rect);
    let grabbed = ctx
        .read_response(id.with("__title_click"))
        .is_some_and(|r| r.dragged());
    // A resize shows as a change of size while the pointer is down.
    let resized = last
        .zip(rect)
        .is_some_and(|(a, b)| (a.size() - b.size()).abs().max_elem() > 0.5)
        && ctx.input(|i| i.pointer.any_down());
    if (grabbed || resized)
        && ctx.input(|i| {
            i.pointer
                .press_origin()
                .zip(i.pointer.latest_pos())
                .is_some_and(|(from, to)| from.distance(to) > 1.0)
        })
    {
        mark_moved(ctx, id);
    }
    // Only a window that was already up counts: the click that opened it is
    // still in this frame's input.
    // Outside the window as it was before this frame too: the double click
    // that restores a maximised window ends outside the small window it
    // restores to, and that is not a click on the ground behind it.
    // Asked before the input is locked: the card's place is in the context too.
    let on_card = ctx
        .pointer_interact_pos()
        .is_some_and(|p| crate::card_press::on_card(ctx, p));
    let clicked_outside = last.zip(rect).is_some_and(|(before, rect)| {
        top_modal
            && !any_popup
            && ctx.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer.interact_pos().is_some_and(|p| {
                        !rect.expand(8.0).contains(p) && !before.expand(8.0).contains(p) && !on_card
                    })
            })
    });
    ModalOut {
        inner: shown.and_then(|r| r.inner).unwrap_or_default(),
        ctx: ctx.clone(),
        clicked_outside,
        pane_closed: false,
        escape_ok: top_modal && !any_popup && !popup_was_open_at_frame_start(ctx),
        escape_taken: Default::default(),
    }
}

/// A double click on the edge of a side or bottom panel (the navigator, the
/// report list, the drawer, the detail columns) gives that panel its usual
/// size back. Called once a frame before the panels are built; egui's own
/// handle is the `__resize` widget under the panel's id.
pub(super) fn splitters_reset(ctx: &egui::Context) {
    for name in EDGE_PANELS {
        let panel = egui::Id::new(*name);
        let double = ctx
            .read_response(panel.with("__resize"))
            .is_some_and(|r| r.double_clicked());
        if double {
            ctx.data_mut(|d| d.remove::<egui::containers::panel::PanelState>(panel));
        }
    }
}

/// "Reset panel layout": every panel goes back to its default place and
/// size.
pub(super) fn reset_layout(ctx: &egui::Context) {
    ctx.memory_mut(|m| m.reset_areas());
    super::panel_dock::reset(ctx);
    // The columns and drawers that are dragged by their edge keep their size
    // apart from the floating windows.
    ctx.data_mut(|d| {
        for name in EDGE_PANELS {
            d.remove::<egui::containers::panel::PanelState>(egui::Id::new(*name));
        }
    });
    ctx.data_mut(|d| {
        let epoch: u32 = d.get_persisted(epoch_id()).unwrap_or(0);
        d.insert_persisted(epoch_id(), epoch.wrapping_add(1));
    });
}

fn corner_id() -> egui::Id {
    egui::Id::new("panel_corner_reserved")
}

/// The bottom right corner is taken by a card (the lesson card) this tall:
/// panels that start at the right side stay above it instead of drawing
/// under it. 0 gives the corner back. Read on the next frame.
pub(super) fn reserve_bottom_right(ctx: &egui::Context, height: f32) {
    ctx.data_mut(|d| d.insert_temp(corner_id(), height));
}

/// Tells the panels how much of the canvas's left edge the outline flyout
/// covers (0 while it is closed).
pub(super) fn reserve_left(ctx: &egui::Context, width: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_flyout_left"), width));
}

/// Tells the dialogs how wide the pinned Issues list is: it sits left of the
/// canvas, and a dialog opens beside it so the list stays readable. Panels
/// already start at the canvas, so they do not use this.
pub(super) fn reserve_dock(ctx: &egui::Context, width: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_dock_left"), width));
}

fn reserved_dock(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(egui::Id::new("panel_dock_left")))
        .unwrap_or(0.0)
}

/// Right edge of the tool rail, as it was drawn last frame (0 without one).
fn reserved_rail(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(egui::Id::new("panel_rail_right")))
        .unwrap_or(0.0)
}

fn reserved_left(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(egui::Id::new("panel_flyout_left")))
        .unwrap_or(0.0)
}

/// The bottom left corner is taken by a card (the lesson card in the Cabinet)
/// whose right edge is at `x`: dialogs open right of it. `None` gives the
/// corner back. Read on the next frame.
pub(super) fn reserve_bottom_left(ctx: &egui::Context, x: Option<f32>) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_corner_left"), x.unwrap_or(0.0)));
}

fn reserved_bottom_left(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(egui::Id::new("panel_corner_left")))
        .unwrap_or(0.0)
}

/// `at`, moved right of a card parked at the bottom left, for the windows
/// that open at a place of their own instead of through [`dialog`].
pub(super) fn right_of_left_card(ctx: &egui::Context, at: egui::Pos2) -> egui::Pos2 {
    egui::pos2(at.x.max(reserved_bottom_left(ctx)), at.y)
}

pub(super) fn reserved_bottom_right(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(corner_id())).unwrap_or(0.0)
}

fn epoch_id() -> egui::Id {
    egui::Id::new("panel_layout_epoch")
}

/// The person dragged the panel: from now on it stays where they left it
/// instead of following its side of the canvas.
pub(super) fn mark_moved(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| {
        let epoch: u32 = d.get_persisted(epoch_id()).unwrap_or(0);
        d.insert_persisted(id.with("moved"), epoch);
    });
}

fn clear_moved(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.remove::<u32>(id.with("moved")));
}

fn seen_id() -> egui::Id {
    egui::Id::new("panel_seen")
}

/// The panels shown so far, so a layout knows which ones to put back.
fn note_seen(ctx: &egui::Context, name: &'static str) {
    ctx.data_mut(|d| {
        let seen = d.get_temp_mut_or_default::<Vec<&'static str>>(seen_id());
        if !seen.contains(&name) {
            seen.push(name);
        }
    });
}

fn seen(ctx: &egui::Context) -> Vec<&'static str> {
    ctx.data(|d| d.get_temp::<Vec<&'static str>>(seen_id()))
        .unwrap_or_default()
}

/// Where a layout preset wants a panel: `Some(top left)` or `None` for its
/// own side. Taken by the panel's next frame.
type Place = Option<[i32; 2]>;

fn place_id(id: egui::Id) -> egui::Id {
    id.with("place")
}

fn take_place(ctx: &egui::Context, id: egui::Id) -> Option<Place> {
    ctx.data_mut(|d| d.remove_temp::<Place>(place_id(id)))
}

/// The panels the person has dragged, with their top left corner in points:
/// what a layout preset keeps of the floating panels. A panel with a
/// placement still waiting is left out; its rectangle is not the layout's yet.
pub(super) fn places(ctx: &egui::Context) -> BTreeMap<String, [i32; 2]> {
    seen(ctx)
        .into_iter()
        .filter(|name| {
            let id = id(name);
            is_moved(ctx, id) && ctx.data(|d| d.get_temp::<Place>(place_id(id))).is_none()
        })
        .filter_map(|name| {
            let rect = ctx.memory(|m| m.area_rect(id(name)))?;
            Some((
                name.to_owned(),
                [rect.min.x.round() as i32, rect.min.y.round() as i32],
            ))
        })
        .collect()
}

/// Puts every panel the app has shown where `layout` keeps it, and those it
/// does not name back at their own side. Each panel takes its placement the
/// next time it is shown, so a panel that is closed now picks it up when it
/// opens.
pub(super) fn place_all(ctx: &egui::Context, layout: &BTreeMap<String, [i32; 2]>) {
    let mut names: Vec<String> = seen(ctx).into_iter().map(str::to_owned).collect();
    names.extend(layout.keys().cloned());
    names.sort();
    names.dedup();
    ctx.data_mut(|d| {
        for name in names {
            let at: Place = layout.get(&name).copied();
            d.insert_temp(place_id(id(&name)), at);
        }
    });
}

pub(super) fn is_moved(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data_mut(|d| {
        let epoch: u32 = d.get_persisted(epoch_id()).unwrap_or(0);
        d.get_persisted::<u32>(id.with("moved")) == Some(epoch)
    })
}

#[cfg(test)]
mod tests {
    /// B5-91: a panel that stepped aside from the selection stepped back on the next frame,
    /// because it judged the overlap from where it had just moved to, and so it flickered
    /// between two places and lost clicks.
    #[test]
    fn a_panel_beside_the_selection_stays_put() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let mut seen = Vec::new();
        for frame in 0..12 {
            // Over the panel's right edge, where it starts.
            if frame >= 3 {
                super::super::window2::selection::set(
                    &ctx,
                    egui::Rect::from_min_size(egui::pos2(1560.0, 100.0), egui::vec2(40.0, 40.0)),
                );
            }
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    if let Some(r) = Panel::new("steady", "Steady", screen, Side::Right, 300.0)
                        .show(ctx, |ui| ui.label("content"))
                    {
                        seen.push(r.response.rect);
                    }
                },
            );
            out.textures_delta.clear();
        }
        let settled = &seen[6..];
        assert!(
            settled.windows(2).all(|w| w[0] == w[1]),
            "the panel moves every frame: {settled:?}"
        );
        assert!(
            settled[0].max.x <= 1560.0,
            "the panel covers the selection: {:?}",
            settled[0]
        );
    }

    #[test]
    fn a_title_with_help_leaves_room_for_the_question_mark() {
        assert_eq!(title_clear_of_help("Temperature", false), "Temperature");
        let padded = title_clear_of_help("Temperature", true);
        assert!(padded.starts_with("Temperature") && padded.len() > "Temperature".len());
        assert_eq!(padded.trim(), "Temperature");
    }

    use super::*;

    #[test]
    fn dialogs_grow_on_big_screens_and_not_on_small_ones() {
        assert_eq!(grow(1366.0), 1.0);
        assert_eq!(grow(1100.0), 1.0);
        assert!((grow(1920.0) - 1.405).abs() < 0.01);
        assert_eq!(grow(3840.0), 1.5);
    }

    #[test]
    fn a_dialog_is_larger_at_1920_than_at_1366_and_fits_both() {
        let width_at = |w: f32| {
            let ctx = egui::Context::default();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 1080.0));
            let mut width = 0.0;
            for _ in 0..2 {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| {
                        if let Some(r) = dialog(ctx, "Report designer", [1040.0, 640.0])
                            .show(ctx, |ui| ui.label("content"))
                        {
                            width = r.response.rect.width();
                        }
                    },
                );
                out.textures_delta.clear();
            }
            (width, screen.width())
        };
        let (small, small_screen) = width_at(1366.0);
        let (big, _) = width_at(1920.0);
        assert!(small <= small_screen, "{small}");
        assert!(big > small * 1.3, "{small} -> {big}");
    }

    fn canvas() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))
    }

    /// The height of a fitted, scrolling panel with this many rows.
    fn scrolling_panel_height(rows: usize) -> f32 {
        let ctx = egui::Context::default();
        let mut height = 0.0;
        for _ in 0..6 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(canvas()),
                    ..Default::default()
                },
                |ctx| {
                    let shown = Panel::new("tall", "Tall", canvas(), Side::Left, 240.0)
                        .fit()
                        .scrolls()
                        .show(ctx, |ui| {
                            for n in 0..rows {
                                ui.label(format!("row {n}"));
                            }
                        });
                    height = shown.map_or(0.0, |r| r.response.rect.height());
                },
            );
            out.textures_delta.clear();
        }
        height
    }

    #[test]
    fn a_scrolling_card_is_as_tall_as_its_content_up_to_the_canvas() {
        // The wheel over it is checked in the real app (QA 59, picture "live-card-scrolled").
        let tall = scrolling_panel_height(80);
        assert!(
            tall > canvas().height() * 0.8 && tall <= canvas().height(),
            "taller than the canvas: the card takes the canvas, not egui's 420: {tall}"
        );
        let short = scrolling_panel_height(5);
        assert!(
            short < 200.0,
            "a short card is its content's height, not the canvas: {short}"
        );
    }

    fn frame(ctx: &egui::Context, side: Side) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas()),
                ..Default::default()
            },
            |ctx| {
                let panel = Panel::new("test", "Test", canvas(), side, 300.0);
                if let Some(r) = panel.show(ctx, |ui| {
                    ui.label("content");
                }) {
                    rect = r.response.rect;
                }
            },
        );
        out.textures_delta.clear();
        rect
    }

    #[test]
    fn an_unmoved_panel_follows_its_canvas_when_the_canvas_moves_down() {
        let ctx = egui::Context::default();
        let top_with = |ctx: &egui::Context, canvas_top: f32| {
            let area = egui::Rect::from_min_max(egui::pos2(0.0, canvas_top), canvas().max);
            let mut top = 0.0;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(canvas()),
                    ..Default::default()
                },
                |ctx| {
                    let panel = Panel::new("test", "Test", area, Side::Right, 300.0);
                    if let Some(r) = panel.show(ctx, |ui| {
                        ui.label("content");
                    }) {
                        top = r.response.rect.top();
                    }
                },
            );
            out.textures_delta.clear();
            top
        };
        for _ in 0..3 {
            top_with(&ctx, 0.0);
        }
        let first = top_with(&ctx, 0.0);
        let mut later = first;
        for _ in 0..3 {
            later = top_with(&ctx, 66.0);
        }
        assert!((later - first - 66.0).abs() < 1.5, "{first} -> {later}");
    }

    #[test]
    fn a_panel_starts_against_its_side_inside_the_canvas() {
        let ctx = egui::Context::default();
        let left = frame(&ctx, Side::Left);
        assert!(canvas().contains_rect(left), "{left:?}");
        assert!(left.left() <= MARGIN + 1.0);
        let ctx = egui::Context::default();
        let _ = frame(&ctx, Side::Right);
        let right = frame(&ctx, Side::Right);
        assert!(canvas().contains_rect(right), "{right:?}");
        assert!(right.right() >= canvas().right() - MARGIN - 1.0);
    }

    #[test]
    fn bottom_panels_sit_in_the_bottom_corners_of_the_canvas() {
        for side in [Side::BottomLeft, Side::BottomRight] {
            let ctx = egui::Context::default();
            let _ = frame(&ctx, side);
            let rect = frame(&ctx, side);
            assert!(canvas().contains_rect(rect), "{side:?} {rect:?}");
            assert!(
                rect.bottom() > canvas().bottom() - MARGIN - BOTTOM - 2.0,
                "{rect:?}"
            );
            let against_left = rect.left() <= MARGIN + 1.0;
            assert_eq!(against_left, side == Side::BottomLeft, "{rect:?}");
        }
    }

    #[test]
    fn reset_clears_the_moved_mark() {
        let ctx = egui::Context::default();
        let id = egui::Id::new(("panel", "x"));
        assert!(!is_moved(&ctx, id));
        mark_moved(&ctx, id);
        assert!(is_moved(&ctx, id));
        reset_layout(&ctx);
        assert!(!is_moved(&ctx, id));
    }

    /// One frame with the given pointer events; returns the panel's rect.
    fn step(ctx: &egui::Context, events: Vec<egui::Event>) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas()),
                events,
                ..Default::default()
            },
            |ctx| {
                let panel = Panel::new("drag", "Drag", canvas(), Side::Right, 300.0);
                if let Some(r) = panel.show(ctx, |ui| {
                    ui.label("content");
                }) {
                    rect = r.response.rect;
                }
            },
        );
        out.textures_delta.clear();
        rect
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// One frame of a dialog opened with `open`; `escape` presses Escape.
    fn dialog_frame(ctx: &egui::Context, open: &mut bool, escape: bool) {
        dialog_frame_with(ctx, open, escape, false);
    }

    /// As `dialog_frame`; `own_id` gives the window an id of its own.
    fn dialog_frame_with(ctx: &egui::Context, open: &mut bool, escape: bool, own_id: bool) {
        let events = if escape {
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        } else {
            Vec::new()
        };
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas()),
                events,
                ..Default::default()
            },
            |ctx| {
                if *open {
                    let window = dialog(ctx, "Escape test", [400.0, 0.0]);
                    let window = if own_id {
                        window.id(keep_id(ctx, egui::Id::new("own_id_dialog")))
                    } else {
                        window
                    };
                    window.open(esc(ctx, open)).show(ctx, |ui| {
                        ui.label("content");
                    });
                }
            },
        );
        out.textures_delta.clear();
    }

    #[test]
    fn escape_closes_the_dialog_on_top() {
        let ctx = egui::Context::default();
        let mut open = true;
        dialog_frame(&ctx, &mut open, false);
        dialog_frame(&ctx, &mut open, false);
        assert!(open, "stays open without a key");
        dialog_frame(&ctx, &mut open, true);
        assert!(!open, "Escape closes it");
    }

    #[test]
    fn escape_closes_a_dialog_that_has_an_id_of_its_own() {
        let ctx = egui::Context::default();
        let mut open = true;
        for escape in [false, false, true] {
            let mut input = egui::RawInput::default();
            if escape {
                input.events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            assert!(open, "stays open without a key");
            let mut out = ctx.run_ui(input, |ctx| {
                dialog(ctx, "Own id", [320.0, 0.0])
                    .id(id("own_id_escape"))
                    .open(esc(ctx, &mut open))
                    .floating()
                    .show(ctx, |ui| {
                        ui.label("content");
                    });
            });
            out.textures_delta.clear();
        }
        assert!(!open, "Escape closes it");
    }

    /// Left edge of a dialog after a few frames with the given reservations.
    fn dialog_left(ctx: &egui::Context, flyout: f32, dock: f32) -> f32 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
        reserve_left(ctx, flyout);
        reserve_dock(ctx, dock);
        let mut left = 0.0;
        for _ in 0..3 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    let shown = dialog(ctx, "Beside test", [600.0, 0.0]).show(ctx, |ui| {
                        ui.label("content");
                    });
                    left = shown.map_or(0.0, |r| r.response.rect.min.x);
                },
            );
            out.textures_delta.clear();
        }
        left
    }

    #[test]
    fn a_dialog_opened_first_moves_right_of_a_flyout_that_opens_after_it() {
        let ctx = egui::Context::default();
        assert!(dialog_left(&ctx, 0.0, 0.0) < 100.0, "starts at the left");
        assert!(dialog_left(&ctx, 256.0, 0.0) >= 255.5, "clears the flyout");
    }

    #[test]
    fn a_dialog_opens_beside_the_tool_rail_not_over_it() {
        let ctx = egui::Context::default();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_rail_right"), 48.0_f32));
        assert!(dialog_left(&ctx, 0.0, 0.0) >= 48.0, "clears the rail");
    }

    #[test]
    fn a_dialog_keeps_clear_of_the_pinned_issues_list() {
        let ctx = egui::Context::default();
        assert!(dialog_left(&ctx, 0.0, 248.0) >= 255.5);
    }

    #[test]
    fn a_closable_panel_has_a_close_button_and_reports_the_click_once() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
        let run = |ctx: &egui::Context, closable: bool| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    let mut p =
                        Panel::new("close_test", "Test", screen, Side::Right, 300.0).fixed_open();
                    if closable {
                        p = p.closable();
                    }
                    p.show(ctx, |ui| {
                        ui.label("content");
                    });
                },
            );
            out.textures_delta.clear();
        };
        run(&ctx, true);
        assert!(!take_closed(&ctx, "close_test"), "nothing clicked yet");
        // The close click is what the window writes when its open flag drops.
        ctx.data_mut(|d| d.insert_temp(id("close_test").with("closed"), true));
        assert!(take_closed(&ctx, "close_test"));
        assert!(!take_closed(&ctx, "close_test"), "reported once");
        run(&ctx, false);
        assert!(!take_closed(&ctx, "close_test"));
    }

    #[test]
    fn a_closed_flyout_leaves_no_offset_behind() {
        let ctx = egui::Context::default();
        reserve_left(&ctx, 256.0);
        reserve_left(&ctx, 0.0);
        assert_eq!(reserved_left(&ctx), 0.0);
    }

    #[test]
    fn a_wide_dialog_stays_left_of_the_parked_corner_card() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
        reserve_bottom_right(&ctx, 300.0);
        let mut right = 0.0;
        for _ in 0..3 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    let shown = dialog(ctx, "Wide test", [1300.0, 0.0]).show(ctx, |ui| {
                        ui.label("content");
                    });
                    right = shown.map_or(0.0, |r| r.response.rect.max.x);
                },
            );
            out.textures_delta.clear();
        }
        assert!(right > 0.0, "the dialog is shown");
        assert!(
            right <= screen.max.x - CORNER_CARD_WIDTH,
            "the dialog ends at {right}, under the corner card"
        );
    }

    #[test]
    fn a_dialog_opens_right_of_a_card_parked_at_the_left() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0));
        reserve_bottom_left(&ctx, Some(600.0));
        let mut left = 0.0;
        for _ in 0..3 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    let shown = dialog(ctx, "Left test", [380.0, 300.0]).show(ctx, |ui| {
                        ui.label("content");
                    });
                    left = shown.map_or(0.0, |r| r.response.rect.min.x);
                },
            );
            out.textures_delta.clear();
        }
        assert!(left >= 600.0, "the dialog starts at {left}, over the card");
    }

    #[test]
    fn escape_closes_a_dialog_with_its_own_window_id() {
        let ctx = egui::Context::default();
        let mut open = true;
        dialog_frame_with(&ctx, &mut open, false, true);
        dialog_frame_with(&ctx, &mut open, false, true);
        dialog_frame_with(&ctx, &mut open, true, true);
        assert!(!open);
    }

    #[test]
    fn a_dragged_panel_stays_until_the_layout_is_reset() {
        let ctx = egui::Context::default();
        let _ = step(&ctx, vec![]);
        let start = step(&ctx, vec![]);
        let grab = start.center_top() + egui::vec2(0.0, 10.0);
        let _ = step(
            &ctx,
            vec![egui::Event::PointerMoved(grab), button(grab, true)],
        );
        let to = grab + egui::vec2(-300.0, 150.0);
        let _ = step(&ctx, vec![egui::Event::PointerMoved(to)]);
        let _ = step(
            &ctx,
            vec![egui::Event::PointerMoved(to + egui::vec2(-2.0, 2.0))],
        );
        let _ = step(&ctx, vec![button(to, false)]);
        let moved = step(&ctx, vec![]);
        assert!(
            (moved.min - start.min).length() > 100.0,
            "dragged: {start:?} -> {moved:?}"
        );
        assert_eq!(step(&ctx, vec![]).min, moved.min, "it stays after the drag");
        reset_layout(&ctx);
        let _ = step(&ctx, vec![]);
        let back = step(&ctx, vec![]);
        assert!((back.min - start.min).length() < 1.0, "{start:?} {back:?}");
    }

    /// One frame of a bare card (no title bar) in the bottom right corner,
    /// holding a line of text and a button, like the lesson card.
    fn card_frame(ctx: &egui::Context, events: Vec<egui::Event>) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas()),
                events,
                ..Default::default()
            },
            |ctx| {
                let panel = Panel::new("text_card", "Card", canvas(), Side::BottomRight, 300.0)
                    .fixed_open()
                    .fit()
                    .bare();
                if let Some(r) = panel.show(ctx, |ui| {
                    ui.label("A line of the lesson text the learner reads.");
                    ui.add_space(40.0);
                    let _ = ui.button("Next");
                }) {
                    rect = r.response.rect;
                }
            },
        );
        out.textures_delta.clear();
        rect
    }

    #[test]
    fn a_bare_card_is_dragged_by_its_text() {
        let ctx = egui::Context::default();
        let _ = card_frame(&ctx, vec![]);
        let start = card_frame(&ctx, vec![]);
        // The first line of text is the top of the card.
        let grab = start.min + egui::vec2(60.0, 14.0);
        let _ = card_frame(
            &ctx,
            vec![egui::Event::PointerMoved(grab), button(grab, true)],
        );
        let mut at = grab;
        for _ in 0..8 {
            at += egui::vec2(-40.0, -20.0);
            let _ = card_frame(&ctx, vec![egui::Event::PointerMoved(at)]);
        }
        let _ = card_frame(&ctx, vec![button(at, false)]);
        let moved = card_frame(&ctx, vec![]);
        let wanted = start.min + (at - grab);
        assert!(
            (moved.min - wanted).length() < 3.0,
            "dragged from {start:?} by {:?}: wanted {wanted:?}, got {moved:?}",
            at - grab
        );
        assert_eq!(card_frame(&ctx, vec![]).min, moved.min, "it stays");
    }

    #[test]
    fn the_command_resets_the_layout() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = super::super::gate1_tests::Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        let id = egui::Id::new(("panel", "x"));
        mark_moved(&ctx, id);
        assert!(is_moved(&ctx, id));
        d.app.run_command(&ctx, "view.reset_panels", None);
        assert!(!is_moved(&ctx, id));
    }

    /// A frame of the panel named `name`; returns its rectangle.
    fn named(ctx: &egui::Context, name: &'static str) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas()),
                ..Default::default()
            },
            |ctx| {
                let panel = Panel::new(name, name, canvas(), Side::Right, 300.0);
                if let Some(r) = panel.show(ctx, |ui| {
                    ui.label("content");
                }) {
                    rect = r.response.rect;
                }
            },
        );
        out.textures_delta.clear();
        rect
    }

    #[test]
    fn a_layout_puts_a_panel_where_it_was_left_and_back_at_its_side() {
        let ctx = egui::Context::default();
        let _ = named(&ctx, "card");
        let home = named(&ctx, "card");
        assert!(places(&ctx).is_empty(), "nothing is dragged yet");

        let layout = BTreeMap::from([("card".to_owned(), [200, 300])]);
        place_all(&ctx, &layout);
        let _ = named(&ctx, "card");
        let moved = named(&ctx, "card");
        assert!(
            (moved.min - egui::pos2(200.0, 300.0)).length() < 1.5,
            "{moved:?}"
        );
        assert_eq!(named(&ctx, "card").min, moved.min, "it stays");
        assert_eq!(
            places(&ctx),
            BTreeMap::from([("card".to_owned(), [200, 300])])
        );

        // A layout that never moved it: back at its own side.
        place_all(&ctx, &BTreeMap::new());
        let _ = named(&ctx, "card");
        let back = named(&ctx, "card");
        assert!((back.min - home.min).length() < 1.5, "{home:?} {back:?}");
        assert!(places(&ctx).is_empty());
    }

    #[test]
    fn a_placement_waits_for_a_panel_that_is_not_open_yet() {
        let ctx = egui::Context::default();
        place_all(&ctx, &BTreeMap::from([("later".to_owned(), [120, 140])]));
        let _ = named(&ctx, "later");
        let r = named(&ctx, "later");
        assert!((r.min - egui::pos2(120.0, 140.0)).length() < 1.5, "{r:?}");
    }

    // --- modal windows and floating cards -------------------------------

    fn screen_1366() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0))
    }

    fn click_at(pos: egui::Pos2, pressed: bool) -> egui::Event {
        button(pos, pressed)
    }

    /// One frame of a modal named "ask"; returns its rectangle and whether it
    /// asked to close.
    fn modal_frame(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<egui::Event>,
        close_on_request: bool,
    ) -> (egui::Rect, bool) {
        modal_frame_sized(ctx, screen, events, close_on_request, 0.0)
    }

    fn modal_frame_sized(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<egui::Event>,
        close_on_request: bool,
        height: f32,
    ) -> (egui::Rect, bool) {
        let mut rect = egui::Rect::NOTHING;
        let mut close = false;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                let shown = modal(ctx, "ask", "Ask", [460.0, height], |ui| {
                    ui.label("Are you sure?");
                    ui.add_space(8.0);
                    let _ = ui.button("Yes");
                });
                if close_on_request {
                    close = shown.should_close();
                }
                rect = ctx
                    .memory(|m| m.area_rect(egui::Id::new(("modal", "ask"))))
                    .unwrap_or(egui::Rect::NOTHING);
            },
        );
        out.textures_delta.clear();
        (rect, close)
    }

    fn settle(ctx: &egui::Context, screen: egui::Rect) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        for _ in 0..4 {
            rect = modal_frame(ctx, screen, vec![], false).0;
        }
        rect
    }

    /// Drags from `from` to `to` in a few steps and lets go.
    fn drag_modal(ctx: &egui::Context, screen: egui::Rect, from: egui::Pos2, to: egui::Pos2) {
        modal_frame(
            ctx,
            screen,
            vec![egui::Event::PointerMoved(from), click_at(from, true)],
            false,
        );
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.0);
            modal_frame(ctx, screen, vec![egui::Event::PointerMoved(at)], false);
        }
        modal_frame(ctx, screen, vec![click_at(to, false)], false);
    }

    #[test]
    fn a_modal_opens_centered_inside_the_window_at_1366() {
        let ctx = egui::Context::default();
        let rect = settle(&ctx, screen_1366());
        assert!(screen_1366().contains_rect(rect), "{rect:?}");
        assert!((rect.center().x - 683.0).abs() < 2.0, "{rect:?}");
        // Centered above the status bar.
        assert!(
            (rect.center().y - (768.0 - STATUS_BAR) / 2.0).abs() < 2.0,
            "{rect:?}"
        );
        assert!(rect.bottom() <= 768.0 - STATUS_BAR, "{rect:?}");
    }

    /// One frame of a `modal_fill` with a long body and a footer button;
    /// returns the window and the button.
    fn fill_frame(
        ctx: &egui::Context,
        screen: egui::Rect,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, egui::Rect) {
        let mut button = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                let _ = modal_fill(ctx, "ask", "Ask", [460.0, 480.0], |ui| {
                    fill_above(ui, 44.0, |ui| {
                        for n in 0..60 {
                            ui.label(format!("row {n}"));
                        }
                    });
                    ui.add_space(8.0);
                    button = ui.button("Done").rect;
                });
            },
        );
        out.textures_delta.clear();
        let window = ctx
            .memory(|m| m.area_rect(egui::Id::new(("modal", "ask"))))
            .unwrap_or(egui::Rect::NOTHING);
        (window, button)
    }

    #[test]
    fn the_footer_of_a_filled_modal_stays_in_view_at_the_smallest_size() {
        let screen = screen_1366();
        let ctx = egui::Context::default();
        let mut last = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        for _ in 0..4 {
            last = fill_frame(&ctx, screen, vec![]);
        }
        let (home, button) = last;
        assert!(home.contains_rect(button), "{home:?} {button:?}");
        let from = home.right_bottom() - egui::vec2(2.0, 2.0);
        let to = egui::pos2(100.0, 100.0);
        fill_frame(
            &ctx,
            screen,
            vec![egui::Event::PointerMoved(from), click_at(from, true)],
        );
        for n in 1..=4 {
            fill_frame(
                &ctx,
                screen,
                vec![egui::Event::PointerMoved(
                    from + (to - from) * (n as f32 / 4.0),
                )],
            );
        }
        fill_frame(&ctx, screen, vec![click_at(to, false)]);
        for _ in 0..4 {
            last = fill_frame(&ctx, screen, vec![]);
        }
        let (small, button) = last;
        assert!(small.height() < home.height() - 100.0, "{home:?} {small:?}");
        // (egui counts a window without its own scroll area a little short of
        // the floor it is given.)
        assert!(small.height() >= DIALOG_MIN_HEIGHT - 20.0, "{small:?}");
        assert!(small.contains_rect(button), "{small:?} {button:?}");
    }

    #[test]
    fn a_modal_cannot_be_made_smaller_than_its_footer_needs() {
        let screen = screen_1366();
        let ctx = egui::Context::default();
        let mut home = egui::Rect::NOTHING;
        for _ in 0..4 {
            home = modal_frame_sized(&ctx, screen, vec![], false, 480.0).0;
        }
        let from = home.right_bottom() - egui::vec2(2.0, 2.0);
        let to = egui::pos2(100.0, 100.0);
        let step = |events| modal_frame_sized(&ctx, screen, events, false, 480.0);
        step(vec![egui::Event::PointerMoved(from), click_at(from, true)]);
        for n in 1..=4 {
            step(vec![egui::Event::PointerMoved(
                from + (to - from) * (n as f32 / 4.0),
            )]);
        }
        step(vec![click_at(to, false)]);
        let mut small = egui::Rect::NOTHING;
        for _ in 0..4 {
            small = modal_frame_sized(&ctx, screen, vec![], false, 480.0).0;
        }
        assert!(small.width() < home.width() - 20.0, "{home:?} {small:?}");
        assert!(small.width() >= DIALOG_MIN_WIDTH - 1.0, "{small:?}");
        assert!(small.height() >= DIALOG_MIN_HEIGHT - 1.0, "{small:?}");
    }

    #[test]
    fn a_modal_keeps_inside_a_small_window() {
        let small = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 320.0));
        let ctx = egui::Context::default();
        let rect = settle(&ctx, small);
        assert!(small.contains_rect(rect), "{rect:?} in {small:?}");
    }

    #[test]
    fn a_modal_is_dragged_by_its_title_and_stays_until_reset() {
        let screen = screen_1366();
        let ctx = egui::Context::default();
        let home = settle(&ctx, screen);
        let grab = home.center_top() + egui::vec2(0.0, 10.0);
        drag_modal(&ctx, screen, grab, grab + egui::vec2(-300.0, -120.0));
        let moved = settle(&ctx, screen);
        assert!(
            (moved.min - home.min - egui::vec2(-300.0, -120.0)).length() < 8.0,
            "dragged: {home:?} -> {moved:?}"
        );
        assert_eq!(settle(&ctx, screen).min, moved.min, "it stays");
        reset_layout(&ctx);
        let back = settle(&ctx, screen);
        assert!((back.min - home.min).length() < 2.0, "{home:?} {back:?}");
    }

    #[test]
    fn a_modal_is_resized_from_its_corner() {
        let screen = screen_1366();
        // One with a size of its own grows both ways; one that fits its
        // content grows wider but not taller.
        for (height, taller) in [(300.0, true), (0.0, false)] {
            let ctx = egui::Context::default();
            let settle = |ctx: &egui::Context| {
                let mut rect = egui::Rect::NOTHING;
                for _ in 0..4 {
                    rect = modal_frame_sized(ctx, screen, vec![], false, height).0;
                }
                rect
            };
            let home = settle(&ctx);
            let from = home.right_bottom() - egui::vec2(2.0, 2.0);
            let to = from + egui::vec2(160.0, 90.0);
            let step = |events| modal_frame_sized(&ctx, screen, events, false, height);
            step(vec![egui::Event::PointerMoved(from), click_at(from, true)]);
            for n in 1..=4 {
                step(vec![egui::Event::PointerMoved(
                    from + (to - from) * (n as f32 / 4.0),
                )]);
            }
            step(vec![click_at(to, false)]);
            let bigger = settle(&ctx);
            assert!(bigger.width() > home.width() + 100.0, "{home:?} {bigger:?}");
            assert_eq!(
                bigger.height() > home.height() + 50.0,
                taller,
                "{home:?} {bigger:?}"
            );
            assert!(screen.contains_rect(bigger), "{bigger:?}");
        }
    }

    #[test]
    fn a_click_outside_or_escape_closes_a_modal_and_a_click_inside_does_not() {
        let screen = screen_1366();
        let ctx = egui::Context::default();
        let home = settle(&ctx, screen);
        let inside = home.center();
        modal_frame(
            &ctx,
            screen,
            vec![egui::Event::PointerMoved(inside), click_at(inside, true)],
            true,
        );
        let (_, closed) = modal_frame(&ctx, screen, vec![click_at(inside, false)], true);
        assert!(!closed, "a click on the window itself is not outside");
        let outside = egui::pos2(30.0, 30.0);
        modal_frame(
            &ctx,
            screen,
            vec![egui::Event::PointerMoved(outside), click_at(outside, true)],
            true,
        );
        let (_, closed) = modal_frame(&ctx, screen, vec![click_at(outside, false)], true);
        assert!(closed, "a click on the dimmed ground closes it");
        let (_, closed) = modal_frame(
            &ctx,
            screen,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            true,
        );
        assert!(closed, "Escape closes it");
    }

    fn float_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        canvas: egui::Rect,
    ) -> egui::Rect {
        let mut rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(canvas),
                events,
                ..Default::default()
            },
            |ctx| {
                let at = egui::pos2(canvas.center().x, canvas.bottom() - MARGIN);
                Float::new("strip", canvas, egui::Align2::CENTER_BOTTOM, at).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label("A strip of tools, wide enough to grab by its edge");
                    });
                });
                rect = ctx.memory(|m| m.area_rect(id("strip"))).unwrap_or(rect);
            },
        );
        out.textures_delta.clear();
        rect
    }

    #[test]
    fn a_floating_card_follows_its_side_until_dragged_and_resets() {
        let canvas = screen_1366();
        let ctx = egui::Context::default();
        for _ in 0..3 {
            float_frame(&ctx, vec![], canvas);
        }
        let home = float_frame(&ctx, vec![], canvas);
        assert!(canvas.contains_rect(home), "{home:?}");
        assert!(
            (home.center().x - canvas.center().x).abs() < 1.5,
            "{home:?}"
        );
        // Grabbed by the frame's margin, not by the label.
        let grab = home.left_center() + egui::vec2(3.0, 0.0);
        let to = grab + egui::vec2(-200.0, -300.0);
        float_frame(
            &ctx,
            vec![egui::Event::PointerMoved(grab), click_at(grab, true)],
            canvas,
        );
        for step in 1..=4 {
            let at = grab + (to - grab) * (step as f32 / 4.0);
            float_frame(&ctx, vec![egui::Event::PointerMoved(at)], canvas);
        }
        float_frame(&ctx, vec![click_at(to, false)], canvas);
        let moved = float_frame(&ctx, vec![], canvas);
        assert!(
            (moved.min - home.min).length() > 150.0,
            "dragged: {home:?} -> {moved:?}"
        );
        assert_eq!(float_frame(&ctx, vec![], canvas).min, moved.min, "it stays");
        reset_layout(&ctx);
        float_frame(&ctx, vec![], canvas);
        let back = float_frame(&ctx, vec![], canvas);
        assert!((back.min - home.min).length() < 2.0, "{home:?} {back:?}");
    }

    #[test]
    fn a_moved_card_comes_back_inside_a_smaller_canvas() {
        let canvas = screen_1366();
        let ctx = egui::Context::default();
        let home = float_frame(&ctx, vec![], canvas);
        mark_moved(&ctx, id("strip"));
        place_all(&ctx, &BTreeMap::from([("strip".to_owned(), [1300, 740])]));
        float_frame(&ctx, vec![], canvas);
        let far = float_frame(&ctx, vec![], canvas);
        assert!(canvas.contains_rect(far), "{far:?} stays on the canvas");
        let _ = home;
    }
}

/// A window title "`prefix` `file name`" where a long file name is cut in the middle with an
/// ellipsis (the extension stays), so the title never runs over the window's own buttons.
pub(crate) fn file_title(prefix: &str, name: &str) -> String {
    const KEEP: usize = 44;
    let count = name.chars().count();
    if count <= KEEP {
        return format!("{prefix} {name}");
    }
    let ext_len = name
        .rfind('.')
        .map(|i| name[i..].chars().count())
        .filter(|n| *n <= 8)
        .unwrap_or(0);
    let tail: String = name.chars().skip(count - ext_len.max(6)).collect();
    let head: String = name
        .chars()
        .take(KEEP.saturating_sub(tail.chars().count() + 1))
        .collect();
    format!("{prefix} {head}\u{2026}{tail}")
}

#[cfg(test)]
mod file_title_tests {
    use super::file_title;

    #[test]
    fn a_short_name_is_kept_and_a_long_one_is_cut_in_the_middle() {
        assert_eq!(file_title("Import", "parts.csv"), "Import parts.csv");
        let t = file_title(
            "Import",
            "Devices-import-1867-with-a-very-long-name-from-the-plant.csv",
        );
        assert!(t.starts_with("Import Devices-import"), "{t}");
        assert!(t.ends_with("plant.csv") || t.ends_with(".csv"), "{t}");
        assert!(t.contains('\u{2026}'));
        assert!(t.chars().count() <= "Import ".len() + 45, "{t}");
    }
}
