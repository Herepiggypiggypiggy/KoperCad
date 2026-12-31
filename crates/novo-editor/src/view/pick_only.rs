//! What a click or a box on the page picks: everything, or only symbols, only wires or only texts.
//! On a full page the box round a row of texts takes the wires behind them too, and a click on a
//! wire that runs through a symbol takes the symbol.
//!
//! The rest of the page stays drawn; its layers are locked while nothing but selecting is going
//! on, so that a wire can still be drawn to a symbol while only texts are picked.

use novo_canvas::model::PageScene;

/// What a click picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickOnly {
    #[default]
    Everything,
    /// Devices, terminals and junctions.
    Symbols,
    Wires,
    /// Free texts, frames, tables and pictures.
    Texts,
}

impl PickOnly {
    pub const ALL: [PickOnly; 4] = [
        PickOnly::Everything,
        PickOnly::Symbols,
        PickOnly::Wires,
        PickOnly::Texts,
    ];

    pub(super) fn wires(self) -> bool {
        matches!(self, PickOnly::Everything | PickOnly::Wires)
    }

    /// Locks the layers this leaves out, or none with a tool in hand.
    pub(super) fn apply(self, scene: &mut PageScene, tool: bool) {
        let layers = scene.layers();
        for (layer, on) in [
            (
                layers.symbols,
                matches!(self, PickOnly::Everything | PickOnly::Symbols),
            ),
            (layers.wires, self.wires()),
            (
                layers.texts,
                matches!(self, PickOnly::Everything | PickOnly::Texts),
            ),
        ] {
            let locked = !on && !tool;
            // Asking for a layer to change it draws the page again.
            if scene
                .scene()
                .layer(layer)
                .is_some_and(|l| l.locked != locked)
                && let Some(layer) = scene.scene_mut().layer_mut(layer)
            {
                layer.locked = locked;
            }
        }
    }
}
