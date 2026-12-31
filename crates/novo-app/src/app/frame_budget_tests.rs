//! Each view of the shipped example draws within its frame budget with no
//! window and no graphics card (`frame_budget::BUDGETS`).
//!
//! The test build is not optimised and CI runners are shared, so the limit is
//! the budget times [`SLACK`], and the figure judged is the median of a few
//! frames. It catches work that grows with every frame, not a few percent.

use std::time::{Duration, Instant};

use super::frame_budget::{BUDGETS, Screen};
use super::gate1_tests::Drive;
use super::workspace::Workspace;
use super::{Level, TOAST_INFO};

const SLACK: u32 = if cfg!(debug_assertions) { 4 } else { 2 };
const WARM: usize = 5;
const MEASURED: usize = 11;

fn workspace_of(view: Screen) -> Option<Workspace> {
    Some(match view {
        Screen::Schematic => Workspace::Schematic,
        Screen::Cabinet => Workspace::Cabinet,
        Screen::View3d => Workspace::View3d,
        Screen::Reports => Workspace::Reports,
        Screen::Commissioning => Workspace::Commissioning,
        Screen::Learn => return None,
    })
}

fn median(d: &mut Drive) -> Duration {
    let size = eframe::egui::vec2(1366.0, 768.0);
    for _ in 0..WARM {
        d.frame_sized(size, Vec::new());
    }
    let mut taken: Vec<Duration> = (0..MEASURED)
        .map(|_| {
            let start = Instant::now();
            d.frame_sized(size, Vec::new());
            start.elapsed()
        })
        .collect();
    taken.sort();
    taken[MEASURED / 2]
}

#[test]
fn every_view_of_the_example_draws_within_its_budget() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_example();
    d.frame();
    let mut over = Vec::new();
    for (view, name, ms) in BUDGETS {
        match workspace_of(view) {
            Some(w) => d.app.switch_workspace(w),
            None => d.app.learn.window = true,
        }
        d.frame();
        assert_eq!(d.app.frame_view(), view, "{name} did not open");
        let took = median(&mut d);
        eprintln!("{name}: {} ms (budget {ms} ms)", took.as_millis());
        if took > Duration::from_millis(ms) * SLACK {
            over.push(format!("{name}: {} ms, budget {ms} ms", took.as_millis()));
        }
    }
    assert!(over.is_empty(), "over budget times {SLACK}: {over:?}");
}

/// Frames run to let opening animations, toasts and background builds end.
const SETTLE: usize = 120;

/// Less than this until the next frame counts as drawing again right away.
const SOON: Duration = Duration::from_millis(100);

/// One frame, and how soon the app then asks for the next.
fn next_frame_in(d: &mut Drive, at: &mut f64) -> Duration {
    *at += 0.5;
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(1366.0, 768.0),
        )),
        time: Some(*at),
        ..Default::default()
    };
    let app = &mut d.app;
    let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
    out.textures_delta.clear();
    out.viewport_output[&eframe::egui::ViewportId::ROOT].repaint_delay
}

/// The app also asks for a frame for a moment on the clock: a message that
/// fades, the next autosave. On a loaded machine the frames run just before
/// such a moment and the request reads as "right away". It is met by the
/// clock, so wait for it and look again: a view that keeps redrawing still
/// asks right away after every wait.
fn after_clock_moments(d: &mut Drive, at: &mut f64, mut delay: Duration) -> Duration {
    for _ in 0..3 {
        if delay >= SOON {
            break;
        }
        // egui takes one frame's length off a request, so wait a little more.
        std::thread::sleep(delay + SOON);
        delay = next_frame_in(d, at);
    }
    delay
}

/// How soon the app asks to be drawn again when nothing is happening.
fn idle_delay(d: &mut Drive, at: &mut f64) -> Duration {
    let mut delay = Duration::MAX;
    for _ in 0..SETTLE {
        delay = next_frame_in(d, at);
    }
    after_clock_moments(d, at, delay)
}

#[test]
fn an_idle_view_does_not_keep_redrawing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_example();
    d.frame();
    let mut at = 10.0;
    let mut busy = Vec::new();
    for (view, name, _) in BUDGETS {
        match workspace_of(view) {
            Some(w) => d.app.switch_workspace(w),
            None => d.app.learn.window = true,
        }
        let delay = idle_delay(&mut d, &mut at);
        eprintln!("{name}: next frame in {delay:?}");
        if delay < SOON {
            busy.push(format!("{name}: {delay:?}; {:?}", d.ctx.repaint_causes()));
        }
    }
    assert!(busy.is_empty(), "redraws while idle: {busy:#?}");
}

/// What failed on a loaded PC: the last frame fell just before a message faded.
#[test]
fn a_message_about_to_fade_is_not_a_view_that_keeps_redrawing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_example();
    d.frame();
    let mut at = 10.0;
    idle_delay(&mut d, &mut at);
    d.app.message(Level::Info, "about to fade");
    std::thread::sleep(TOAST_INFO - Duration::from_millis(60));
    let delay = next_frame_in(&mut d, &mut at);
    assert!(delay < SOON, "the case is not set up: {delay:?}");
    let delay = after_clock_moments(&mut d, &mut at, delay);
    assert!(delay >= SOON, "{delay:?}");
}
