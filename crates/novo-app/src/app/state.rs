//! The state of the main window: `NovoApp`, the messages it shows, what the outline lists and what
//! a pending "Save changes?" will do. Fields are `pub(super)` so the files under `app/` read them.

use super::*;

/// What the outline lists (docs/DESIGN.md §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OutlineMode {
    Pages,
    Issues,
    Changes,
    Commissioning,
}

impl OutlineMode {
    pub(super) fn label(self) -> &'static str {
        match self {
            OutlineMode::Pages => "Pages",
            OutlineMode::Issues => "Issues",
            OutlineMode::Changes => "Changes",
            OutlineMode::Commissioning => "Commissioning",
        }
    }

    pub(super) fn icon(self) -> &'static str {
        use novo_theme::icons::{canvas, panel};
        match self {
            OutlineMode::Pages => panel::PAGES,
            OutlineMode::Issues => panel::ISSUES,
            OutlineMode::Changes => panel::CHANGES,
            OutlineMode::Commissioning => canvas::COMMISSIONING,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub level: Level,
    pub text: String,
    /// When it was raised; info toasts fade after [`TOAST_INFO`].
    pub at: Instant,
    /// Clicked away, or expired.
    pub dismissed: bool,
    /// How often the same text was raised while it was still up.
    pub count: u32,
    /// A file this message is about (an export): its toast offers to open
    /// the folder and stays up longer than a plain info message.
    pub file: Option<PathBuf>,
    /// How many more files written in the same burst into the same folder this toast stands for
    /// (a workshop pack writes several: one toast says so instead of stacking three).
    pub more_files: u32,
    /// A button the toast offers, if any.
    pub action: Option<MessageAction>,
    /// The toast stays until it is clicked away: it says where a package went.
    pub stays: bool,
}

/// What a toast's button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAction {
    /// Opens the Devices drawer on the devices without a part.
    ChooseParts,
}

impl Message {
    /// How long its toast stays up.
    pub(super) fn expiry(&self) -> Option<Duration> {
        if self.stays {
            return Some(TOAST_STAYS);
        }
        Some(match (self.level, &self.file) {
            (Level::Info, None) if self.action.is_none() => reading_time(&self.text),
            (Level::Info, None) => TOAST_FILE,
            (Level::Info, Some(_)) => TOAST_FILE,
            (Level::Warning, _) => TOAST_WARNING,
            (Level::Error, _) => TOAST_ERROR,
        })
    }
}

/// Long enough to read the text: [`TOAST_INFO`] for a short line, then about 70 ms a letter, up
/// to [`TOAST_FILE`] (RW-104, RW-109).
fn reading_time(text: &str) -> Duration {
    let letters = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
    Duration::from_millis(letters.saturating_mul(70)).clamp(TOAST_INFO, TOAST_FILE)
}

/// How long an info toast stays up at least.
pub(super) const TOAST_INFO: Duration = Duration::from_secs(5);
/// How long a result stays on the status bar while a lesson runs: the learner reads the card
/// first, and a step may ask what the message said.
pub(super) const LESSON_INFO: Duration = Duration::from_secs(600);
/// How long the toast for a written file stays up.
pub(super) const TOAST_FILE: Duration = Duration::from_secs(12);
/// A toast that waits for a click (longer than any session).
pub(super) const TOAST_STAYS: Duration = Duration::from_secs(60 * 60 * 24 * 365);
/// How long a warning stays up; it is still in the log afterwards.
pub(super) const TOAST_WARNING: Duration = Duration::from_secs(15);
/// How long an error stays up unless clicked away.
pub(super) const TOAST_ERROR: Duration = Duration::from_secs(30);
/// Files written within this time of each other into one folder share one toast.
pub(super) const FILE_BURST: Duration = Duration::from_secs(4);
/// An error raised within this time of the one before replaces it on screen.
pub(super) const REFUSAL_BURST: Duration = Duration::from_secs(10);
/// Most toasts shown at once; older ones wait in [`NovoApp::messages`].
pub(super) const MAX_TOASTS: usize = 3;
/// Height of the top bar.
pub(super) const TOP_BAR: f32 = 58.0;
/// Width of the outline, pinned or as a flyout.
pub(super) const OUTLINE_WIDTH: f32 = 248.0;
/// The narrowest and widest the navigator column can be dragged to.
pub(super) const OUTLINE_MIN_WIDTH: f32 = 200.0;
pub(super) const OUTLINE_MAX_WIDTH: f32 = 520.0;
/// Windows at least this wide pin the outline unless the user chose.
pub(super) const PIN_OUTLINE_FROM: f32 = 1700.0;

