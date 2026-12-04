//! Jumping: the history, pending jumps and items, occurrences and the terminal proposals shown.

/// Jumping: the history, pending jumps and items, occurrences and the terminal proposals shown.
#[derive(Default)]
pub(crate) struct Navigation {
    pub(in crate::app) nav: novo_xref::Navigator,
    /// Where to select and centre once the canvas shows its page.
    pub(in crate::app) pending: Option<novo_xref::Place>,
    /// A jump a double click on a cross reference asked for while the
    /// canvas was still showing the old page; made after it, so the new
    /// page selects its target (see `follow_note_jump`).
    pub(in crate::app) deferred: Option<novo_xref::Place>,
    /// An item to select and centre once its page is shown (a row of the
    /// Changes list).
    pub(in crate::app) item: Option<(novo_core::PageId, novo_core::AnyId)>,
    /// Several items to select together on a page, once it is shown (a
    /// cable's core wires from the outline).
    pub(in crate::app) items: Option<(novo_core::PageId, Vec<novo_core::AnyId>)>,
    /// Shift+G: every occurrence of the selection's device.
    pub(in crate::app) occurrences: Option<Vec<novo_xref::Reference>>,
    /// The terminal proposal Enter accepts, an index into this page's.
    pub(in crate::app) proposal: usize,
    /// The proposal the last accept only brought into view: the next accept
    /// takes it even if the view has not settled on it yet.
    pub(in crate::app) proposal_revealed: Option<usize>,
}
