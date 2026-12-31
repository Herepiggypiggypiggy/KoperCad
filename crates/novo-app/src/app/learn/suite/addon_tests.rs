//! The add-on cards in the running program: what each says for what is installed, where a press
//! goes, the arrow, and where the cards and level tiles stand.

use super::addons::{Card, State};
use super::golden_tests as golden;
use super::space::Page;
use crate::app::lesson::verify_cables_tests::Lv;
use eframe::egui;
use novo_theme::metals;
use std::fmt::Write;
use std::path::Path;

fn start() -> (Lv, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut lv = Lv::start("placing-parts");
    lv.d.app.init_addons_at(dir.path().join("addons"));
    lv.d.app.learn.window = true;
    lv.frames(2);
    (lv, dir)
}

fn install(lv: &mut Lv, file: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons")
        .join(file);
    let store = lv.d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &path,
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    lv.d.app.refresh_addons();
    lv.frames(3);
}

fn card(lv: &Lv, id: &str) -> Card {
    lv.d.app
        .addon_cards()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no card {id}"))
}

fn ids(lv: &Lv) -> Vec<String> {
    lv.d.app.addon_cards().into_iter().map(|c| c.id).collect()
}

fn labels(lv: &mut Lv) -> Vec<(String, egui::Rect)> {
    lv.frames(2);
    lv.widgets()
}

fn press(lv: &mut Lv, start_of: &str) {
    let rect = labels(lv)
        .into_iter()
        .find(|(l, _)| l.contains(start_of))
        .unwrap_or_else(|| panic!("no control `{start_of}`"))
        .1;
    lv.click_screen(rect.center());
    lv.frames(3);
}

const ALL: [&str; 7] = [
    "crane-kit",
    "mcc-kit",
    "plc-kit",
    "conveyor-kit",
    "process-pumping",
    "building-kit",
    "controllers",
];

#[test]
fn a_card_says_what_is_installed_and_how_far_the_course_is() {
    let (mut lv, _dir) = start();
    assert_eq!(ids(&lv), ALL);
    assert!(
        lv.d.app
            .addon_cards()
            .iter()
            .all(|c| c.state == State::NotInstalled)
    );
    assert_eq!(card(&lv, "crane-kit").name, "Cranes");

    install(&mut lv, "process-pumping-0.2.0.kcaddon");
    // What is installed comes first.
    assert_eq!(ids(&lv)[0], "process-pumping");
    let State::Course { path, done, total } = card(&lv, "process-pumping").state else {
        panic!("{:?}", card(&lv, "process-pumping").state);
    };
    assert_eq!((done, total), (0, 3));
    assert_eq!(
        lv.d.app.addon_id_of_course(&path).as_deref(),
        Some("process-pumping")
    );
    assert_eq!(
        lv.d.app.addon_of_course(&path).as_deref(),
        Some("Process and pumping")
    );
    assert_eq!(lv.d.app.addon_id_of_course("no-such-course"), None);
    assert_eq!(
        lv.d.app.space_metal(&Page::Course(path.clone())),
        metals::addon("process-pumping")
    );
    assert_eq!(
        lv.d.app
            .space_metal(&Page::Course("no-such-course".to_owned())),
        metals::metal("tin")
    );
    assert!(
        labels(&mut lv)
            .iter()
            .any(|(l, _)| l == "Process and pumping: 0 of 3 lessons")
    );

    install(&mut lv, "conveyor-kit-0.1.0.kcaddon");
    assert!(
        matches!(
            card(&lv, "conveyor-kit").state,
            State::Course {
                done: 0,
                total: 5,
                ..
            }
        ),
        "{:?}",
        card(&lv, "conveyor-kit").state
    );

    // A kit with lessons and no course yet.
    install(&mut lv, "crane-kit-0.1.0.kcaddon");
    assert!(
        matches!(card(&lv, "crane-kit").state, State::Preparing(Some(_))),
        "{:?}",
        card(&lv, "crane-kit").state
    );

    let store = lv.d.app.wb.addons.store.clone().unwrap();
    store.set_enabled("crane-kit", false).unwrap();
    lv.d.app.refresh_addons();
    lv.frames(3);
    assert_eq!(card(&lv, "crane-kit").state, State::Off);
    lv.d.app
        .wb
        .addons
        .stopped
        .insert("process-pumping".to_owned(), "it stopped".to_owned());
    assert_eq!(card(&lv, "process-pumping").state, State::Broken);
}

