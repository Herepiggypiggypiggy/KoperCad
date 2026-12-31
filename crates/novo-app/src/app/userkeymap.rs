//! The user's keymap file (novo-workflow `userkeys`, WS-08): read once at
//! start, its mistakes shown as one warning.

use std::path::{Path, PathBuf};

use novo_workflow::keymap::Keymap;

use super::{Level, NovoApp};

/// File name inside the KoperCAD folder under `%APPDATA%`.
pub const KEYMAP_FILE: &str = "keymap.txt";

/// `%APPDATA%\KoperCAD\keymap.txt` (the platform's data folder elsewhere).
pub fn keymap_path() -> Option<PathBuf> {
    Some(
        novo_storage::profile::data_dir()?
            .join(crate::DATA_DIR_NAME)
            .join(KEYMAP_FILE),
    )
}

/// The default keymap with the file at `path` applied, and one line per
/// skipped entry. A missing or unreadable file means the defaults.
pub fn load(path: &Path) -> (Keymap, Vec<String>) {
    let mut keymap = Keymap::workflow();
    let Ok(bytes) = std::fs::read(path) else {
        return (keymap, Vec::new());
    };
    let text = decode(&bytes);
    let notes = keymap
        .apply_user_file(&text)
        .into_iter()
        .map(|p| format!("line {}: {}", p.line, p.message))
        .collect();
    (keymap, notes)
}

/// The file's text: UTF-8 (a byte order mark is dropped), or UTF-16 with its
/// mark, which Notepad's "Unicode" save writes.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], le: bool| {
        let (pairs, _) = rest.as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|&pair| {
                if le {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// What a new keymap file starts with: the format, as comments, so there is
/// nothing to guess. Every line is a comment, so it changes no key.
pub const TEMPLATE: &str = "\
# KoperCAD keymap. Lines starting with # are ignored.
# One binding per line:  command = [scope:] chord
# The command ids are listed under these examples; the shortcut sheet (?) shows
# the id of a command when you point at its name.
# The first line for a command replaces its default keys; more lines add keys.
#
# tool.cable = Ctrl+Shift+C
# edit.duplicate = anywhere: Ctrl+D
# edit.duplicate = Alt+D
# tool.repeat = none
#
# Scopes: canvas (only while the drawing has focus), anywhere, panel.
# A line with a typo is skipped and reported; the other lines still apply.
# Save the file and restart KoperCAD to use the new keys.
";

/// The [`TEMPLATE`] and every command id beside what it does, all as comments
/// (CHW-58: the ids were shown nowhere).
fn new_file_text() -> String {
    let mut text = format!("{TEMPLATE}#\n# Command ids:\n");
    for command in novo_workflow::commands::COMMANDS {
        text.push_str(&format!("#   {:<34} {}\n", command.id, command.label));
    }
    text.push_str("#\n# Your lines go below.\n");
    text
}

/// Makes sure the keymap file exists at `path`: written with the
/// [`new_file_text`] when missing, left alone otherwise.
pub fn ensure_file(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, new_file_text())
}

/// Hands `path` to the user's own editor (Notepad on Windows). Does nothing
/// under test.
pub(super) fn open_in_editor(path: &Path) -> std::io::Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    super::system_open::open_in_editor(path)
}

impl NovoApp {
    /// `help.keymap_file`: creates `%APPDATA%\KoperCAD\keymap.txt` with a
    /// commented template when it is missing, and opens it.
    pub(super) fn open_keymap_file(&mut self) {
        let Some(path) = keymap_path() else {
            self.job_flag(
                "keymap.file",
                false,
                "No keymap file",
                "There is no place for a keymap file on this computer.",
                None,
            );
            return;
        };
        if let Err(e) = ensure_file(&path) {
            self.job_flag(
                "keymap.file",
                true,
                "Keymap file not made",
                format!("Could not create {}: {e}", path.display()),
                Some("help.keymap_file"),
            );
            return;
        }
        match open_in_editor(&path) {
            Ok(()) => {
                self.job_ok("keymap.file");
                self.message(
                    Level::Info,
                    format!(
                        "Keymap file: {} · save it and restart KoperCAD to use the new keys",
                        path.display()
                    ),
                );
            }
            Err(e) => self.job_flag(
                "keymap.file",
                false,
                "Keymap file did not open",
                format!("Open {} in a text editor ({e})", path.display()),
                Some("help.keymap_file"),
            ),
        }
    }

    /// Applies the user's keymap file, if there is one.
    pub(super) fn load_user_keymap(&mut self) {
        let Some(path) = keymap_path() else {
            return;
        };
        let (keymap, notes) = load(&path);
        self.wb.keymap = keymap;
        self.keymap_notes = notes;
        self.raise_keymap_flag();
    }

