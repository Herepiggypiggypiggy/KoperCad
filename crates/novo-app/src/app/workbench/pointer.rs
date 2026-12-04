//! The pointer and the place wheel: wheel, held keys, Space pan, pointer in the world, hover and canvas area.

/// The pointer and the place wheel: wheel, held keys, Space pan, pointer in the world, hover and canvas area.
#[derive(Default)]
pub(crate) struct PointerState {
    /// The place wheel, when open.
    pub(in crate::app) wheel: Option<crate::app::wheel::Wheel>,
    /// A key that opens the wheel went down at this time (egui seconds),
    /// with the keys then held: a tap runs novo_xref::Place, a hold opens the wheel.
    pub(in crate::app) place_hold: Option<(f64, Vec<eframe::egui::Key>)>,
    /// The keys of a hold that opened the wheel, and since when all were up.
    pub(in crate::app) place_latch: Option<(Vec<eframe::egui::Key>, Option<f64>)>,
    /// Where the pointer was when Space went down, until it comes up.
    pub(in crate::app) space_down: Option<eframe::egui::Pos2>,
    /// Where a Space-held pan last moved the drawing from, once the
    /// pointer has gone more than 4 px from `space_down`.
    pub(in crate::app) space_pan: Option<eframe::egui::Pos2>,
    /// The pointer on the drawing (mm), when it is over the canvas.
    pub(in crate::app) world: Option<novo_core::Point>,
    /// The page and place where the pointer was last over the drawing; kept
    /// after it leaves, for a circuit placed from a panel to land there.
    pub(in crate::app) last: Option<(novo_core::PageId, novo_core::Point)>,
    /// What the pointer rests on in a list (an outline wire or cable row, an
    /// Inspector relation): lit on the drawing, when it is on the open page,
    /// until the next frame sets it again.
    pub(in crate::app) hover_preview: Vec<novo_core::AnyId>,
    /// The drawing's layer and rect last frame: a focused widget there is
    /// the canvas, anywhere else a panel.
    pub(in crate::app) canvas_area: Option<(eframe::egui::LayerId, eframe::egui::Rect)>,
}
