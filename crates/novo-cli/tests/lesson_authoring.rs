//! `kopercad-cli lesson lint | steps | preview`, driven through `novo_cli::run`.

use std::path::{Path, PathBuf};

fn novo(args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = novo_cli::run(
        std::iter::once("kopercad-cli").chain(args.iter().copied()),
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn lessons() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons")
}

/// A scratch lessons folder with the shared files and one new lesson `x`.
fn scratch() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for f in ["tracks.toml", "glossary.toml", "registry.json", "ui.toml"] {
        if lessons().join(f).is_file() {
            std::fs::copy(lessons().join(f), dir.path().join(f)).unwrap();
        }
    }
    let (code, out, err) = novo(&["lesson", "new", "x", "--dir", dir.path().to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    dir
}

#[test]
fn the_shipped_lessons_lint_without_errors_from_the_cli() {
    let (code, out, err) = novo(&["lesson", "lint", "--dir", lessons().to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(" 0 errors"), "{out}");
}

#[test]
fn a_command_this_build_does_not_have_is_found() {
    let dir = scratch();
    let file = dir.path().join("x/lesson.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("tool.place"));
    std::fs::write(&file, text.replace("tool.place\" }", "no.such.command\" }")).unwrap();
    let (_, out, err) = novo(&[
        "lesson",
        "lint",
        "--warnings",
        "--dir",
        dir.path().to_str().unwrap(),
    ]);
    assert!(out.contains("no.such.command"), "{out}{err}");
}

#[test]
fn a_missing_registry_says_how_to_make_one() {
    let dir = tempfile::tempdir().unwrap();
    let (code, _, err) = novo(&["lesson", "lint", "--dir", dir.path().to_str().unwrap()]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("UPDATE_LESSON_REGISTRY"), "{err}");
}

#[test]
fn steps_lists_each_step_and_flags_the_unscripted_one() {
    let dir = scratch();
    let (code, out, err) = novo(&[
        "lesson",
        "steps",
        "x",
        "--dir",
        dir.path().to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[1].starts_with("act") && lines[1].contains("NOT SCRIPTED"),
        "{out}"
    );
}

#[test]
fn preview_names_the_lesson_and_the_folder_it_starts_from() {
    let dir = scratch();
    let (code, out, _) = novo(&[
        "lesson",
        "preview",
        "x",
        "--dir",
        dir.path().to_str().unwrap(),
        "--app",
        "kopercad-test",
        "--dry-run",
    ]);
    assert_eq!(code, 0);
    assert!(
        out.contains("KOPERCAD_LESSONS=") && out.ends_with("kopercad-test --lesson x\n"),
        "{out}"
    );
    let (code, _, err) = novo(&[
        "lesson",
        "preview",
        "nope",
        "--dir",
        dir.path().to_str().unwrap(),
        "--dry-run",
    ]);
    assert_eq!(code, 2, "{err}");
}
