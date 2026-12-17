//! Two lessons written in parallel merge without a conflict (docs/learning/PIPELINE.md, "Files a
//! lesson owns"). Everything a new lesson adds is inside its own folder, so this runs the real
//! `git merge` of two branches that each add a lesson to the same learning path, the same
//! programme and the same track, and checks the merged folder holds both.

use std::path::{Path, PathBuf};
use std::process::Command;

use novo_learn::catalog::{self, Catalog};

fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git runs");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// What a new lesson adds, and nothing else: the folder with its steps, claims, baseline row,
/// its place in a path and, for a self-check, its programme.
fn add_lesson(root: &Path, id: &str, path_order: i32, selfcheck: bool) {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let kind = if selfcheck {
        "kind = \"selfcheck\"\ngrade = [\"checks\"]\nprogramme = \"lead\"\n"
    } else {
        ""
    };
    std::fs::write(
        dir.join("lesson.toml"),
        format!(
            "format = 1\nid = \"{id}\"\nversion = 1\nstatus = \"draft\"\ntitle = \"{id}\"\nsummary = \"s\"\ntrack = \"start\"\norder = 500\nproject = \"@blank\"\npaths = [{{ id = \"first-hour\", order = {path_order} }}]\n{kind}\n[[step]]\nid = \"a\"\ntitle = \"A\"\ntext = \"t\"\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("claims.toml"),
        "tests = [\"crates/x.rs::a_test\"]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("baseline.txt"),
        format!("{id} draft done done done done done done done done n/a\n"),
    )
    .unwrap();
    std::fs::write(dir.join("quality-allow.txt"), format!("{id}/a [hold]\n")).unwrap();
}

#[test]
fn two_new_lessons_added_in_parallel_merge_without_a_conflict() {
    if !git(Path::new("."), &["--version"]).0 {
        eprintln!("git is not installed: the merge proof is skipped");
        return;
    }
    let repo: PathBuf =
        std::env::temp_dir().join(format!("kopercad-parallel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    let lessons = repo.join("assets/lessons");
    std::fs::create_dir_all(&repo).unwrap();
    // The shipped shared files, as they are on main today.
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    for shared in ["paths", "programmes"] {
        copy_dir(&shipped.join(shared), &lessons.join(shared));
    }
    for file in ["tracks.toml", "glossary.toml"] {
        std::fs::create_dir_all(&lessons).unwrap();
        std::fs::copy(shipped.join(file), lessons.join(file)).unwrap();
    }
    assert!(git(&repo, &["init", "-q", "-b", "main"]).0);
    git(&repo, &["add", "-A"]);
    assert!(git(&repo, &["commit", "-q", "-m", "main"]).0);

    // Lesson one and lesson two: written on their own branches from the same main, both into the
    // same path ("first-hour") and the same programme (a self-check of "lead").
    for (branch, id, order, selfcheck) in [
        ("lesson-one", "zz-parallel-one", 900, true),
        ("lesson-two", "zz-parallel-two", 910, true),
    ] {
        assert!(git(&repo, &["checkout", "-q", "-b", branch, "main"]).0);
        add_lesson(&lessons, id, order, selfcheck);
        git(&repo, &["add", "-A"]);
        assert!(git(&repo, &["commit", "-q", "-m", branch]).0);
    }
    assert!(git(&repo, &["checkout", "-q", "main"]).0);
    assert!(git(&repo, &["merge", "-q", "--no-edit", "lesson-one"]).0);
    let (merged, log) = git(&repo, &["merge", "--no-edit", "lesson-two"]);
    assert!(merged, "the second lesson conflicts with the first:\n{log}");

    // And the merged folder really holds both, in their path and programme.
    let (files, _) = catalog::read_dir(&lessons).unwrap();
    let cat = Catalog::from_files(&files);
    let path = cat
        .paths
        .iter()
        .find(|p| p.id == "first-hour")
        .expect("path");
    let at = |id: &str| path.lessons.iter().position(|l| l == id);
    assert!(at("zz-parallel-one").is_some() && at("zz-parallel-one") < at("zz-parallel-two"));
    assert!(at("zz-parallel-two").is_some());
    let lead = cat.programme("lead").expect("programme");
    assert!(lead.selfcheck.iter().any(|s| s == "zz-parallel-one"));
    assert!(lead.selfcheck.iter().any(|s| s == "zz-parallel-two"));
    let claims = novo_learn::scorecard::Claims::from_dir(&lessons).unwrap();
    assert!(claims.backs("zz-parallel-one") && claims.backs("zz-parallel-two"));
    let rows = novo_learn::scorecard::read_baseline(&lessons);
    assert!(rows.contains("zz-parallel-one draft") && rows.contains("zz-parallel-two draft"));
    let allowed =
        novo_learn::quality::parse_baseline(&novo_learn::quality::read_baseline_dir(&lessons));
    assert!(
        allowed.contains("zz-parallel-one/a [hold]")
            && allowed.contains("zz-parallel-two/a [hold]")
    );
    let _ = std::fs::remove_dir_all(&repo);
}