    /// The triangle for skipped keymap lines. The lines belong to the program,
    /// not to a project, so it is raised again whenever a project replaces the
    /// failed jobs (which is what hid it after the first project opened).
    pub(super) fn raise_keymap_flag(&mut self) {
        let notes = self.keymap_notes.clone();
        if let Some(first) = notes.first() {
            let more = notes.len() - 1;
            let tail = if more > 0 {
                format!(" (and {more} more)")
            } else {
                String::new()
            };
            self.job_flag(
                "keymap.lines",
                false,
                "Keymap lines skipped",
                format!("{KEYMAP_FILE} {first}{tail}; those lines were skipped"),
                Some("help.keymap_file"),
            );
        } else {
            self.job_ok("keymap.lines");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_lines_stay_flagged_after_a_project_opens() {
        use crate::actions::Action;
        use crate::app::gate1_tests::Drive;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.keymap_notes = vec!["line 2: unknown command `bogus`".into()];
        d.app.raise_keymap_flag();
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let flags = d.app.job_flags();
        assert!(
            flags.iter().any(|f| f.title == "Keymap lines skipped"),
            "{:?}",
            flags.iter().map(|f| &f.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_start_screen_tiles_show_the_remapped_key() {
        use crate::app::gate1_tests::Drive;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        let before = d.app.start_tile_keys(&ctx);
        assert_eq!(before[0].as_deref(), Some("Ctrl+N"), "{before:?}");
        let path = dir.path().join(KEYMAP_FILE);
        std::fs::write(&path, "file.new = Ctrl+Shift+N\n").unwrap();
        let (map, notes) = load(&path);
        assert!(notes.is_empty(), "{notes:?}");
        d.app.wb.keymap = map;
        let after = d.app.start_tile_keys(&ctx);
        assert_eq!(after[0].as_deref(), Some("Ctrl+Shift+N"), "{after:?}");
        assert_eq!(after[1], before[1]);
    }

    #[test]
    fn the_template_is_created_once_and_changes_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("KoperCAD").join(KEYMAP_FILE);
        ensure_file(&path).unwrap();
        let made = std::fs::read_to_string(&path).unwrap();
        assert_eq!(made, new_file_text());
        assert!(made.contains("#   tool.cable "));
        assert!(
            made.lines().all(|l| l.starts_with('#')),
            "every line is a comment"
        );
        let (map, notes) = load(&path);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(map.bindings(), Keymap::workflow().bindings());
        // The user's own file is never overwritten.
        std::fs::write(&path, "tool.cable = F6\n").unwrap();
        ensure_file(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "tool.cable = F6\n");
    }

    /// The time-savers lesson: open the keymap file (it is created from the
    /// template), write the F9 line under the comments, save, and after a
    /// restart (a fresh `load`) the cable tool answers to F9.
    #[test]
    fn the_time_savers_f9_line_works_after_a_restart() {
        use novo_workflow::keymap::{Chord, Focus};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("KoperCAD").join(KEYMAP_FILE);
        ensure_file(&path).unwrap();
        let f9 = Chord::parse("F9").unwrap();
        let (before, _) = load(&path);
        assert_eq!(before.resolve(f9, Focus::Canvas), None, "F9 starts free");
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str("tool.cable = F9\n");
        std::fs::write(&path, text).unwrap();
        // Until the restart the running keymap is the old one.
        assert_eq!(before.resolve(f9, Focus::Canvas), None);
        let (after, notes) = load(&path);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(after.resolve(f9, Focus::Canvas), Some("tool.cable"));
        assert_eq!(after.shortcut_text("tool.cable").as_deref(), Some("F9"));
    }

    #[test]
    fn a_missing_file_leaves_the_defaults_and_a_bad_line_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(KEYMAP_FILE);
        let (map, notes) = load(&path);
        assert!(notes.is_empty());
        assert_eq!(map.bindings(), Keymap::workflow().bindings());

        std::fs::write(&path, "tool.cable = F6\nbogus = F7\n").unwrap();
        let (map, notes) = load(&path);
        assert_eq!(map.shortcut_text("tool.cable").as_deref(), Some("F6"));
        assert_eq!(notes, vec!["line 2: unknown command `bogus`".to_string()]);
    }

    #[test]
    fn a_file_with_a_byte_order_mark_or_in_utf16_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(KEYMAP_FILE);
        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice(b"tool.cable = F6\r\n");
        std::fs::write(&path, utf8).unwrap();
        let (map, notes) = load(&path);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(map.shortcut_text("tool.cable").as_deref(), Some("F6"));

        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "tool.cable = F7\r\n".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(&path, utf16).unwrap();
        let (map, notes) = load(&path);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(map.shortcut_text("tool.cable").as_deref(), Some("F7"));
    }
}
