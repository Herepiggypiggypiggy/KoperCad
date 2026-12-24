//! The lessons the kits ship, played like the built-in ones: every step's own solve has to make
//! its check tick on the kit's example, and nothing in the text may name what this build lacks.

use novo_addons::InstallOptions;

use crate::app::gate1_tests::Drive;
use crate::app::learn::replay::Outcome;

/// The kit packages of `qa/fixtures/addons` whose lessons are played.
const KITS: [&str; 1] = ["process-pumping-0.2.0.kcaddon"];

#[test]
fn every_kit_lesson_replays_from_its_own_solve() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/addons");
    for kit in KITS {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.init_addons_at(dir.path().join("addons"));
        d.app
            .wb
            .addons
            .store
            .as_ref()
            .expect("store")
            .install_bytes(
                &std::fs::read(fixtures.join(kit)).expect(kit),
                InstallOptions {
                    accept_unsigned: true,
                    enable: true,
                },
            )
            .expect(kit);
        d.app.refresh_addons();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        let ids: Vec<String> = d
            .app
            .learn
            .pack_reports
            .iter()
            .flat_map(|r| r.lessons.clone())
            .collect();
        assert!(!ids.is_empty(), "{kit} brings no lessons");
        let mut wrong: Vec<String> = d
            .app
            .learn
            .lint_report()
            .findings
            .iter()
            .filter(|f| ids.contains(&f.lesson))
            .map(|f| format!("{}: {}", f.lesson, f.message))
            .collect();
        for id in &ids {
            for (step, outcome) in d.replay_lesson(id) {
                if !matches!(outcome, Outcome::Ticked | Outcome::Reading) {
                    wrong.push(format!("{id}/{step}: {outcome:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{kit}: {wrong:#?}");
    }
}
