//! The revision windows: Issue revision, Restore page, Handover, Compare revisions and Revision history.

/// The revision windows: Issue revision, Restore page, Handover and Compare revisions.
#[derive(Default)]
pub(crate) struct RevisionWindows {
    /// The Issue revision window, while it is open.
    pub(in crate::app) issue: Option<crate::app::revisions::IssueDraft>,
    pub(in crate::app) restore: Option<crate::app::revisions::RestoreAsk>,
    pub(in crate::app) handover: Option<crate::app::handover::HandoverAsk>,
    /// The question before writing ticked the review notes in.
    pub(in crate::app) handover_notes: bool,
    /// The Compare revisions window, while it is open.
    pub(in crate::app) compare: Option<crate::app::compare::CompareWindow>,
    /// The Pages by revision window, while it is open.
    pub(in crate::app) matrix: Option<crate::app::revision_matrix::MatrixWindow>,
    /// The Backups window, while it is open.
    pub(in crate::app) backups: Option<crate::app::backups::BackupsWindow>,
    /// The Revision history window, while it is open.
    pub(in crate::app) history: Option<crate::app::revision_history::HistoryWindow>,
}
