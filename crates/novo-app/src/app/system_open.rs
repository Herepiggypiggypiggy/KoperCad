//! Handing a folder, a file or a link to the system's own program (file manager, default
//! browser, editor), per user and without elevation.
//!
//! Two rules hold for all of them: the helper is waited for on a small thread, so a finished
//! child is reaped and not left behind as a zombie (Unix), and on Windows the helper is started
//! by its full path under `%SystemRoot%`, so a stray `explorer.exe`, `notepad.exe` or
//! `rundll32.exe` in the working directory or on the PATH cannot be picked up instead.

use std::path::Path;
use std::process::Command;
use std::thread::JoinHandle;

/// Starts `command` and waits for it on a thread of its own; the handle ends when the child did.
pub(crate) fn spawn_reaped(mut command: Command) -> std::io::Result<JoinHandle<()>> {
    let mut child = command.spawn()?;
    Ok(std::thread::spawn(move || {
        let _ = child.wait();
    }))
}

/// A program of the Windows folder (`explorer.exe`), by full path.
#[cfg(windows)]
fn windows_program(relative: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join(relative)
}

/// The system's own opener for a file, a folder or an address.
fn opener() -> Command {
    #[cfg(windows)]
    let command = Command::new(windows_program("explorer.exe"));
    #[cfg(target_os = "macos")]
    let command = Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let command = Command::new("xdg-open");
    command
}

/// Opens a file or a folder with the system's own program.
pub(crate) fn open_path(path: &Path) -> std::io::Result<()> {
    let mut command = opener();
    command.arg(path);
    spawn_reaped(command).map(|_| ())
}

/// Opens an address (or a file URL) in the default browser.
pub(crate) fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut c = Command::new(windows_program("System32\\rundll32.exe"));
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(not(windows))]
    let mut command = opener();
    command.arg(url);
    spawn_reaped(command).map(|_| ())
}

/// Hands a text file to the user's own editor (Notepad on Windows).
pub(crate) fn open_in_editor(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let command = Command::new(windows_program("System32\\notepad.exe"));
    #[cfg(target_os = "macos")]
    let command = {
        let mut c = Command::new("open");
        c.arg("-t");
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let command = opener();
    let mut command = command;
    command.arg(path);
    spawn_reaped(command).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_helper_is_waited_for_and_a_missing_one_is_an_error() {
        let handle = spawn_reaped(Command::new("true")).unwrap();
        // The waiting thread ends once the child has been reaped.
        handle.join().unwrap();
        assert!(spawn_reaped(Command::new("no-such-helper-kc")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_helpers_are_started_by_full_path() {
        let explorer = windows_program("explorer.exe");
        assert!(explorer.is_absolute(), "{}", explorer.display());
        assert!(explorer.is_file(), "{}", explorer.display());
        let rundll = windows_program("System32\\rundll32.exe");
        assert!(rundll.is_file(), "{}", rundll.display());
    }
}
