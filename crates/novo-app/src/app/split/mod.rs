//! Split view: the work area shows several views side by side or stacked.
//!
//! A view is dragged from the workspace switcher in the top bar onto a pane
//! edge (split) or middle (replace). The focused pane is the workspace: the
//! rail, the inspector and the keys follow it.
//!
//! Each view reads its state from one field of [`NovoApp`] (`canvas` and
//! `current_page`, `cabinet`, `view3d`). The first pane of a kind uses that
//! field. A second pane of the same kind keeps its own [`ViewState`], which is
//! swapped into the field while that pane is drawn or has the focus, so every
//! pane has its own page, zoom, camera and display switches.

pub(super) mod layout;
mod linked;
mod sync;
#[cfg(test)]
mod tests;
mod wire;

use eframe::egui;
use novo_core::PageId;
use serde::{Deserialize, Serialize};

use self::layout::{Axis, MAX_PANES, Node, PaneId, Zone};
use super::workspace::Workspace;
use super::{Action, NovoApp, cabinet, view3d};
use crate::canvas::CanvasView;
use crate::editor_canvas::EditorCanvas;

/// The height of the line of controls over each pane.
const HEADER: f32 = 24.0;
/// The GPU ids of the second and later 3D views (the first one's is small).
const DUPLICATE_VIEW_ID: u64 = 0x5B17_0000;

/// What a second pane of one kind keeps for itself.
pub(super) enum ViewState {
    Schematic {
        canvas: Box<dyn CanvasView>,
        page: Option<PageId>,
    },
    Cabinet(Box<cabinet::CabinetState>),
    View3d(Box<view3d::View3dMode>),
}

struct Pane {
    id: PaneId,
    kind: Workspace,
    /// `None` while the pane's state is the app's own field.
    own: Option<ViewState>,
}

/// The split work area. Empty while one view fills the window.
#[derive(Default)]
pub(super) struct SplitState {
    tree: Option<Node>,
    panes: Vec<Pane>,
    focus: PaneId,
    next: PaneId,
    /// The view being dragged from the top bar.
    pub(super) dragging: Option<Workspace>,
    /// Where each pane was drawn last frame (header and body).
    rects: Vec<(PaneId, egui::Rect)>,
    sync: sync::Seen,
    wire: wire::SeenWire,
    pub(super) linked: linked::Linked,
}

/// The split as kept in the settings file.
#[derive(Serialize, Deserialize)]
struct Saved {
    tree: Node,
    panes: Vec<(PaneId, String)>,
    focus: PaneId,
}

/// The views that can be a pane. Commissioning is a mode of the whole window.
pub(super) fn splittable(kind: Workspace) -> bool {
    kind != Workspace::Commissioning
}

impl SplitState {
    pub(super) fn active(&self) -> bool {
        self.panes.len() > 1
    }

    fn pane(&self, id: PaneId) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id == id)
    }

    fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|p| p.id == id)
    }

    fn pane_of(&self, kind: Workspace) -> Option<PaneId> {
        self.panes.iter().find(|p| p.kind == kind).map(|p| p.id)
    }

    fn shows(&self, kind: Workspace) -> bool {
        self.pane_of(kind).is_some()
    }

    /// The parked canvases hear of a change made to the drawing elsewhere.
    pub(super) fn parked_canvases(&mut self) -> impl Iterator<Item = &mut Box<dyn CanvasView>> {
        self.panes.iter_mut().filter_map(|p| match &mut p.own {
            Some(ViewState::Schematic { canvas, .. }) => Some(canvas),
            _ => None,
        })
    }

    pub(super) fn set_text_floor(&mut self, px: f32) {
        for pane in &mut self.panes {
            match &mut pane.own {
                Some(ViewState::Schematic { canvas, .. }) => canvas.set_text_floor(px),
                Some(ViewState::Cabinet(c)) => c.set_text_floor(px),
                _ => {}
            }
        }
    }

    pub(super) fn restyle(&mut self) {
        for pane in &mut self.panes {
            match &mut pane.own {
                Some(ViewState::Schematic { canvas, .. }) => canvas.restyle(),
                Some(ViewState::Cabinet(c)) => c.restyle(),
                _ => {}
            }
        }
    }
}