#[test]
fn a_pack_of_an_unlisted_add_on_gets_a_card_only_with_lessons() {
    let (mut lv, _dir) = start();
    let report = |id: &str, lessons: &[&str]| novo_learn::PackReport {
        addon_id: id.to_owned(),
        lessons: lessons.iter().map(|s| (*s).to_owned()).collect(),
        ..Default::default()
    };
    lv.d.app.learn.pack_reports = vec![
        report("with-lessons", &["x"]),
        report("without", &[]),
        report("mcc-kit", &["x"]),
    ];
    let found = ids(&lv);
    assert_eq!(found.len(), 8, "{found:?}");
    assert_eq!(found[7], "with-lessons");
    assert_eq!(card(&lv, "with-lessons").name, "with-lessons");
}

#[test]
fn a_press_on_a_card_goes_where_the_card_says() {
    let (mut lv, _dir) = start();
    press(&mut lv, "Cranes: Not installed yet");
    assert!(lv.d.app.wb.addons.manager.is_some());
    lv.frames(2);
    let shown = crate::app::learn::nav_tests::painted(&mut lv);
    assert!(
        shown.contains("The add-on \"Crane kit\" is not installed"),
        "the pane says the add-on is not installed: {shown}"
    );
    // Escape closes the Add-ons window first, not Learn.
    for pressed in [true, false] {
        lv.d.frame_with(vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    lv.frames(3);
    assert!(lv.d.app.learn.window);
    lv.d.app.wb.addons.manager = None;

    install(&mut lv, "process-pumping-0.2.0.kcaddon");
    press(&mut lv, "Process and pumping: 0 of 3");
    assert!(lv.d.app.learn.only_path.is_some());
    assert!(lv.d.app.wb.addons.manager.is_none());
}

#[test]
fn the_arrow_steps_down_the_rows_and_back() {
    let (mut lv, _dir) = start();
    let more = |lv: &mut Lv, name: &str| labels(lv).iter().any(|(l, _)| l.ends_with(name));
    assert!(more(&mut lv, "More add-ons"));
    for _ in 0..4 {
        if more(&mut lv, "More add-ons") {
            press(&mut lv, "More add-ons");
            lv.frames(40);
        }
    }
    assert!(more(&mut lv, "Back to the first"));
    press(&mut lv, "Back to the first");
    lv.frames(40);
    assert!(more(&mut lv, "More add-ons"));
}

/// Where the tiles, the cards and the arrow stand, at a few window sizes.
#[test]
fn the_home_page_stands_as_designed() {
    let mut now = String::new();
    for (w, h) in [
        (700.0, 420.0),
        (911.0, 512.0),
        (1366.0, 768.0),
        (1920.0, 1080.0),
    ] {
        let (mut lv, _dir) = start();
        let mut at = Vec::new();
        for _ in 0..3 {
            at = lv.widgets_sized(egui::vec2(w, h));
        }
        writeln!(now, "== {w}x{h}").unwrap();
        let mut lines: Vec<String> = at
            .into_iter()
            .filter(|(label, _)| {
                label.contains("Not installed yet")
                    || label.ends_with("add-ons")
                    || ["Lead", "Tin", "Aluminium", "Koper"].contains(&label.as_str())
            })
            .map(|(label, r)| {
                format!(
                    "{label}: {:.0},{:.0} {:.0}x{:.0}",
                    r.min.x,
                    r.min.y,
                    r.width(),
                    r.height()
                )
            })
            .collect();
        lines.sort();
        for line in lines {
            writeln!(now, "{line}").unwrap();
        }
    }
    golden::check(
        "src/app/learn/suite/addon_home.golden",
        include_str!("addon_home.golden"),
        &now,
    );
}
