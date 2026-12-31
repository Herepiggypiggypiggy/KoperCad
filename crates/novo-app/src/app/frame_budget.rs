//! Slow frames on slow laptops: each view has a budget for one UI pass, and a
//! pass over it is written to the log (at most one line per view per
//! [`LOG_GAP`]) and counted for the problem report.
//!
//! The time is the program's own work to lay out and paint a frame
//! ([`NovoApp::show`]); it leaves out the graphics card and the wait for the
//! screen. All budgets are in [`BUDGETS`] and `docs/PERFORMANCE.md`.
//!
//! Where the user finds it: Help, "Copy problem report", and "Open log folder";
//! Ctrl K, "frame time" shows the figure on screen.

use std::fmt::Write as _;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use eframe::egui;

use super::{Level, NovoApp};

/// The view a frame was spent in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Schematic,
    Cabinet,
    View3d,
    Reports,
    Commissioning,
    Learn,
}

/// The most a UI pass may take in each view, in milliseconds. A frame at
/// 30 per second is 33 ms; the 3D view, the report tables and a lesson get
/// more, as they draw more on one screen.
pub(crate) const BUDGETS: [(Screen, &str, u64); 6] = [
    (Screen::Schematic, "Schematic", 33),
    (Screen::Cabinet, "Cabinet", 33),
    (Screen::View3d, "3D", 50),
    (Screen::Reports, "Reports", 50),
    (Screen::Commissioning, "Commissioning", 33),
    (Screen::Learn, "Learn", 50),
];

/// The least time between two log lines for one view.
pub(crate) const LOG_GAP: Duration = Duration::from_secs(30);

/// Frames at the start of a run that are not counted: fonts and the first
/// layout make them slow on every computer.
const WARM_UP: u64 = 10;

/// After this many slow frames in one run the program says once, ever, what
/// can lighten the load.
const SUGGEST_AFTER: u64 = 60;

/// The key the suggestion is remembered under, with the other hints ("Show
/// hints again" brings it back).
const SUGGESTED: &str = "slow_computer";

const SUGGESTION: &str = "This computer draws slowly here. Preferences > Animations: Light \
                          redraws moving things half as often, and Reduce motion stops them.";

/// The budget of `view`.
pub(crate) fn budget(view: Screen) -> Duration {
    Duration::from_millis(row(view).2)
}

fn row(view: Screen) -> (Screen, &'static str, u64) {
    BUDGETS[view as usize]
}

#[derive(Clone, Copy, Debug, Default)]
struct PerView {
    slow: u64,
    worst: Duration,
    logged: Option<Instant>,
    unlogged: u64,
}

/// The slow frames of this run.
#[derive(Debug)]
pub(crate) struct FrameLog {
    seen: u64,
    views: [PerView; BUDGETS.len()],
}

impl FrameLog {
    pub(crate) const fn new() -> Self {
        const NONE: PerView = PerView {
            slow: 0,
            worst: Duration::ZERO,
            logged: None,
            unlogged: 0,
        };
        Self {
            seen: 0,
            views: [NONE; BUDGETS.len()],
        }
    }

    /// Counts a UI pass of `took` in `view` and returns the line to log when
    /// one is due.
    pub(crate) fn note(&mut self, view: Screen, took: Duration, now: Instant) -> Option<String> {
        self.seen += 1;
        if self.seen <= WARM_UP || took <= budget(view) {
            return None;
        }
        let v = &mut self.views[view as usize];
        v.slow += 1;
        v.worst = v.worst.max(took);
        if v.logged
            .is_some_and(|t| now.saturating_duration_since(t) < LOG_GAP)
        {
            v.unlogged += 1;
            return None;
        }
        let (_, name, limit) = row(view);
        let mut line = format!(
            "Slow frame: {name} took {} ms (budget {limit} ms)",
            took.as_millis()
        );
        if v.unlogged > 0 {
            let _ = write!(line, ", {} more since the last line", v.unlogged);
        }
        v.logged = Some(now);
        v.unlogged = 0;
        Some(line)
    }

