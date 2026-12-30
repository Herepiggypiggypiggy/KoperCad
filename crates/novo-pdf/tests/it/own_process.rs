//! The font pack is set once for the whole process (`novo_pdf::set_fallback_fonts`), and all the
//! integration tests of this crate are one program. A test that installs a pack, or needs to see the
//! export without one, therefore runs in a process of its own. `cargo test` runs tests as threads of
//! one process, so without this the first pack installed is the one every other test gets.

use std::process::Command;

/// Names the test that this process was started for.
const VAR: &str = "KOPERCAD_PDF_OWN_PROCESS";

/// True in the process that should run the test body. Anywhere else it runs that one test in a new
/// process, fails if it did not pass there, and returns false.
///
/// `module` is the caller's `module_path!()` and `name` the name of the test function.
pub fn in_own_process(module: &str, name: &str) -> bool {
    // libtest names a test without the leading crate name.
    let module = module.split_once("::").map_or(module, |(_, rest)| rest);
    let test = format!("{module}::{name}");
    if std::env::var(VAR).is_ok_and(|v| v == test) {
        return true;
    }
    let out = Command::new(std::env::current_exe().expect("the test program"))
        .args([&test, "--exact", "--nocapture"])
        .env(VAR, &test)
        .output()
        .expect("the test program starts");
    let stdout = String::from_utf8_lossy(&out.stdout);
    // "1 passed" as well as the exit code: a wrong name runs no test and still exits with success.
    assert!(
        out.status.success() && stdout.contains("test result: ok. 1 passed"),
        "{test} did not pass in its own process:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    false
}
