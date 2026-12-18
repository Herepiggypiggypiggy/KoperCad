//! The guard of the tie command: with nothing selected it ties nothing (M1, SO-04).

use novo_core::AnyId;

use super::super::{Level, NovoApp};

impl NovoApp {
    /// True, after refusing, when the selection holds no device or wire: the command ties what
    /// is selected, never the whole page by default (the page is tied from the options window).
    pub(super) fn refuse_tie_without_selection(&mut self) -> bool {
        let picked = self
            .tie_targets()
            .iter()
            .any(|t| !matches!(t, AnyId::Page(_)));
        if !picked {
            self.refuse_tool(
                Level::Warning,
                "Nothing is selected, so nothing was tied. Select the devices or wires first, then run tie again",
            );
        }
        !picked
    }
}