/// An action that replaces or closes the open project. With unsaved changes
/// it waits for the answer to "Save changes?" first ([`NovoApp::leave_then`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Leaving {
    New,
    Open,
    OpenReadOnly,
    Recover,
    /// Open read-only, the file already chosen.
    OpenReadOnlyPath(PathBuf),
    /// Recover a damaged file, already chosen.
    RecoverPath(PathBuf),
    OpenPath(PathBuf),
    /// The backup is read when it is chosen: a save on the way here cleans up old ones and
    /// may delete the chosen file.
    OpenBackupCopy {
        made: u64,
        bytes: Vec<u8>,
    },
    /// The example model of the running lesson (the card's Open finished version).
    Finished,
    Example,
    EmcExample,
    MccExample,
    PlcExample,
    PumpExample,
    DoorExample,
    HoistBasicExample,
    LiveDemoExample,
    EstopMachineExample,
    ConveyorExample,
    FillingExample,
    SiteExample,
    ProcessSiteExample,
    VentilationExample,
    WaterExample,
    HallExample,
    /// An example an add-on carries: add-on id, example id.
    AddonExample(String, String),
    /// The next project of a crane run that made one project per crane.
    NextCraneProject,
    PumpTemplate,
    MccTemplate,
    /// A template an add-on brings, by its full id (`addon.<id>.template.<id>`).
    AddonTemplate(String),
    Practice,
    /// Open this lesson's sample project and start the lesson.
    Lesson(String),
    Close,
    Quit,
}

