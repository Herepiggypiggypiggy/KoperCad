//! Where KoperCAD keeps per-user files, and how to move all of them.
//!
//! Normally the folders come from the platform (`dirs`: on Windows the known
//! folders Roaming, Local and Documents, which setting `APPDATA` does not
//! change). With a profile folder (`--profile-dir <folder>` on the command
//! line, or the `KOPERCAD_PROFILE_DIR` environment variable) every one of
//! them is a subfolder of it instead, so a test launch starts clean and never
//! touches the real settings. The folder is created on first use; it needs no
//! admin rights.
//!
//! A test run always has a profile folder: a fresh one in the temporary folder
//! when none is named, so no test reads or writes the real Documents, AppData or
//! settings folders. Every per-user folder is asked for here (the test
//! `no_other_code_asks_the_system_for_a_user_folder` keeps it so).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The environment variable that names the profile folder.
pub const ENV: &str = "KOPERCAD_PROFILE_DIR";

/// A file with this name next to the programs makes the folder portable:
/// everything goes to a `data` folder beside them.
pub const PORTABLE_MARKER: &str = "kopercad.portable";

/// The profile folder a portable install uses: `data` next to the program
/// `exe`, when the marker file is there.
pub fn portable_beside(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    dir.join(PORTABLE_MARKER)
        .is_file()
        .then(|| dir.join("data"))
}

/// Uses the portable folder for this run when this program sits in one and no
/// profile folder was named.
pub fn use_portable_folder() {
    if std::env::var_os(ENV).is_none()
        && let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| portable_beside(&exe))
    {
        set_root(dir);
    }
}

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Sets the profile folder for this run (the `--profile-dir` flag). Only the
/// first call counts; call it before anything reads a folder.
pub fn set_root(dir: impl Into<PathBuf>) {
    let _ = ROOT.set(dir.into());
}

/// The profile folder, if one was asked for. In a test run there always is one.
pub fn root() -> Option<PathBuf> {
    ROOT.get()
        .cloned()
        .or_else(|| from_env(std::env::var_os(ENV)))
        .or_else(|| in_a_test_run().then(test_root))
}

/// Whether this process belongs to a test run: a `cargo test` binary (unit or
/// integration test), or anything `cargo nextest` started. Test binaries are
/// built into a `deps` (newer cargo: `out`) folder with a hash after the name,
/// which the programs never are.
pub fn in_a_test_run() -> bool {
    static IN_TEST: OnceLock<bool> = OnceLock::new();
    *IN_TEST.get_or_init(|| {
        std::env::var_os("NEXTEST").is_some()
            || std::env::current_exe().is_ok_and(|exe| is_test_binary(&exe))
    })
}

/// Whether `exe` is named and placed like a test binary of `cargo`.
pub fn is_test_binary(exe: &Path) -> bool {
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

/// The stand-in profile of this test process.
fn test_root() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir =
            std::env::temp_dir().join(format!("kopercad-test-profile-{}", std::process::id()));
        // A process id comes round again: start without an earlier run's files.
        let _ = std::fs::remove_dir_all(&dir);
        dir
    })
    .clone()
}

fn from_env(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn under(sub: &str, platform: fn() -> Option<PathBuf>) -> Option<PathBuf> {
    match root() {
        Some(root) => Some(root.join(sub)),
        None => platform(),
    }
}

/// `%APPDATA%` (Roaming) on Windows: settings, parts catalog, templates.
pub fn data_dir() -> Option<PathBuf> {
    under("roaming", dirs::data_dir)
}

/// The config folder (`%APPDATA%` on Windows).
pub fn config_dir() -> Option<PathBuf> {
    under("config", dirs::config_dir)
}

/// `%LOCALAPPDATA%` on Windows: recovery files, unsaved projects, caches.
pub fn data_local_dir() -> Option<PathBuf> {
    under("local", dirs::data_local_dir)
}

/// The cache folder.
pub fn cache_dir() -> Option<PathBuf> {
    under("cache", dirs::cache_dir)
}

/// Documents: where new projects are saved.
pub fn document_dir() -> Option<PathBuf> {
    under("documents", dirs::document_dir)
}

/// The Downloads folder, where the browser puts what the person fetched. It does
/// not move with `--profile-dir` (the browser does not know about it); only a
/// test run gets a stand-in.
pub fn download_dir() -> Option<PathBuf> {
    if in_a_test_run() {
        return root().map(|r| r.join("downloads"));
    }
    dirs::download_dir()
}

/// The home folder, for a profile without a Documents folder.
pub fn home_dir() -> Option<PathBuf> {
    under("home", dirs::home_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Product walk: the portable command-line tool installed add-ons into the
    /// user's profile, where the portable program never looks.
    #[test]
    fn a_program_beside_the_marker_keeps_its_files_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("kopercad-cli.exe");
        assert_eq!(portable_beside(&exe), None);
        std::fs::write(dir.path().join(PORTABLE_MARKER), "").unwrap();
        assert_eq!(portable_beside(&exe), Some(dir.path().join("data")));
    }

    #[test]
    fn an_empty_or_missing_variable_means_no_profile() {
        assert_eq!(from_env(None), None);
        assert_eq!(from_env(Some("".into())), None);
        assert_eq!(
            from_env(Some("C:\\test-profile".into())),
            Some(PathBuf::from("C:\\test-profile"))
        );
    }

    /// A test must never write into the person's own folders.
    #[test]
    fn a_test_run_is_kept_out_of_the_real_user_folders() {
        assert!(in_a_test_run());
        for (ours, real) in [
            (data_dir(), dirs::data_dir()),
            (config_dir(), dirs::config_dir()),
            (data_local_dir(), dirs::data_local_dir()),
            (cache_dir(), dirs::cache_dir()),
            (document_dir(), dirs::document_dir()),
            (download_dir(), dirs::download_dir()),
            (home_dir(), dirs::home_dir()),
        ] {
            assert!(ours.is_some());
            assert_ne!(ours, real);
        }
    }

    #[test]
    fn only_a_test_binary_counts_as_a_test_run() {
        for app in ["/opt/kopercad/kopercad", "target/debug/kopercad"] {
            assert!(!is_test_binary(Path::new(app)), "{app}");
        }
        for test in [
            "target/debug/deps/novo_app-0123456789abcdef",
            "target/debug/build/novo-app/0123456789abcdef/out/novo_app-0123456789abcdef.exe",
        ] {
            assert!(is_test_binary(Path::new(test)), "{test}");
        }
    }

    /// The guard for new code: the system is asked for a user folder here only,
    /// so a test run cannot reach the real one some other way.
    #[test]
    fn no_other_code_asks_the_system_for_a_user_folder() {
        // Built from pieces so this list does not match itself.
        let banned: Vec<String> = [
            ["dirs::", "data_dir"],
            ["dirs::", "data_local_dir"],
            ["dirs::", "config"],
            ["dirs::", "cache_dir"],
            ["dirs::", "document_dir"],
            ["dirs::", "download_dir"],
            ["dirs::", "home_dir"],
            ["dirs::", "desktop_dir"],
            ["std::env::", "home_dir"],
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
                    && !path.ends_with("novo-storage/src/profile.rs")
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
            "ask novo_storage::profile:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn each_kind_of_folder_gets_its_own_subfolder() {
        // The run's profile is process-wide. The subfolder names are fixed for testers.
        set_root("profile");
        assert_eq!(data_dir(), Some(PathBuf::from("profile/roaming")));
        assert_eq!(data_local_dir(), Some(PathBuf::from("profile/local")));
        assert_eq!(document_dir(), Some(PathBuf::from("profile/documents")));
    }
}