/// Where a divider can be taken hold of: its bar, or 32 points across it for a finger.
fn grab_rect(bar: egui::Rect, axis: Axis, touch: bool) -> egui::Rect {
    if !touch {
        return bar;
    }
    let more = (32.0 - layout::DIVIDER) / 2.0;
    bar.expand2(match axis {
        Axis::Columns => egui::vec2(more, 0.0),
        Axis::Rows => egui::vec2(0.0, more),
    })
}

impl NovoApp {
    /// Exchanges a pane's own state with the field its view reads. Doing it
    /// twice puts both back.
    fn swap_view(&mut self, state: &mut ViewState) {
        match state {
            ViewState::Schematic { canvas, page } => {
                std::mem::swap(canvas, &mut self.canvas);
                std::mem::swap(page, &mut self.current_page);
            }
            ViewState::Cabinet(own) => {
                std::mem::swap(own.as_mut(), &mut self.cabinet);
                // One heat run and one EMC picture for the project, not one per pane.
                std::mem::swap(&mut own.heat, &mut self.cabinet.heat);
                std::mem::swap(&mut own.emc, &mut self.cabinet.emc);
            }
            ViewState::View3d(own) => std::mem::swap(own.as_mut(), &mut self.view3d),
        }
    }

    /// Gives pane `id` the app's field; the pane that had it keeps its state.
    fn make_live(&mut self, id: PaneId) {
        let Some(pane) = self.split.pane_mut(id) else {
            return;
        };
        let kind = pane.kind;
        let Some(mut state) = pane.own.take() else {
            return;
        };
        self.swap_view(&mut state);
        if let Some(had) = self
            .split
            .panes
            .iter_mut()
            .find(|p| p.id != id && p.kind == kind && p.own.is_none())
        {
            had.own = Some(state);
        }
    }

    /// A second state for a view of `kind`, starting from what the first shows.
    fn fresh_view(&mut self, kind: Workspace, id: PaneId) -> Option<ViewState> {
        Some(match kind {
            Workspace::Schematic => ViewState::Schematic {
                canvas: Box::new(EditorCanvas::default()),
                page: self.current_page,
            },
            Workspace::Cabinet => {
                let mut own = cabinet::CabinetState::new();
                own.location = self.cabinet.location.clone();
                ViewState::Cabinet(Box::new(own))
            }
            Workspace::View3d => {
                let mut own = view3d::View3dMode::default();
                own.view = novo_view3d::widget::View3d::new(DUPLICATE_VIEW_ID + u64::from(id));
                own.controls.layers = self.view3d.controls.layers;
                own.heat = self.view3d.heat;
                ViewState::View3d(Box::new(own))
            }
            Workspace::Reports | Workspace::Commissioning => return None,
        })
    }

    /// Moves the focus, and with it the workspace, to pane `id`.
    pub(super) fn focus_pane(&mut self, id: PaneId) {
        let Some(kind) = self.split.pane(id).map(|p| p.kind) else {
            return;
        };
        self.make_live(id);
        self.split.focus = id;
        self.follow_focus(kind);
        self.save_split();
    }

    /// The workspace follows the focused pane. The panels stay as they are,
    /// so the panes do not move under the pointer.
    fn follow_focus(&mut self, kind: Workspace) {
        self.workspace = kind;
        kind.id().clone_into(&mut self.settings.last_workspace);
        self.slot = self.slot_for(kind);
        self.settings.last_slot = self.slot.id().to_owned();
    }

    /// Starts a split of one pane, the view on screen.
    fn begin_split(&mut self) {
        if self.split.tree.is_some() {
            return;
        }
        self.store_layout();
        self.split.tree = Some(Node::Leaf(1));
        self.split.panes = vec![Pane {
            id: 1,
            kind: self.workspace,
            own: None,
        }];
        self.split.focus = 1;
        self.split.next = 2;
    }

    /// Back to one view filling the window: the focused one.
    pub(super) fn end_split(&mut self) {
        if self.split.tree.is_none() {
            return;
        }
        let focus = self.split.focus;
        self.make_live(focus);
        self.split = SplitState::default();
        self.settings.split_view.clear();
        let layout = self.layout_of(self.slot);
        self.apply_layout(&layout);
    }

