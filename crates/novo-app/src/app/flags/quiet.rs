//! The quiet policy for problem markers (readiness plan 5.6): incomplete work
//! in progress does not warn. A new symbol has no part, no tag and free pins
//! yet; that is not a problem, it is a drawing being made. Those findings stay
//! in the Problems list but draw no triangle (and are not counted by the pill)
//! until the person asks for the full picture: saving, stepping through the
//! problems with F8, or opening the Issues list. The next edit makes them
//! quiet again. Real errors (red) and calculation, safety, EMC and Cabinet
//! findings are never quiet.

use novo_checks::ProblemKind;
use novo_flags::{FlagDraft, Severity, Source};

use crate::app::NovoApp;

/// Check kinds that only say a piece of work is not finished yet.
const UNFINISHED: [ProblemKind; 8] = [
    ProblemKind::UnconnectedPin,
    ProblemKind::MissingPart,
    ProblemKind::UntaggedDevice,
    ProblemKind::NoMainFunction,
    ProblemKind::OpenWire,
    ProblemKind::LoneInterruption,
    ProblemKind::PinNames,
    ProblemKind::GuessedWire,
];

/// True for a yellow finding that only says work is unfinished.
pub(in crate::app) fn in_progress(draft: &FlagDraft) -> bool {
    if draft.severity != Severity::Yellow {
        return false;
    }
    match &draft.source {
        Source::Issues(key) => UNFINISHED.iter().any(|k| k.key() == key),
        _ => false,
    }
}

impl NovoApp {
    /// Shows the unfinished-work triangles for the current revision of the project.
    pub(in crate::app) fn reveal_problems(&mut self) {
        self.wb.flags.revealed_at = self.backend.document().map(|d| d.project().revision());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_flags::{Anchor, Detail, Life};

    fn draft(severity: Severity, source: Source) -> FlagDraft {
        FlagDraft {
            severity,
            unchecked: false,
            source,
            rule: String::new(),
            anchors: vec![Anchor::Project],
            title: "t".into(),
            detail: Detail::new(["d".to_owned()]),
            actions: Vec::new(),
            waiver_key: None,
            life: Life::Live,
        }
    }

    #[test]
    fn unfinished_work_is_quiet_but_errors_and_calculations_are_not() {
        let key = ProblemKind::MissingPart.key().to_owned();
        assert!(in_progress(&draft(
            Severity::Yellow,
            Source::Issues(key.clone())
        )));
        assert!(!in_progress(&draft(Severity::Red, Source::Issues(key))));
        let dup = ProblemKind::DuplicateTag.key().to_owned();
        assert!(!in_progress(&draft(Severity::Yellow, Source::Issues(dup))));
        assert!(!in_progress(&draft(Severity::Yellow, Source::Calc)));
        assert!(!in_progress(&draft(Severity::Yellow, Source::Layout)));
    }
}