    /// The slow frames of this run, over all views.
    fn slow_total(&self) -> u64 {
        self.views.iter().map(|v| v.slow).sum()
    }

    /// The lines of the problem report; empty when no frame was slow.
    pub(crate) fn summary(&self) -> String {
        let mut out = String::new();
        for (view, name, limit) in BUDGETS {
            let v = &self.views[view as usize];
            if v.slow > 0 {
                let _ = writeln!(
                    out,
                    "Slow frames in {name}: {} over {limit} ms, worst {} ms",
                    v.slow,
                    v.worst.as_millis()
                );
            }
        }
        out
    }
}

/// The figure on screen (`view.frame_time`): the last UI pass and the
/// slowest since it was switched on. Not saved.
#[derive(Debug, Default)]
pub(crate) struct Readout {
    pub(crate) on: bool,
    view: Option<Screen>,
    last: Duration,
    slowest: Duration,
}

impl Readout {
    pub(crate) fn toggle(&mut self) {
        *self = Self {
            on: !self.on,
            ..Self::default()
        };
    }

    /// A change of view starts the slowest figure afresh.
    fn note(&mut self, view: Screen, took: Duration) {
        if self.view != Some(view) {
            self.view = Some(view);
            self.slowest = Duration::ZERO;
        }
        self.last = took;
        self.slowest = self.slowest.max(took);
    }

    /// The words of the readout; `None` when it is off or nothing was drawn.
    pub(crate) fn text(&self) -> Option<String> {
        let view = self.view.filter(|_| self.on)?;
        let (_, name, limit) = row(view);
        Some(format!(
            "{name}: {} ms, slowest {} ms, budget {limit} ms",
            self.last.as_millis(),
            self.slowest.as_millis()
        ))
    }
}

static LOG: Mutex<FrameLog> = Mutex::new(FrameLog::new());

/// The slow frames of this run, for the problem report.
pub(crate) fn report_lines() -> String {
    LOG.try_lock().map(|l| l.summary()).unwrap_or_default()
}

impl NovoApp {
    /// The view the frame just drawn belongs to.
    pub(crate) fn frame_view(&self) -> Screen {
        use super::workspace::Workspace;
        if self.learn.window {
            return Screen::Learn;
        }
        match self.workspace() {
            Workspace::Schematic => Screen::Schematic,
            Workspace::Cabinet => Screen::Cabinet,
            Workspace::View3d => Screen::View3d,
            Workspace::Reports => Screen::Reports,
            Workspace::Commissioning => Screen::Commissioning,
        }
    }

