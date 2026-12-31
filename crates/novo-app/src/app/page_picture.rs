//! A read-only picture of a page inside a window: the drawing of any state of the project (a plan
//! not applied yet, a revision), with marks on what matters. Pan and zoom work as on the canvas.

use std::sync::LazyLock;

use eframe::egui;
use novo_canvas::Aabb;
use novo_canvas::marks::{Mark, MarkKind};
use novo_canvas::model::{ModelStyle, PageScene, PlaceholderArt, SymbolArt, item_id};
use novo_canvas::scene::Scene;
use novo_canvas::widget::CanvasView;
use novo_core::{AnyId, PageId, Project};
use novo_editor::Catalog;
use novo_editor::art::LibraryArt;
use novo_symbols::Library;

use super::NovoApp;

/// The symbols of the schematic view, or the built-in ones without one.
pub(super) fn catalog_of(view: Option<&novo_editor::view::SchematicView>) -> &Catalog {
    static BUILTIN: LazyLock<Catalog> = LazyLock::new(Catalog::builtin);
    view.map_or(&BUILTIN, |view| &view.editor.catalog)
}

impl NovoApp {
    /// The symbols the editor places from.
    pub(super) fn editor_catalog(&self) -> &Catalog {
        catalog_of(self.canvas.schematic_ref())
    }
}

/// The scene of `page` in the look of the schematic.
pub(super) fn scene_of(project: &Project, page: PageId, library: Option<&Library>) -> PageScene {
    // As on paper: no dots and corners kept large for the pointer.
    let style = ModelStyle {
        corner_half: 0.0,
        junction_min_px: 0.0,
        pin_joint_min_px: 0.0,
        wire_key: None,
        ..crate::theme::model_style()
    };
    let draw = |art: &dyn SymbolArt| {
        let mut scene = PageScene::new(project, page, art);
        scene.set_style(style, project, art);
        scene
    };
    match library {
        Some(lib) => draw(&LibraryArt::new(lib, style.symbol)),
        None => draw(&PlaceholderArt),
    }
}

/// The canvas and the scene on it.
pub(super) struct PagePicture {
    pub(super) canvas: CanvasView,
    scene: Option<Scene>,
    /// The part of the page to show, until it is shown.
    focus: Option<Aabb>,
}

impl PagePicture {
    pub(super) fn new() -> Self {
        let mut canvas = CanvasView::new();
        canvas.style = crate::theme::canvas_style();
        canvas.bold_family = Some(novo_theme::fonts::strong_family());
        // Texts at their true size: enlarged ones run out of their cells in a small picture.
        canvas.min_text_px = 0.0;
        canvas.grid.visible = false;
        PagePicture {
            canvas,
            scene: None,
            focus: None,
        }
    }

    /// Draws `scene` from now on. `refit` shows the whole sheet again; without it the view stays
    /// where the person put it.
    pub(super) fn set(&mut self, scene: Scene, refit: bool) {
        self.scene = Some(scene);
        self.canvas.marks.list.clear();
        if refit {
            self.canvas.zoom_to_fit();
        }
    }

    /// Shows `area` of the page (mm) as large as it fits.
    pub(super) fn focus(&mut self, area: Aabb) {
        self.focus = Some(area);
    }

    /// Outlines `ids` in the colour of a change.
    pub(super) fn mark(&mut self, ids: impl IntoIterator<Item = AnyId>, text: &str) {
        self.canvas.marks.list = ids
            .into_iter()
            .map(|id| {
                let mut mark = Mark::on(MarkKind::Modified, item_id(id));
                mark.text = text.to_owned();
                mark
            })
            .collect();
    }

    #[cfg(test)]
    pub(super) fn marked(&self) -> usize {
        self.canvas.marks.list.len()
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, height: f32) {
        let Some(scene) = &self.scene else {
            return;
        };
        let size = egui::vec2(ui.available_width(), height);
        if let Some(area) = self.focus.take() {
            let mm = area.max - area.min;
            let zoom = (size.x / mm.x.max(1.0)).min(size.y / mm.y.max(1.0));
            self.canvas.set_view((area.min + area.max) * 0.5, zoom);
        }
        ui.allocate_ui(size, |ui| {
            self.canvas.show(ui, scene);
        });
    }
}