    /// Shows `kind` on the `zone` side of pane `at` (the focused one when
    /// `None`), or in its place for [`Zone::Replace`].
    pub(super) fn open_in_split(&mut self, kind: Workspace, at: Option<PaneId>, zone: Zone) {
        if !splittable(kind) || self.workspace_unavailable(kind).is_some() {
            return;
        }
        if self.workspace == Workspace::Commissioning {
            self.switch_workspace(Workspace::Schematic);
        }
        if !self.split.active() {
            if zone == Zone::Replace {
                self.switch_workspace(kind);
                return;
            }
            self.begin_split();
        }
        let at = at.unwrap_or(self.split.focus);
        // There is one Reports view: it is pointed at, not shown twice.
        if kind == Workspace::Reports
            && let Some(there) = self.split.pane_of(kind)
        {
            self.focus_pane(there);
            return;
        }
        if zone == Zone::Replace {
            self.replace_pane(at, kind);
        } else if self.split.panes.len() < MAX_PANES {
            let id = self.split.next;
            let own = if self.split.shows(kind) {
                self.fresh_view(kind, id)
            } else {
                None
            };
            let split = self
                .split
                .tree
                .as_mut()
                .is_some_and(|tree| tree.split(at, zone, id));
            if split {
                self.split.next += 1;
                self.split.panes.push(Pane { id, kind, own });
                self.focus_pane(id);
            }
        } else {
            self.message(
                super::Level::Info,
                format!(
                    "At most {MAX_PANES} views at once. Drop on a view's middle to replace it."
                ),
            );
        }
        if !self.split.active() {
            self.end_split();
        }
    }

    /// Takes pane `id`'s view off it, handing the app's field to another pane
    /// of the same kind when there is one.
    fn release_view(&mut self, id: PaneId) {
        let Some(pane) = self.split.pane_mut(id) else {
            return;
        };
        let kind = pane.kind;
        if pane.own.take().is_some() {
            return;
        }
        let heir = self
            .split
            .panes
            .iter()
            .find(|p| p.id != id && p.kind == kind && p.own.is_some())
            .map(|p| p.id);
        if let Some(heir) = heir
            && let Some(mut state) = self.split.pane_mut(heir).and_then(|p| p.own.take())
        {
            self.swap_view(&mut state);
        }
    }

    /// Pane `id` shows `kind` instead.
    fn replace_pane(&mut self, id: PaneId, kind: Workspace) {
        if self.split.pane(id).is_none_or(|p| p.kind == kind) {
            self.focus_pane(id);
            return;
        }
        self.release_view(id);
        let own = if self
            .split
            .panes
            .iter()
            .any(|p| p.id != id && p.kind == kind)
        {
            self.fresh_view(kind, self.split.next)
        } else {
            None
        };
        self.split.next += 1;
        if let Some(pane) = self.split.pane_mut(id) {
            pane.kind = kind;
            pane.own = own;
        }
        self.split.focus = id;
        self.make_live(id);
        self.follow_focus(kind);
        self.save_split();
    }

    pub(super) fn close_pane(&mut self, id: PaneId) {
        if !self.split.active() {
            return;
        }
        self.release_view(id);
        self.split.panes.retain(|p| p.id != id);
        if let Some(tree) = &mut self.split.tree {
            tree.close(id);
        }
        if self.split.focus == id
            && let Some(next) = self.split.panes.first().map(|p| (p.id, p.kind))
        {
            self.split.focus = next.0;
            self.make_live(next.0);
            self.follow_focus(next.1);
        }
        if self.split.active() {
            self.save_split();
        } else {
            self.end_split();
        }
    }

    /// Asked to go to `kind` while split: the pane that shows it takes the
    /// focus, or the focused pane changes to it.
    pub(super) fn go_to_in_split(&mut self, kind: Workspace) {
        match self.split.pane_of(kind) {
            Some(id) => self.focus_pane(id),
            None => self.replace_pane(self.split.focus, kind),
        }
        // Live stays on while a pane can show it.
        if ![Workspace::Schematic, Workspace::Cabinet, Workspace::View3d]
            .iter()
            .any(|k| self.split.shows(*k))
        {
            self.wb.live.leave();
        }
    }

    fn save_split(&mut self) {
        let Some(tree) = &self.split.tree else {
            return;
        };
        let saved = Saved {
            tree: tree.clone(),
            panes: self
                .split
                .panes
                .iter()
                .map(|p| (p.id, p.kind.id().to_owned()))
                .collect(),
            focus: self.split.focus,
        };
        self.settings.split_view = serde_json::to_string(&saved).unwrap_or_default();
    }

