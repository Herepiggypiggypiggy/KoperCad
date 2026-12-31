//! The issue pill and problem list: results, the check job, row layout, flash and waiving.

/// What the "This page" answers were worked out from: the revision, the page, and where the
/// results lie and how many they are.
pub(in crate::app) type HereKey = (u64, novo_core::PageId, usize, usize);

/// The issue pill and problem list: results, the check job, row layout, flash and waiving.
pub(crate) struct IssueState {
    /// "Copy list" was pressed: the rows as shown go to the clipboard once they are built.
    pub(in crate::app) copy_asked: bool,
    /// When the list was last copied: the button says so for a moment.
    pub(in crate::app) copied_at: Option<std::time::Instant>,
    /// When the last one-click repair ran.
    pub(in crate::app) repaired_at: Option<std::time::Instant>,
    /// For each shown problem, whether it stands on the "This page" page.
    pub(in crate::app) here: Option<(HereKey, Vec<bool>)>,
    /// Design-check results for one project revision.
    pub(in crate::app) problems: Option<(u64, Vec<novo_checks::Problem>)>,
    /// The waived problems of one revision: finding them runs every check.
    pub(in crate::app) waived: Option<(u64, std::sync::Arc<Vec<novo_checks::Waived>>)>,
    /// The design check running on a worker thread (big projects only).
    pub(in crate::app) check_job: Option<crate::app::checks::CheckJob>,
    /// The revision whose background check died, and how many were started.
    pub(in crate::app) check_failed: Option<u64>,
    pub(in crate::app) check_started: u32,
    /// Errors plus warnings the last finished check found, to say once when
    /// the last one is fixed.
    pub(in crate::app) last_total: Option<usize>,
    /// Where the issue pill was drawn, so its own click does not close
    /// the outline it opens.
    pub(in crate::app) pill_rect: eframe::egui::Rect,
    /// The outline was asked for (rail button, shortcut) in this frame: the
    /// same click is not a click "elsewhere" for the flyout that was open.
    pub(in crate::app) outline_asked: bool,
    /// The waive form just opened: put the cursor in its reason box.
    pub(in crate::app) waive_focus: bool,
    /// Where the failed-jobs triangle was drawn last frame (lane T12).
    pub(in crate::app) job_pill_rect: eframe::egui::Rect,
    /// The outline's Issues filter chips: errors, warnings, infos shown.
    pub(in crate::app) filter: [bool; 3],
    /// The list shows only these flags, the ones the Cabinet strip counted when its count was clicked
    /// (F30-4, so the list and the strip agree); a switch in the list goes back to all problems.
    pub(in crate::app) plate_only: Option<Vec<novo_flags::FlagId>>,
    /// The search typed above the list, how it is grouped, and the headings folded away.
    pub(in crate::app) search: String,
    /// Only the problems of the page on screen.
    pub(in crate::app) this_page: bool,
    pub(in crate::app) group: crate::app::problem_groups::GroupBy,
    pub(in crate::app) folded: std::collections::HashSet<String>,
    /// A problem whose folded group opens at the next draw of the list.
    pub(in crate::app) unfold: Option<usize>,
    /// Heights the Issues rows measured, by message, and the list width they
    /// were measured at: rows out of view take their height from here.
    pub(in crate::app) row_heights: std::collections::HashMap<String, f32>,
    pub(in crate::app) row_width: f32,
    /// F8 position in the problem list.
    pub(in crate::app) at: Option<usize>,
    /// The chips, grouping, page and search F8's position belongs to.
    pub(in crate::app) walked: Option<Walked>,
    /// The text the last jump to a problem said, and the symbol it selected.
    /// While both still stand the status bar shows that text, not the
    /// selection's cross references.
    pub(in crate::app) jumped: Option<(String, novo_core::SymbolId)>,
    /// The problem row just chosen: its index in the list, when it was
    /// chosen, the project revision, and whether the list scrolled to it.
    pub(in crate::app) flash: Option<(usize, std::time::Instant, u64, bool)>,
    /// A problem being waived (its index in the list) and the reason typed.
    pub(in crate::app) waiving: Option<(usize, String)>,
    /// The rest of the waiver record being typed: author, date and measure.
    /// The author stays for the next waiver; date and measure are cleared.
    pub(in crate::app) waiver_author: String,
    pub(in crate::app) waiver_date: String,
    pub(in crate::app) waiver_measure: String,
}

/// What narrows and orders the list: chips, grouping, "This page" and search.
pub(in crate::app) type Walked = (
    [bool; 3],
    crate::app::problem_groups::GroupBy,
    Option<novo_core::PageId>,
    String,
    Option<Vec<novo_flags::FlagId>>,
);

impl Default for IssueState {
    fn default() -> Self {
        Self {
            copy_asked: false,
            here: None,
            copied_at: None,
            repaired_at: None,
            problems: None,
            waived: None,
            check_job: None,
            check_failed: None,
            check_started: 0,
            last_total: None,
            pill_rect: eframe::egui::Rect::NOTHING,
            outline_asked: false,
            waive_focus: false,
            job_pill_rect: eframe::egui::Rect::NOTHING,
            filter: [true; 3],
            plate_only: None,
            search: String::new(),
            this_page: false,
            group: Default::default(),
            folded: Default::default(),
            unfold: None,
            row_heights: std::collections::HashMap::new(),
            row_width: 0.0,
            at: None,
            walked: None,
            jumped: None,
            flash: None,
            waiving: None,
            waiver_author: String::new(),
            waiver_date: String::new(),
            waiver_measure: String::new(),
        }
    }
}
