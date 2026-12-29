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
            // The one exception. C10 (`house_rules::voltage_classes`) is a house convention:
            // "houses that keep the voltage classes apart give them separate function codes". No
            // held standard asks for that, and a cabinet's own 24 V supply sits in the same
            // function as the mains that feeds it. The redundant supply lesson starts from
            // `@example:pump-station`, which already has both under =PMP and is silent only
            // because its L1 carries no stated voltage. The phase the learner types, L3, carries
            // 400 V, so the same correct arrangement is now seen.
            // The feeder macro lesson ends with the placed feeder F4 not yet connected to
            // the board (its supply and earth are still open), so its motor is truly not
            // earthed there.
            let expected = (problem.kind == ProblemKind::VoltageClassMix
                && problem.message.ends_with("under =PMP")
                && file.ends_with("alu-308-redundant-24v-ups/finished.json"))
                || (problem.kind == ProblemKind::ConductorContinuity
                    && problem.message.starts_with("=MCC+F4-M2:")
                    && file.ends_with("alu-322-feeder-macro/finished.json"));
            if watched.contains(&problem.kind) && !expected {
                bad.push(format!("{}: {}", file.display(), problem.message));
            }
        }
    }
    assert!(loaded > 0, "no shipped project loaded");
    assert!(bad.is_empty(), "{loaded} loaded:\n{}", bad.join("\n"));
}