    /// The split the app was closed with.
    pub(super) fn restore_split(&mut self) {
        if !self.is_open() || self.settings.split_view.is_empty() {
            return;
        }
        let Ok(saved) = serde_json::from_str::<Saved>(&self.settings.split_view) else {
            self.settings.split_view.clear();
            return;
        };
        let kinds: Option<Vec<(PaneId, Workspace)>> = saved
            .panes
            .iter()
            .map(|(id, kind)| Workspace::from_id(kind).map(|k| (*id, k)))
            .collect();
        let ids = saved.tree.panes();
        let Some(kinds) = kinds.filter(|k| {
            (2..=MAX_PANES).contains(&k.len())
                && k.len() == ids.len()
                && k.iter()
                    .all(|(id, kind)| ids.contains(id) && splittable(*kind))
        }) else {
            self.settings.split_view.clear();
            return;
        };
        let focus = kinds
            .iter()
            .find(|(id, _)| *id == saved.focus)
            .unwrap_or(&kinds[0]);
        let (focus, kind) = *focus;
        // The focused pane takes the app's field; other panes of its kind get their own.
        let mut taken = vec![kind];
        let mut panes = Vec::new();
        for &(id, k) in &kinds {
            let own = if id == focus || !taken.contains(&k) {
                if !taken.contains(&k) {
                    taken.push(k);
                }
                None
            } else {
                self.fresh_view(k, id)
            };
            panes.push(Pane { id, kind: k, own });
        }
        self.split.next = ids.iter().max().map_or(2, |m| m + 1);
        self.split.tree = Some(saved.tree);
        self.split.panes = panes;
        self.split.focus = focus;
        self.follow_focus(kind);
    }

    /// Another project: the second views start over.
    pub(super) fn split_document_replaced(&mut self) {
        let ids: Vec<(PaneId, Workspace)> = self
            .split
            .panes
            .iter()
            .filter(|p| p.own.is_some())
            .map(|p| (p.id, p.kind))
            .collect();
        for (id, kind) in ids {
            let mut own = self.fresh_view(kind, id);
            if let Some(ViewState::Schematic { page, .. }) = &mut own {
                *page = None;
            }
            if let Some(ViewState::Cabinet(c)) = &mut own {
                c.location = None;
            }
            if let Some(pane) = self.split.pane_mut(id) {
                pane.own = own;
            }
        }
        self.split.sync = Default::default();
        self.split.wire = Default::default();
    }

    /// A press in a pane that is not focused focuses it before anything is
    /// drawn, so the same click already acts there.
    fn focus_pressed_pane(&mut self, ui: &egui::Ui) {
        let Some(at) = ui.input(|i| {
            (i.pointer.any_pressed())
                .then(|| i.pointer.interact_pos())
                .flatten()
        }) else {
            return;
        };
        // A floating card over the panes takes its own clicks.
        if ui.ctx().layer_id_at(at).is_some_and(|l| l != ui.layer_id()) {
            return;
        }
        if let Some(id) = self
            .split
            .rects
            .iter()
            .find(|(_, r)| r.contains(at))
            .map(|(id, _)| *id)
            && id != self.split.focus
        {
            self.focus_pane(id);
        }
    }

