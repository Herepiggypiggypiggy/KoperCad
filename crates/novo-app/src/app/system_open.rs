//! Handing a folder, a file or a link to the system's own program (file manager, default
//! browser, editor), per user and without elevation.
//!
//! Every program the app starts for the user goes through [`launch`]. In a test run, and when
//! a test user drives the app (`--control`: scenarios, benchmarks, walk scripts), nothing is
//! started: the request is only recorded, so tests never leave windows or processes behind.
//!
//! Two rules hold for all of them: the helper is waited for on a small thread, so a finished
//! child is reaped and not left behind as a zombie (Unix), and on Windows the helper is started
//! by its full path under `%SystemRoot%`, so a stray `explorer.exe`, `notepad.exe` or
//! `rundll32.exe` in the working directory or on the PATH cannot be picked up instead.

use std::cell::RefCell;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::thread::JoinHandle;

/// Starts `command` and waits for it on a thread of its own; the handle ends when the child did.
pub(crate) fn spawn_reaped(mut command: Command) -> std::io::Result<JoinHandle<()>> {
    let mut child = command.spawn()?;
    Ok(std::thread::spawn(move || {
        let _ = child.wait();
    }))
}

/// Whether this process is a `cargo test` binary (unit or integration test): those are built
/// into a `deps` (newer cargo: `out`) folder with a hash after the name, which the app never is.
pub(crate) fn in_a_test_run() -> bool {
    static IN_TEST: OnceLock<bool> = OnceLock::new();
    *IN_TEST.get_or_init(|| std::env::current_exe().is_ok_and(|exe| is_test_binary(&exe)))
}

fn is_test_binary(exe: &Path) -> bool {
    let in_deps = exe
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|d| d == "deps" || d == "out");
    let hashed = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.rsplit_once('-'))
        .is_some_and(|(_, h)| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    in_deps && hashed
}

thread_local! {
    static RECORDED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// What this thread's test asked to open since the last call: program and arguments.
#[cfg(test)]
pub(crate) fn take_recorded() -> Vec<String> {
    RECORDED.take()
}

/// Whether nothing may be started for the user: a `cargo test` binary, or the app running
/// under a test user (`--control`).
pub(crate) fn records_only() -> bool {
    records_only_for(in_a_test_run(), std::env::args())
}

fn records_only_for(in_test: bool, args: impl Iterator<Item = String>) -> bool {
    in_test || crate::control::port_in(args).is_some()
}

/// Starts a program for the user, or only records it in a test run.
pub(crate) fn launch(command: Command) -> std::io::Result<()> {
    if records_only() {
        let mut line = command.get_program().to_string_lossy().into_owned();
        for arg in command.get_args() {
            line.push(' ');
            line.push_str(&arg.to_string_lossy());
        }
        // In control mode the runner keeps this in `app.log`, beside its screenshots.
        eprintln!("test run, not started: {line}");
        RECORDED.with_borrow_mut(|r| r.push(line));
        return Ok(());
    }
    spawn_reaped(command).map(|_| ())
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
    launch(command)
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
    launch(command)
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
    launch(command)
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

    #[test]
    fn a_driven_app_starts_nothing_and_a_users_app_does() {
        let run = |args: &[&str]| records_only_for(false, args.iter().map(|a| (*a).to_owned()));
        assert!(run(&["kopercad", "--control"]));
        assert!(run(&["kopercad", "--control=4000", "plant.kopercad"]));
        assert!(!run(&["kopercad"]));
        assert!(!run(&["kopercad", "plant.kopercad", "--safe-graphics"]));
    }

    #[test]
    fn a_test_run_records_what_it_would_open_and_starts_nothing() {
        assert!(in_a_test_run());
        take_recorded();
        open_path(Path::new("some-folder")).unwrap();
        open_url("https://kopercad.com").unwrap();
        launch(Command::new("no-such-helper-kc")).unwrap();
        let recorded = take_recorded();
        assert_eq!(recorded.len(), 3, "{recorded:?}");
        assert!(recorded[0].ends_with("some-folder"), "{recorded:?}");
        assert!(!is_test_binary(Path::new("/opt/kopercad/kopercad")));
        assert!(!is_test_binary(Path::new("target/debug/kopercad")));
        for test in [
            "target/debug/deps/novo_app-0123456789abcdef",
            "target/debug/build/novo-app/0123456789abcdef/out/novo_app-0123456789abcdef.exe",
        ] {
            assert!(is_test_binary(Path::new(test)), "{test}");
        }
    }

    /// The guard for new code: only this file may name a program that opens things. Anything
    /// else calls `open_path`, `open_url`, `open_in_editor` or `launch`, which a test run
    /// only records.
    #[test]
    fn no_other_code_opens_files_folders_or_links_itself() {
        // Built from pieces so this list does not match itself.
        let banned: Vec<String> = [
            ["explorer", ".exe"],
            ["xdg-", "open"],
            ["rundll", "32"],
            ["opener", "::"],
            ["open::", "that"],
            ["webbrowser", "::"],
            ["Shell", "Execute"],
            ["Command::new(\"", "open\")"],
            ["\"/C\", \"", "start\""],
        ]
        .iter()
        .map(|p| p.concat())
        .collect();
        let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("..")];
        let mut found = Vec::new();
        let mut read = 0;
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_none_or(|n| n != "target") {
                        dirs.push(path);
                    }
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !path.ends_with("app/system_open.rs")
                {
                    read += 1;
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (n, line) in text.lines().enumerate() {
                        let code = line.trim_start();
                        if !code.starts_with("//") && banned.iter().any(|b| code.contains(b)) {
                            found.push(format!("{}:{}: {code}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        assert!(read > 500, "the workspace sources were not found ({read})");
        assert!(
            found.is_empty(),
            "open through system_open:\n{}",
            found.join("\n")
        );
    }
}
