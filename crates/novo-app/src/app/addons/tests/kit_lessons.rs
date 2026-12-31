//! The lessons the kits ship, played like the built-in ones: every step's own solve has to make
//! its check tick on the kit's example, and nothing in the text may name what this build lacks.

use novo_addons::InstallOptions;

use crate::app::gate1_tests::Drive;
use crate::app::learn::replay::Outcome;

/// The kit packages of `qa/fixtures/addons` whose lessons are played.
const KITS: [&str; 1] = ["process-pumping-0.2.0.kcaddon"];

/// A program that has the add-on `kit` and nothing else: what a lesson allowed or left behind may
/// not help the next one.
fn with_kit(kit: &str) -> (tempfile::TempDir, Drive) {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/addons");
    // The programs a test before this one on the same thread allowed.
    if let Some(cogs) = crate::app::cogs::cog_folder() {
        let _ = std::fs::remove_dir_all(cogs);
    }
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
    (dir, d)
}

#[test]
fn every_kit_lesson_replays_from_its_own_solve() {
    for kit in KITS {
        let (_dir, d) = with_kit(kit);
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
            let (_dir, mut d) = with_kit(kit);
            for (step, outcome) in d.replay_lesson(id) {
                if !matches!(outcome, Outcome::Ticked | Outcome::Reading) {
                    wrong.push(format!("{id}/{step}: {outcome:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{kit}: {wrong:#?}");
    }
}

/// A step that sends the learner to a page and then points at a switch keeps that page, though the
/// switch has a second contact on an earlier one.
#[test]
fn a_step_points_at_the_drawing_of_a_device_on_the_page_in_view() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app
        .new_pump_station(&novo_examples::lineup::PumpStationInput::default());
    d.frame();
    let pages: std::collections::BTreeSet<_> = {
        let project = d.app.backend.document().unwrap().project();
        let switch = project
            .devices()
            .find(|x| x.tag.to_string() == "=PS+CAB-S112")
            .unwrap()
            .id;
        project
            .symbols_of_device(switch)
            .iter()
            .map(|s| s.page)
            .collect()
    };
    assert_eq!(pages.len(), 2, "the switch is drawn on two pages");
    let target = novo_learn::Target {
        at: Some(novo_learn::lesson::At {
            device: Some("-S112".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    for page in pages {
        d.app.show_page(page);
        let spot = d.app.learn_canvas_spot(&target).expect("on the canvas");
        assert_eq!(spot.page, page);
    }
}