    /// Draws the panes into the central area and returns the focused one's
    /// body, which the inspector and the canvas cards stand on.
    pub(super) fn split_show(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) -> egui::Rect {
        self.focus_pressed_pane(ui);
        let area = ui.max_rect();
        let Some(tree) = self.split.tree.clone() else {
            return area;
        };
        let (rects, dividers) = tree.place(area);
        self.split.rects.clone_from(&rects);
        let focus = self.split.focus;
        // Live for a Cabinet or 3D pane beside a focused schematic. With one of
        // those focused, the frame has already advanced it.
        if self.workspace == Workspace::Schematic
            && (self.split.shows(Workspace::Cabinet) || self.split.shows(Workspace::View3d))
        {
            self.live_tick(ui.ctx());
        }
        let mut focused_body = area;
        // Always in the same order: an order that followed the focus would give
        // the widgets new ids on the press that moves it, and lose the click.
        // What the focused view leaves for the rest of the frame (where its
        // canvas is) is put back after the others are drawn.
        let mut focused_canvas = None;
        for (id, rect) in rects {
            let header = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), HEADER));
            let body = egui::Rect::from_min_max(header.left_bottom(), rect.max);
            self.pane_body(ui, id, body, picked);
            if id == focus {
                focused_body = body;
                focused_canvas = self.wb.pointer.canvas_area;
            }
            self.pane_header(ui, id, header);
        }
        self.wb.pointer.canvas_area = focused_canvas.or(self.wb.pointer.canvas_area);
        for divider in dividers {
            self.divider(ui, &divider);
        }
        self.sync_split_selection();
        self.sync_split_wire();
        self.split.linked.turn(ui.ctx());
        focused_body
    }

    fn pane_body(
        &mut self,
        ui: &mut egui::Ui,
        id: PaneId,
        body: egui::Rect,
        picked: &mut Vec<Action>,
    ) {
        let focused = id == self.split.focus;
        let Some(pane) = self.split.pane_mut(id) else {
            return;
        };
        let kind = pane.kind;
        let mut own = pane.own.take();
        if let Some(state) = &mut own {
            self.swap_view(state);
        }
        let workspace = self.workspace;
        self.workspace = kind;
        // The keys and the floating cards are the focused view's alone.
        let held = (!focused).then(|| {
            super::panel::set_bare(ui.ctx(), true);
            ui.ctx().input_mut(|i| {
                let all = i.events.clone();
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key { .. }
                            | egui::Event::Text(_)
                            | egui::Event::Paste(_)
                            | egui::Event::Copy
                            | egui::Event::Cut
                    )
                });
                all
            })
        });
        let mut pane_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("split_pane", id))
                .max_rect(body),
        );
        pane_ui.set_clip_rect(body.intersect(ui.clip_rect()));
        if kind == Workspace::Schematic {
            if self.current_page.is_none() {
                self.fix_current_page();
            }
            self.sync_wiring_mode();
            self.sync_connect_mode();
            self.sync_menu_keys();
            self.sync_catalog();
            if !focused {
                self.live_pane_wires(ui.ctx());
            }
        }
        let pal = novo_theme::Palette::of_ctx(ui.ctx());
        match kind {
            Workspace::Reports => {
                pane_ui.painter().rect_filled(body, 0.0, pal.sunken);
            }
            Workspace::Cabinet => {
                pane_ui.painter().rect_filled(body, 0.0, pal.panel);
            }
            _ => {}
        }
        self.cabinet.canvas_rect = None;
        self.workspace_view(&mut pane_ui, picked);
        self.link_pane(&pane_ui, id, kind, body);
        if let Some(events) = held {
            ui.ctx().input_mut(|i| i.events = events);
            super::panel::set_bare(ui.ctx(), false);
        }
        // A view that asked to go somewhere else has moved the focus itself.
        if self.workspace == kind {
            self.workspace = workspace;
        }
        if let Some(mut state) = own {
            self.swap_view(&mut state);
            if let Some(pane) = self.split.pane_mut(id) {
                pane.own = Some(state);
            }
        }
    }

    fn pane_header(&mut self, ui: &mut egui::Ui, id: PaneId, rect: egui::Rect) {
        let Some(kind) = self.split.pane(id).map(|p| p.kind) else {
            return;
        };
        let pal = novo_theme::Palette::of_ctx(ui.ctx());
        let focused = id == self.split.focus;
        ui.painter().rect_filled(rect, 0.0, pal.panel);
        if focused {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0)),
                0.0,
                pal.accent,
            );
        }
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("split_header", id))
                .max_rect(rect.shrink2(egui::vec2(6.0, 2.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let mut replace = None;
        let mut beside = None;
        let title = egui::RichText::new(format!("{} ⏷", kind.label()))
            .size(12.0)
            .color(if focused {
                pal.text_strong
            } else {
                pal.text_secondary
            });
        row.menu_button(title, |ui| {
            for other in Workspace::ALL.into_iter().filter(|w| splittable(*w)) {
                if ui.radio(other == kind, other.label()).clicked() {
                    replace = Some(other);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Split right").clicked() {
                beside = Some(Zone::Right);
                ui.close();
            }
            if ui.button("Split down").clicked() {
                beside = Some(Zone::Bottom);
                ui.close();
            }
        });
        let mut close = false;
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close = ui
                .add(egui::Button::new(novo_theme::icons::X).frame(false))
                .on_hover_text("Close this view")
                .clicked();
        });
        if close {
            self.close_pane(id);
        } else if let Some(other) = replace {
            self.open_in_split(other, Some(id), Zone::Replace);
        } else if let Some(zone) = beside {
            self.open_in_split(kind, Some(id), zone);
        }
    }

    fn divider(&mut self, ui: &mut egui::Ui, divider: &layout::Divider) {
        let id = ui.id().with(("split_divider", &divider.path));
        // The bar stays thin; at touch density a finger may miss it by a bit.
        let grab = grab_rect(
            divider.bar,
            divider.axis,
            ui.spacing().interact_size.y >= novo_canvas::widget::TOUCH_ROW_HEIGHT,
        );
        let response = ui.interact(grab, id, egui::Sense::click_and_drag());
        let cursor = match divider.axis {
            Axis::Columns => egui::CursorIcon::ResizeHorizontal,
            Axis::Rows => egui::CursorIcon::ResizeVertical,
        };
        let pal = novo_theme::Palette::of_ctx(ui.ctx());
        let active = response.hovered() || response.dragged();
        ui.painter().rect_filled(
            divider.bar,
            0.0,
            if active { pal.accent } else { pal.sunken },
        );
        let response = response.on_hover_and_drag_cursor(cursor);
        let mut ratio = None;
        if response.double_clicked() {
            ratio = Some(0.5);
        } else if response.dragged()
            && let Some(at) = response.interact_pointer_pos()
        {
            let (at, start, length) = match divider.axis {
                Axis::Columns => (at.x, divider.area.left(), divider.area.width()),
                Axis::Rows => (at.y, divider.area.top(), divider.area.height()),
            };
            ratio =
                Some((at - start - layout::DIVIDER / 2.0) / (length - layout::DIVIDER).max(1.0));
        }
        if let Some(ratio) = ratio
            && let Some(tree) = &mut self.split.tree
        {
            tree.set_ratio(&divider.path, ratio);
            self.save_split();
        }
    }

    /// While a view is dragged from the top bar: shows where it would go, and
    /// puts it there on release. `area` is the central area.
    pub(super) fn split_drag(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let Some(kind) = self.split.dragging else {
            return;
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || !self.is_open() {
            self.split.dragging = None;
            return;
        }
        // A lifting finger takes `latest_pos` away in the release frame.
        let (at, down) = ctx.input(|i| {
            (
                i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()),
                i.pointer.primary_down(),
            )
        });
        let target = at.filter(|p| area.contains(*p)).map(|p| {
            let (pane, rect) = if self.split.active() {
                self.split
                    .rects
                    .iter()
                    .find(|(_, r)| r.contains(p))
                    .map_or((None, area), |(id, r)| (Some(*id), *r))
            } else {
                (None, area)
            };
            let mut zone = layout::zone_at(rect, p);
            if self.split.panes.len() >= MAX_PANES {
                zone = Zone::Replace;
            }
            (pane, rect, zone)
        });
        let pal = novo_theme::Palette::of_ctx(ctx);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("split_drag"),
        ));
        if let Some((_, rect, zone)) = target {
            let shown = layout::zone_rect(rect, zone).shrink(3.0);
            painter.rect_filled(shown, 6.0, pal.accent.gamma_multiply(0.22));
            painter.rect_stroke(
                shown,
                6.0,
                egui::Stroke::new(2.0, pal.accent),
                egui::StrokeKind::Inside,
            );
            let what = if zone == Zone::Replace {
                format!("Show {} here", kind.label())
            } else {
                format!("Open {} here", kind.label())
            };
            painter.text(
                shown.center(),
                egui::Align2::CENTER_CENTER,
                what,
                egui::FontId::proportional(15.0),
                pal.text_strong,
            );
        }
        if let Some(at) = at {
            painter.text(
                at + egui::vec2(14.0, 14.0),
                egui::Align2::LEFT_TOP,
                kind.label(),
                egui::FontId::proportional(12.0),
                pal.text_strong,
            );
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        ctx.request_repaint();
        if !down {
            self.split.dragging = None;
            if let Some((pane, _, zone)) = target {
                self.open_in_split(kind, pane, zone);
            }
        }
    }
}

#[cfg(test)]
mod grab_tests {
    use super::*;

    #[test]
    fn a_finger_gets_a_wider_divider() {
        let bar =
            egui::Rect::from_min_size(egui::pos2(400.0, 0.0), egui::vec2(layout::DIVIDER, 600.0));
        assert_eq!(grab_rect(bar, Axis::Columns, false), bar);
        let wide = grab_rect(bar, Axis::Columns, true);
        assert_eq!((wide.width(), wide.height()), (32.0, 600.0));
        assert_eq!(wide.center(), bar.center());
    }
}
