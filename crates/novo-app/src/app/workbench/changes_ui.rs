//! The changes view and whether it was closed.

/// The changes view and whether it was closed.
#[derive(Default)]
pub(crate) struct ChangesState {
    /// Changes mode, while it is on.
    pub(in crate::app) mode: Option<crate::app::changes::ChangesMode>,
    /// The card's close was clicked while the outline shows Changes: the tab
    /// then waits for "Turn on" instead of switching the mode back on.
    pub(in crate::app) closed: bool,
}
