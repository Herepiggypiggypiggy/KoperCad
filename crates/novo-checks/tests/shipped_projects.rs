//! The shipped lesson and example projects must not light up the
//! EPLAN-style checks that every project runs by default.

use std::path::{Path, PathBuf};

use novo_checks::{ProblemKind, check};
use novo_core::Project;

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            json_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
}

#[test]
fn shipped_projects_have_no_eplan_style_problems() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    json_files(&root.join("assets/lessons"), &mut files);
    json_files(&root.join("docs/examples"), &mut files);
    let watched = [
        // The shipped projects are drawn right: no short of any kind.
        ProblemKind::PotentialConflict,
        ProblemKind::AmbiguousInterruption,
        ProblemKind::WireNumber,
        ProblemKind::UntaggedDevice,
        ProblemKind::UnnamedTerminal,
        ProblemKind::DuplicatePage,
        ProblemKind::DanglingJunction,
        ProblemKind::UnwiredTerminal,
        ProblemKind::StrayWireEnd,
        ProblemKind::ContactType,
        ProblemKind::ContactPosition,
        ProblemKind::ContactDrawnTwice,
        ProblemKind::VoltageClassMix,
        ProblemKind::ConductorContinuity,
        ProblemKind::MotorPhases,
        ProblemKind::CoilSupply,
        ProblemKind::PlugPinOneSided,
        ProblemKind::RelaySize,
        ProblemKind::CoilOnPowerFeed,
        ProblemKind::CableText,
        ProblemKind::NeutralUse,
        ProblemKind::TagRule,
        ProblemKind::DisplayedTag,
        ProblemKind::StructureCode,
        ProblemKind::WireRange,
        ProblemKind::PointOccupied,
        ProblemKind::FerruleUse,
    ];
    // A lesson's finished drawing starts from a shipped example; a problem that example's own golden
    // checks file already records (the pump station's LVL float-switch branch, an info) is the
    // example's, not the lesson's.
    let recorded: Vec<String> = std::fs::read_dir(root.join("examples"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("golden/checks.txt")).ok())
        .flat_map(|t| t.lines().map(str::to_owned).collect::<Vec<_>>())
        .collect();
    let mut loaded = 0;
    let mut bad = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let Ok(project) = Project::from_json(&text) else {
            continue;
        };
        loaded += 1;
        for problem in check(&project) {
            if watched.contains(&problem.kind)
                && !recorded
                    .iter()
                    .any(|l| l.contains(problem.message.as_str()))
            {
                bad.push(format!("{}: {}", file.display(), problem.message));
            }
        }
    }
    assert!(loaded > 0, "no shipped project loaded");
    assert!(bad.is_empty(), "{loaded} loaded:\n{}", bad.join("\n"));
}
