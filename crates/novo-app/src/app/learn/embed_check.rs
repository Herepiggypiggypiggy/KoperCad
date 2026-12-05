//! Is the lesson set inside this program the one on disk?
//!
//! `build.rs` embeds `assets/lessons`. A build that read the folder while it
//! was being changed (a checkout, a merge) can keep an old copy, and then the
//! start screen shows raw keys such as `learn_menu` and lesson walks cannot
//! find their lessons. This compares the embedded files with the folder next
//! to the source and says plainly what differs, with the fix.

use std::collections::BTreeMap;
use std::path::Path;

use super::EMBEDDED_LESSONS;

/// The lesson files below `dir`, by path relative to `root`, with `/`.
fn files_on_disk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_on_disk(root, &path, out);
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("toml" | "json")
        ) && let Ok(rel) = path.strip_prefix(root)
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            let key = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(key, text);
        }
    }
}

/// `Ok` when `embedded` and the folder `root` hold the same files with the
/// same text (line ends ignored), otherwise what differs.
pub(super) fn compare(embedded: &[(&str, &str)], root: &Path) -> Result<(), String> {
    let mut disk = BTreeMap::new();
    files_on_disk(root, root, &mut disk);
    let norm = |s: &str| s.replace("\r\n", "\n");
    let mut problems = Vec::new();
    for (key, text) in embedded {
        match disk.get(*key) {
            None => problems.push(format!("{key} is embedded but not on disk")),
            Some(d) if norm(d) != norm(text) => problems.push(format!("{key} differs from disk")),
            Some(_) => {}
        }
    }
    for key in disk.keys() {
        if !embedded.iter().any(|(k, _)| k == key) {
            problems.push(format!("{key} is on disk but not embedded"));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    let shown = problems
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    Err(format!(
        "The lessons built into this program are not the ones in assets/lessons ({shown}{}). \
         Run `touch crates/novo-app/build.rs` and build again.",
        if problems.len() > 3 {
            format!(", and {} more", problems.len() - 3)
        } else {
            String::new()
        }
    ))
}

/// The check against the folder this program was built from, when it still
/// exists (a debug build run from the checkout).
pub(super) fn embedded_vs_source() -> Option<Result<(), String>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    root.is_dir().then(|| compare(EMBEDDED_LESSONS, &root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lessons_in_the_program_are_the_lessons_on_disk() {
        if let Some(result) = embedded_vs_source() {
            result.unwrap();
        }
    }

    #[test]
    fn a_new_lesson_in_a_sub_folder_a_changed_file_and_a_removed_one_are_found() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        std::fs::write(root.join("ui.toml"), "x = 1\n").unwrap();
        std::fs::write(root.join("a/b/lesson.toml"), "y = 2\n").unwrap();
        let both = [("ui.toml", "x = 1\n"), ("a/b/lesson.toml", "y = 2\n")];
        assert_eq!(compare(&both, root), Ok(()));
        // CRLF checkouts are the same text.
        assert_eq!(compare(&[("ui.toml", "x = 1\r\n"), both[1]], root), Ok(()));
        // A new file in a sub-folder that the embed does not have.
        std::fs::write(root.join("a/b/new.toml"), "z = 3\n").unwrap();
        let e = compare(&both, root).unwrap_err();
        assert!(
            e.contains("a/b/new.toml is on disk but not embedded"),
            "{e}"
        );
        assert!(e.contains("touch crates/novo-app/build.rs"));
        std::fs::remove_file(root.join("a/b/new.toml")).unwrap();
        // A changed file.
        let e = compare(&[("ui.toml", "x = 9\n"), both[1]], root).unwrap_err();
        assert!(e.contains("ui.toml differs from disk"), "{e}");
        // A file the embed has but the folder lost.
        std::fs::remove_file(root.join("a/b/lesson.toml")).unwrap();
        let e = compare(&both, root).unwrap_err();
        assert!(
            e.contains("a/b/lesson.toml is embedded but not on disk"),
            "{e}"
        );
    }
}