    /// Draws the frame time at the top right of the drawing while it is on.
    pub(super) fn frame_readout(&self, ctx: &egui::Context, canvas: egui::Rect) {
        let Some(text) = self.wb.shell.frame_readout.text() else {
            return;
        };
        egui::Area::new(egui::Id::new("frame_readout"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(canvas.right_top() + egui::vec2(-8.0, 8.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(text).monospace()).extend());
                });
            });
    }

    /// How big the open project is, for a slow-frame line: a slow view on a
    /// small project is another problem than on a large one. Names nothing.
    fn project_size(&self) -> String {
        let Some(document) = self.backend.document() else {
            return String::new();
        };
        let project = document.project();
        format!(
            "; project of {} pages and {} symbols",
            project.pages().count(),
            project.symbols().count()
        )
    }

    /// Counts the UI pass that took `took`.
    pub(crate) fn note_frame(&mut self, took: Duration) {
        let view = self.frame_view();
        if self.wb.shell.frame_readout.on {
            self.wb.shell.frame_readout.note(view, took);
        }
        let mut slow = 0;
        if let Ok(mut log) = LOG.lock() {
            if let Some(line) = log.note(view, took, Instant::now()) {
                log::warn!("{line}{}", self.project_size());
            }
            slow = log.slow_total();
        }
        // An unoptimised build is slow on any computer, and a scripted run is
        // not a person.
        if !cfg!(debug_assertions) && !crate::control::still_pictures() {
            self.suggest_lighter_drawing(slow);
        }
    }

    fn suggest_lighter_drawing(&mut self, slow_frames: u64) {
        if slow_frames < SUGGEST_AFTER
            || self.settings.light_animation
            || self.settings.reduce_motion
            || self.settings.hints_seen.contains_key(SUGGESTED)
        {
            return;
        }
        self.settings.hints_seen.insert(SUGGESTED.to_owned(), 1);
        self.message(Level::Warning, SUGGESTION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOW: Duration = Duration::from_millis(200);

    fn warmed() -> (FrameLog, Instant) {
        let mut log = FrameLog::new();
        let now = Instant::now();
        for _ in 0..WARM_UP {
            assert!(log.note(Screen::Schematic, SLOW, now).is_none());
        }
        (log, now)
    }

    #[test]
    fn the_table_is_in_the_order_of_the_views() {
        for (i, (view, _, ms)) in BUDGETS.iter().enumerate() {
            assert_eq!(*view as usize, i);
            assert!(*ms >= 16);
        }
    }

    #[test]
    fn a_slow_frame_is_logged_once_per_gap_and_view() {
        let (mut log, now) = warmed();
        let line = log.note(Screen::Schematic, SLOW, now).unwrap();
        assert_eq!(line, "Slow frame: Schematic took 200 ms (budget 33 ms)");
        assert!(log.note(Screen::Schematic, SLOW, now).is_none());
        assert!(log.note(Screen::Cabinet, SLOW, now).is_some());
        let line = log.note(Screen::Schematic, SLOW, now + LOG_GAP).unwrap();
        assert!(line.ends_with("1 more since the last line"), "{line}");
    }

    #[test]
    fn the_readout_says_nothing_while_off_and_restarts_on_another_view() {
        let mut r = Readout::default();
        r.note(Screen::Cabinet, SLOW);
        assert_eq!(r.text(), None);
        r.toggle();
        r.note(Screen::Cabinet, SLOW);
        r.note(Screen::Cabinet, Duration::from_millis(5));
        assert_eq!(
            r.text().unwrap(),
            "Cabinet: 5 ms, slowest 200 ms, budget 33 ms"
        );
        r.note(Screen::Schematic, Duration::from_millis(3));
        assert_eq!(
            r.text().unwrap(),
            "Schematic: 3 ms, slowest 3 ms, budget 33 ms"
        );
    }

    #[test]
    fn a_frame_within_budget_is_not_counted() {
        let (mut log, now) = warmed();
        assert!(
            log.note(Screen::View3d, budget(Screen::View3d), now)
                .is_none()
        );
        assert_eq!(log.summary(), "");
        log.note(Screen::Reports, SLOW, now);
        assert_eq!(
            log.summary(),
            "Slow frames in Reports: 1 over 50 ms, worst 200 ms\n"
        );
    }

    #[test]
    fn the_size_of_the_project_is_counts_only() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
        assert_eq!(d.app.project_size(), "");
        d.app.open_example();
        d.frame();
        let size = d.app.project_size();
        assert!(size.starts_with("; project of "), "{size}");
        assert!(size.ends_with(" symbols"), "{size}");
    }

    #[test]
    fn a_slow_computer_is_told_once_and_not_while_already_light() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = crate::app::gate1_tests::Drive::new(&dir.path().join("untitled"));
        let said = |app: &NovoApp| app.messages.iter().filter(|m| m.text == SUGGESTION).count();
        d.app.suggest_lighter_drawing(SUGGEST_AFTER - 1);
        assert_eq!(said(&d.app), 0);
        d.app.settings.light_animation = true;
        d.app.suggest_lighter_drawing(SUGGEST_AFTER);
        assert_eq!(said(&d.app), 0);
        d.app.settings.light_animation = false;
        d.app.suggest_lighter_drawing(SUGGEST_AFTER);
        d.app.suggest_lighter_drawing(SUGGEST_AFTER + 1);
        assert_eq!(said(&d.app), 1);
    }
}