pub struct NovoApp {
    pub(super) backend: Box<dyn ProjectBackend>,
    pub(super) canvas: Box<dyn CanvasView>,
    pub(super) settings: Settings,
    pub(super) project_path: Option<PathBuf>,
    /// Set while a file is being opened: opening never adds pages to it.
    pub(super) opening_file: bool,
    /// An example being built on a worker thread (see `example::ExampleJob`).
    pub(super) example_job: Option<super::example::ExampleJob>,
    pub(super) current_page: Option<PageId>,
    /// The hosted engines: command field, keys, cross references,
    /// terminals, problems and export.
    pub(super) wb: Workbench,
    pub(super) messages: Vec<Message>,
    pub(super) show_about: bool,
    /// About > Check for updates: the running check or its answer.
    pub(super) update_check: UpdateCheck,
    /// The crash report the last run left behind, until answered.
    pub(super) crash_report: Option<PathBuf>,
    /// Lines of the user's keymap file that were skipped, with the reason.
    pub(super) keymap_notes: Vec<String>,
    /// The What's new list is open (app/whats_new/mod.rs).
    pub(super) show_whats_new: bool,
    /// Help > About the numbers is open (app/model_labels.rs).
    pub(super) show_numbers: bool,
    pub(super) standards_open: bool,
    /// The EMC check window (app/emc.rs).
    pub(super) emc: emc::EmcState,
    pub(super) window_title: String,
    /// Opened on the first frame, so errors show in the window.
    pub(super) open_on_start: Option<PathBuf>,
    /// A lesson to start on the first frame (`--lesson <id>`).
    pub(super) lesson_on_start: Option<String>,
    /// The first frame has run its start-up work.
    pub(super) started: bool,
    /// The theme and density last applied to the egui context.
    pub(super) appearance_applied: Option<(novo_theme::ThemeChoice, novo_theme::Density, bool)>,
    /// When to give the backend its next chance to autosave.
    pub(super) next_tick: Instant,
    /// The last autosave failed; reported once until it works again.
    pub(super) autosave_failing: bool,
    /// What the person was doing when "Save changes?" came up, to be done
    /// once they answer.
    pub(super) leaving: Option<Leaving>,
    /// The window may close: the question was answered or nothing is unsaved.
    pub(super) quitting: bool,
    /// Frames seen by the fixed capture clock (`KOPERCAD_FIXED_CLOCK`).
    pub(super) fixed_clock_frames: u64,
    /// Focus mode (Ctrl+Shift+F) hides everything that is not pinned.
    pub(super) focus_mode: bool,
    /// What the canvas area shows (docs/design/workspaces.md). The Cabinet
    /// is Ctrl+2.
    pub(super) workspace: workspace::Workspace,
    /// The named layout on screen and the one the schematic opens in
    /// (Draw or Review), and the window size class the layouts are kept
    /// for (`layout_presets`).
    pub(super) slot: layout_presets::Slot,
    pub(super) schematic_slot: layout_presets::Slot,
    pub(super) size_class: Option<layout_presets::SizeClass>,
    /// Where the floating panels are now, by panel id (`panel::places`).
    pub(super) panel_places: std::collections::BTreeMap<String, [i32; 2]>,
    /// Panel positions of a layout just put back, handed over next frame.
    pub(super) panel_pending: Option<std::collections::BTreeMap<String, [i32; 2]>>,
    pub(super) cabinet: cabinet::CabinetState,
    /// Several views at once (app/split).
    pub(super) split: super::split::SplitState,
    pub(super) reports_view: reports::view::ReportsView,
    pub(super) single_line_view: single_line_view::SingleLineView,
    pub(super) view3d: view3d::View3dMode,
    /// The "Size the enclosure" panel and the Enclosures list.
    pub(super) sizing: sizing::SizingState,
    pub(super) protection: protection::ProtectionState,
    /// The outline flyout is showing over the canvas.
    pub(super) outline_open: bool,
    /// What the outline lists.
    pub(super) outline_mode: OutlineMode,
    /// The breadcrumb's page link this frame. A click on it toggles the
    /// flyout, so the flyout must not count it as a click elsewhere.
    pub(super) breadcrumb_link: Option<egui::Response>,
    /// The top bar's outline button this frame (only shown while the outline
    /// is a flyout). A click on it toggles the flyout, like the breadcrumb.
    pub(super) outline_toggle: Option<egui::Response>,
    /// Text in the outline's page filter.
    pub(super) page_filter: String,
    /// Whether the outline files pages by page group or by panel.
    pub(super) page_view: PageView,
    /// Which side of the project the Navigator tree shows.
    pub(super) tree_filter: super::project_tree::Filter,
    /// The outline's tree: folds, selection, name boxes and its windows.
    pub(super) ol: outline::OutlineState,
    /// Window width last frame, which decides whether the outline pins.
    pub(super) window_width: f32,
    pub(super) window_height: f32,
    /// The window is under `layout_presets::SHORT_BELOW` points high.
    pub(super) window_short: bool,
    /// Free room between the top bar's left and right groups last frame;
    /// below zero they overlap. Read by the width test.
    pub(super) top_bar_gap: f32,
    /// Width the right side of the top bar took last frame.
    pub(super) top_bar_right: f32,
    /// Width the menu names took last frame (`menu_bar`).
    pub(super) menu_bar_width: f32,
    /// Lessons: the catalog, the running lesson and the person's progress.
    pub(super) learn: learn::LearnState,
}

/// Most messages remembered; older ones are forgotten.
pub(super) const MESSAGE_HISTORY: usize = 200;
/// How long to wait before retrying a failed autosave.
pub(super) const AUTOSAVE_RETRY: Duration = Duration::from_secs(30);

/// The state of About > Check for updates.
pub(super) enum UpdateCheck {
    Idle,
    Checking(std::sync::mpsc::Receiver<crate::update_check::Outcome>),
    Done(crate::update_check::Outcome),
}

#[cfg(test)]
mod reading_time_tests {
    use super::*;

    #[test]
    fn a_longer_toast_stays_longer_and_both_ends_are_bounded() {
        assert_eq!(reading_time("Saved"), TOAST_INFO);
        assert_eq!(reading_time(&"a".repeat(120)), Duration::from_millis(8400));
        assert_eq!(reading_time(&"a".repeat(900)), TOAST_FILE);
    }
}
