//! The macro windows: the browser, Save as macro, novo_xref::Place macro and the parameter editor.

/// The macro windows: the browser, Save as macro, novo_xref::Place macro and the parameter editor.
#[derive(Default)]
pub(crate) struct MacroWindows {
    /// The macro browser window.
    pub(in crate::app) browser: crate::app::macros::browser::MacroBrowser,
    /// The Save as macro window, while it is open.
    pub(in crate::app) save: Option<crate::app::macros::actions::SaveDraft>,
    /// The novo_xref::Place macro window.
    pub(in crate::app) place: crate::app::macros::actions::PlaceWindow,
    /// The Edit macro parameters window.
    pub(in crate::app) editor: crate::app::macros::editor::MacroEditor,
}
