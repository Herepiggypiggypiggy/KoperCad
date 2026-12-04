//! Selection, place and command-context accessors of the app.

use novo_core::{AnyId, DeviceId, Document, SymbolId};
use novo_symbols::Library;
use novo_workflow::commands::Context;

use novo_xref::Place;

use crate::app::NovoApp;
use crate::app::workspace::Workspace;

impl NovoApp {
    pub(in crate::app) fn library(&self) -> Option<&Library> {
        self.canvas
            .schematic_ref()
            .map(|view| view.editor.catalog.library())
    }

    /// The canvas selection as model ids.
    pub fn selection(&self) -> Vec<AnyId> {
        self.canvas
            .schematic_ref()
            .map(|view| view.selection())
            .unwrap_or_default()
    }

    pub(in crate::app) fn selected_symbol(&self) -> Option<SymbolId> {
        match self.selection().as_slice() {
            [AnyId::Symbol(s)] => Some(*s),
            _ => None,
        }
    }

    /// How many symbols are selected (a link needs a contact and a coil).
    pub(in crate::app) fn selected_symbol_count(&self) -> usize {
        self.selection()
            .iter()
            .filter(|id| matches!(id, AnyId::Symbol(_)))
            .count()
    }

    pub(in crate::app) fn here(&self) -> Option<Place> {
        Some(Place {
            page: self.current_page?,
            symbol: self.selected_symbol(),
        })
    }

    /// What availability in the command field is decided on.
    pub(in crate::app) fn command_context(&self) -> Context {
        let doc = self.backend.document();
        let selection = self.selection();
        let devices = doc.map_or(0, |d| {
            let project = d.project();
            let mut devices: Vec<DeviceId> = selection
                .iter()
                .filter_map(|&id| novo_editor::edit::device_of(project, id))
                .collect();
            devices.dedup();
            devices.len()
        });
        Context {
            has_project: doc.is_some(),
            has_page: self.current_page.is_some(),
            selection: selection.len(),
            has_device: devices == 1,
            has_devices: !self.probe_devices().is_empty(),
            can_undo: doc.is_some_and(Document::can_undo),
            can_redo: doc.is_some_and(Document::can_redo),
            // Paste from the menu and the command field uses the last copy made
            // here (a key press reads the system clipboard itself).
            clipboard: self.wb.clip.last.is_some(),
            can_go_back: self.wb.jump.nav.history.can_go_back(),
            can_go_forward: self.wb.jump.nav.history.can_go_forward(),
            workspace_prefix: match self.workspace() {
                Workspace::Cabinet => "cabinet.",
                Workspace::View3d => "view.3d",
                _ => "",
            },
        }
    }

    // ------------------------------------------------------------------
}
