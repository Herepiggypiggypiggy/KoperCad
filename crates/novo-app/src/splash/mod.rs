//! The loading screen shown while KoperCAD starts.
//!
//! Opening the graphics device, building the pipelines and loading the parts
//! and add-ons all block the main thread, for several seconds on a cold start,
//! so a screen drawn by the main window could not move. The loading screen is
//! therefore this program started with [`SPLASH_FLAG`]: a small window of its
//! own that is told how far the start has come over its standard input.
//! It closes when the main window has drawn, or when the pipe closes (the
//! program ended, however it ended). Nothing here may stop or slow a start:
//! every failure just means there is no loading screen.

mod art;
mod place;
mod window;

use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;

/// Starts the program as the loading screen only.
const SPLASH_FLAG: &str = "--splash";

/// Where the main window was left, for the loading screen to sit over.
const OVER_FLAG: &str = "--over=";

/// `KOPERCAD_SPLASH=0` starts without the loading screen.
const SPLASH_ENV: &str = "KOPERCAD_SPLASH";

/// How far the start is. `at` is reached; the bar may creep towards `next`
/// while the step runs, and never reaches it before the step is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    pub(crate) at: f32,
    pub(crate) next: f32,
    pub(crate) text: &'static str,
}

const fn step(at: f32, next: f32, text: &'static str) -> Step {
    Step { at, next, text }
}

pub(crate) const STARTING: Step = step(0.03, 0.10, "Starting");
pub(crate) const GRAPHICS: Step = step(0.10, 0.48, "Looking for the graphics card");
pub(crate) const DEVICE: Step = step(0.50, 0.60, "Opening the graphics device");
pub(crate) const PIPELINES: Step = step(0.62, 0.70, "Preparing the drawing canvas");
pub(crate) const LOADING: Step = step(0.72, 0.94, "Loading parts, symbols and add-ons");
pub(crate) const FIRST_SCREEN: Step = step(0.95, 0.99, "Drawing the first screen");

const STEPS: [Step; 6] = [STARTING, GRAPHICS, DEVICE, PIPELINES, LOADING, FIRST_SCREEN];

/// What the program writes to the loading screen, one per line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Message {
    Step(Step),
    Done,
}

impl Message {
    fn line(self) -> String {
        match self {
            Message::Done => "done\n".to_owned(),
            Message::Step(s) => {
                let i = STEPS.iter().position(|x| *x == s).unwrap_or(0);
                format!("step {i}\n")
            }
        }
    }

    pub(crate) fn parse(line: &str) -> Option<Message> {
        let line = line.trim();
        if line == "done" {
            return Some(Message::Done);
        }
        let i: usize = line.strip_prefix("step ")?.parse().ok()?;
        STEPS.get(i).copied().map(Message::Step)
    }
}

struct Screen {
    child: Child,
    pipe: ChildStdin,
}

static SCREEN: Mutex<Option<Screen>> = Mutex::new(None);

fn screen() -> std::sync::MutexGuard<'static, Option<Screen>> {
    SCREEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs the loading screen when this process was started for it; `main` calls
/// it first and ends with the returned exit code.
pub fn run_if_requested() -> Option<i32> {
    std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == SPLASH_FLAG)
        .then(window::run)
}

/// Whether a start with these settings gets a loading screen: not under the
/// test harness (no one watches, and it would cover the window under test)
/// and not when switched off.
fn wanted(headless: bool, test_run: bool, setting: Option<&str>) -> bool {
    !headless && !test_run && setting.is_none_or(|v| v.trim() != "0")
}

/// Puts the loading screen up. Call in `main` right before [`crate::run`].
pub fn show() {
    if !wanted(
        crate::control::requested_port().is_some(),
        novo_storage::profile::in_a_test_run(),
        std::env::var(SPLASH_ENV).ok().as_deref(),
    ) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut command = Command::new(exe);
    command.arg(SPLASH_FLAG);
    if crate::gpu::safe_graphics() {
        command.arg(crate::SAFE_GRAPHICS_FLAG);
    }
    if let Some(saved) = place::saved_window() {
        command.arg(format!("{OVER_FLAG}{}", saved.argument()));
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match command.spawn() {
        Ok(mut child) => {
            if let Some(pipe) = child.stdin.take() {
                *screen() = Some(Screen { child, pipe });
                progress(STARTING);
            }
        }
        Err(e) => log::warn!("No loading screen: {e}"),
    }
}

/// Moves the loading bar on. Does nothing without a loading screen.
pub(crate) fn progress(step: Step) {
    send(Message::Step(step));
}

/// The main window has drawn: the loading screen fills its bar and closes.
pub(crate) fn finish() {
    send(Message::Done);
    // It closes by itself; the start does not wait for that.
    if let Some(Screen { mut child, pipe }) = screen().take() {
        drop(pipe);
        std::thread::spawn(move || child.wait());
    }
}

/// Takes the loading screen down at once, before an error is shown.
pub fn close() {
    if let Some(mut s) = screen().take() {
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
}

fn send(message: Message) {
    if let Some(s) = screen().as_mut() {
        // A screen that was closed or never came up is not an error.
        let _ = s
            .pipe
            .write_all(message.line().as_bytes())
            .and_then(|()| s.pipe.flush());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_reads_back_as_it_was_written() {
        for s in STEPS {
            assert_eq!(
                Message::parse(&Message::Step(s).line()),
                Some(Message::Step(s))
            );
        }
        assert_eq!(Message::parse(&Message::Done.line()), Some(Message::Done));
        assert_eq!(Message::parse("step 99"), None);
        assert_eq!(Message::parse("hello"), None);
    }

    #[test]
    fn the_steps_only_move_forward() {
        for s in STEPS {
            assert!(s.at < s.next && s.next < 1.0, "{s:?}");
        }
        for pair in STEPS.windows(2) {
            assert!(pair[0].next <= pair[1].at, "{pair:?}");
        }
    }

    #[test]
    fn tests_and_the_off_switch_get_no_loading_screen() {
        assert!(wanted(false, false, None));
        assert!(wanted(false, false, Some("1")));
        assert!(!wanted(false, false, Some("0")));
        assert!(!wanted(true, false, None));
        assert!(!wanted(false, true, None));
    }
}
