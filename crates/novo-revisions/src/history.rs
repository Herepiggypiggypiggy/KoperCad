//! The revision history as one list: who issued each revision, when and
//! why, and how much changed since the one before it.

use std::fmt::Display;

use novo_core::{AnyId, Project, RevisionId};

use crate::ChangeKind;

/// How many objects were added, changed and removed between two states.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
}

impl Counts {
    /// Whether nothing differs.
    pub fn is_none(&self) -> bool {
        self.added + self.changed + self.removed == 0
    }
}

/// One revision of the history.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub id: RevisionId,
    pub index: String,
    pub date: String,
    pub author: String,
    pub description: String,
    /// The longer note on why it was issued; may be empty.
    pub note: String,
    /// The revision before it, in issue order.
    pub previous: Option<RevisionId>,
    /// What changed since [`previous`](Self::previous): `None` for the first
    /// revision, and when one of the two has no readable kept copy.
    pub changes: Option<Counts>,
    /// Whether this revision has a kept copy to compare with or restore.
    pub stored: bool,
}

/// The history of a project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    /// Newest first.
    pub entries: Vec<HistoryEntry>,
    /// What changed since the latest revision and is not issued yet; `None`
    /// without a revision, or when its copy cannot be read.
    pub pending: Option<Counts>,
}

/// Builds the history of `current`. `snapshot` reads a kept snapshot; each
/// one is read once.
pub fn history<E: Display>(
    current: &Project,
    mut snapshot: impl FnMut(RevisionId) -> Result<Option<Project>, E>,
) -> History {
    let count = |before: &Project, after: &Project| -> Counts {
        let set = crate::diff(before, after);
        let mut counts = Counts {
            // The project's name and the other title block fields are no objects.
            changed: crate::fields::info_changes(before, after, &set.info).len(),
            ..Counts::default()
        };
        for change in crate::list_of(&set, before, after)
            .into_iter()
            .filter(|c| !matches!(c.id, AnyId::Revision(_)))
        {
            match change.kind {
                ChangeKind::Added => counts.added += 1,
                ChangeKind::Removed => counts.removed += 1,
                ChangeKind::Changed { .. } => counts.changed += 1,
            }
        }
        counts
    };
    let mut entries = Vec::new();
    let mut before: Option<(RevisionId, Option<Project>)> = None;
    for revision in current.revisions() {
        let kept = snapshot(revision.id).ok().flatten();
        let previous = before.as_ref().map(|(id, _)| *id);
        let changes = match (&before, &kept) {
            (Some((_, Some(old))), Some(new)) => Some(count(old, new)),
            _ => None,
        };
        entries.push(HistoryEntry {
            id: revision.id,
            index: revision.index.clone(),
            date: revision.date.clone(),
            author: revision.author.clone(),
            description: revision.description.clone(),
            note: revision.note().to_owned(),
            previous,
            changes,
            stored: kept.is_some(),
        });
        before = Some((revision.id, kept));
    }
    let pending = before
        .and_then(|(_, kept)| kept)
        .map(|kept| count(&kept, current));
    entries.reverse();
    History { entries, pending }
}
