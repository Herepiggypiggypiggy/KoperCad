//! The linked cursor: what the pointer is on in one pane is marked in the
//! others. Two drawings share a crosshair at the same sheet position, and the
//! device under the pointer gets a ring in every view that draws it.

use eframe::egui;
use novo_canvas::model::item_id;
use novo_canvas::{ItemId, Vec2, Viewport};
use novo_core::{AnyId, Device, DeviceId, SymbolInstance};

use super::layout::PaneId;
use crate::app::NovoApp;
use crate::app::workspace::Workspace;

/// What the pointer is on, as one pane saw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct Hover {
    pub(in crate::app) pane: PaneId,
    pub(in crate::app) device: Option<DeviceId>,
    /// The sheet position, when the pointer is over a drawing.
    pub(in crate::app) sheet: Option<Vec2>,
}

/// The hover of this frame and of the one before. Panes are drawn one after
/// another, so a pane marks what was under the pointer on the last frame.
#[derive(Default)]
pub(in crate::app) struct Linked {
    pub(in crate::app) shown: Option<Hover>,
    next: Option<Hover>,
}

impl Linked {
    pub(super) fn turn(&mut self, ctx: &egui::Context) {
        let next = self.next.take();
        if next != self.shown {
            self.shown = next;
            ctx.request_repaint();
        }
    }
}

/// Where a world rectangle stands on screen for a canvas at `origin`.
fn on_screen(viewport: &Viewport, origin: egui::Pos2, min: Vec2, max: Vec2) -> egui::Rect {
    let at = |w: Vec2| {
        let s = viewport.world_to_screen(w);
        egui::pos2(origin.x + s.x, origin.y + s.y)
    };
    egui::Rect::from_two_pos(at(min), at(max))
}

fn ring(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    painter.rect_stroke(
        rect.expand(4.0),
        4.0,
        egui::Stroke::new(2.0, color),
        egui::StrokeKind::Outside,
    );
}

impl NovoApp {
    /// Called for each pane right after its view is drawn, with its state
    /// still in the app's fields.
    pub(super) fn link_pane(
        &mut self,
        ui: &egui::Ui,
        id: PaneId,
        kind: Workspace,
        body: egui::Rect,
    ) {
        // A floating card over the pane takes the pointer.
        let pointer = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|p| body.contains(*p))
            .filter(|p| ui.ctx().layer_id_at(*p).is_none_or(|l| l == ui.layer_id()));
        match kind {
            Workspace::Schematic => self.link_drawing(ui, id, pointer),
            Workspace::Cabinet => self.link_cabinet(ui, id, pointer),
            _ => {}
        }
    }

    fn link_drawing(&mut self, ui: &egui::Ui, id: PaneId, pointer: Option<egui::Pos2>) {
        let Some((_, area)) = self.wb.pointer.canvas_area else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let page = self.current_page;
        let Some(view) = self.canvas.schematic() else {
            return;
        };
        let viewport = view.canvas.viewport;
        let rect =
            egui::Rect::from_min_size(area.min, egui::vec2(viewport.size.x, viewport.size.y));
        if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
            let at = p - rect.min;
            let device = view
                .canvas
                .hovered()
                .and_then(|item| view.scene()?.model_id(item))
                .and_then(|found| match found {
                    AnyId::Symbol(s) => project.get::<SymbolInstance>(s)?.device(),
                    _ => None,
                });
            self.split.linked.next = Some(Hover {
                pane: id,
                device,
                sheet: Some(viewport.screen_to_world(Vec2::new(at.x, at.y))),
            });
            return;
        }
        let Some(hover) = self.split.linked.shown.filter(|h| h.pane != id) else {
            return;
        };
        let pal = novo_theme::Palette::of_ctx(ui.ctx());
        let painter = ui.painter_at(rect);
        if let Some(world) = hover.sheet {
            let at = on_screen(&viewport, rect.min, world, world).min;
            let line = egui::Stroke::new(1.0, pal.accent.gamma_multiply(0.7));
            painter.hline(rect.x_range(), at.y, line);
            painter.vline(at.x, rect.y_range(), line);
        }
        let (Some(device), Some(scene)) = (hover.device, view.scene()) else {
            return;
        };
        for symbol in project
            .symbols()
            .filter(|s| Some(s.page) == page && s.device() == Some(device))
        {
            if let Some(b) = scene.scene().item_bounds(item_id(AnyId::Symbol(symbol.id))) {
                ring(
                    &painter,
                    on_screen(&viewport, rect.min, b.min, b.max),
                    pal.accent,
                );
            }
        }
    }

    fn link_cabinet(&mut self, ui: &egui::Ui, id: PaneId, pointer: Option<egui::Pos2>) {
        let Some(rect) = self.cabinet.canvas_rect else {
            return;
        };
        let viewport = self.cabinet.view.viewport;
        if pointer.is_some_and(|p| rect.contains(p)) {
            let device = self
                .cabinet
                .view
                .hovered()
                .and_then(novo_canvas::cabinet::box_of)
                .map(DeviceId::from)
                .filter(|d| {
                    self.backend
                        .document()
                        .is_some_and(|doc| doc.project().get::<Device>(*d).is_some())
                });
            self.split.linked.next = Some(Hover {
                pane: id,
                device,
                sheet: None,
            });
            return;
        }
        let Some(device) = self
            .split
            .linked
            .shown
            .filter(|h| h.pane != id)
            .and_then(|h| h.device)
        else {
            return;
        };
        let item: ItemId = novo_canvas::cabinet::box_item(device.raw());
        if let Some(b) = self.cabinet.scene.scene().item_bounds(item) {
            let pal = novo_theme::Palette::of_ctx(ui.ctx());
            let painter = ui.painter_at(rect);
            ring(
                &painter,
                on_screen(&viewport, rect.min, b.min, b.max),
                pal.accent,
            );
        }
    }
}
