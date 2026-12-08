//! `kopercad-cli example new` and `example build`, driven through `novo_cli::run`.

use std::path::Path;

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

fn door_folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/roller-door")
}

#[test]
fn the_door_spec_builds_to_a_project_file_that_checks_clean() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("door.kopercad");
    let (code, out, err) = novo(&[
        "example",
        "build",
        door_folder().to_str().unwrap(),
        "--output",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("4 pages"), "{out}");
    let (code, out, _) = novo(&["check", file.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn build_never_replaces_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("door.kopercad");
    std::fs::write(&file, "mine").unwrap();
    let (code, _, err) = novo(&[
        "example",
        "build",
        door_folder().to_str().unwrap(),
        "--output",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, novo_cli::exit::WRITE, "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
}

#[test]
fn a_new_skeleton_builds_and_an_existing_folder_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().to_str().unwrap();
    let (code, out, err) = novo(&["example", "new", "pump-line", "--dir", base]);
    assert_eq!(code, 0, "{out}{err}");
    let folder = dir.path().join("pump-line");
    for f in [
        "example.toml",
        "devices.toml",
        "drawing.toml",
        "wiring.toml",
        "cabinet.toml",
        "README.md",
    ] {
        assert!(folder.join(f).exists(), "{f}");
    }
    let built = dir.path().join("pump-line.kopercad");
    let (code, out, err) = novo(&[
        "example",
        "build",
        folder.to_str().unwrap(),
        "--output",
        built.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let (code, _, _) = novo(&["example", "new", "pump-line", "--dir", base]);
    assert_eq!(code, novo_cli::exit::WRITE);
    let (code, _, _) = novo(&["example", "new", "Bad Id", "--dir", base]);
    assert_eq!(code, novo_cli::exit::USAGE);
}

#[test]
fn a_spec_with_problems_is_listed_not_built() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().to_str().unwrap();
    novo(&["example", "new", "bad", "--dir", base]);
    let folder = dir.path().join("bad");
    std::fs::write(
        folder.join("wiring.toml"),
        "[[wire]]\npage = \"9\"\nfrom = \"a:1\"\nto = \"b:1\"\n",
    )
    .unwrap();
    let file = dir.path().join("bad.kopercad");
    let (code, out, _) = novo(&[
        "example",
        "build",
        folder.to_str().unwrap(),
        "--output",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(out.contains("unknown page 9"), "{out}");
}
