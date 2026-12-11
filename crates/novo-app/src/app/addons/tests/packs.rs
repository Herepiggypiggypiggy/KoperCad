//! Content kinds of add-on API 3 read by the program: a lesson pack adds lessons to Learn and a
//! safety function set adds functions to the Safety window; turning the add-on off takes both
//! away, and the built-in lessons are never replaced.

use novo_addons::{InstallOptions, pack::pack_parts};

use crate::app::gate1_tests::Drive;

const MANIFEST: &str = r#"[addon]
id = "kit-test"
name = "Kit test"
version = "1.0.0"
publisher = "Tester"
api_version = 3

[[contribute]]
kind = "lesson-pack"
file = "data/lessons/lesson-pack.toml"

[[contribute]]
kind = "safety-function-set"
file = "data/hoist.safety-set.toml"
"#;

const LESSON: &str = "format = 1\nid = \"kit-hoist\"\nversion = 1\nstatus = \"early\"\ntitle = \"Kit hoist\"\nexplain = \"e\"\nsummary = \"s\"\ntrack = \"kit-track\"\norder = 1\nlevel = \"beginner\"\nminutes = 5\nproject = \"@blank\"\n\n[[step]]\nid = \"one\"\ntitle = \"One\"\ntext = \"Read this.\"\nexpect = { live = true }\nsolve = [ { command = \"sim.live\" } ]\n";

const SET: &str = "[set]\nid = \"hoist\"\ntitle = \"Hoist\"\n\n[[function]]\nname = \"Upper limit\"\nkind = \"protective\"\nstop_category = 0\n\n[[function]]\nname = \"E-stop\"\nkind = \"estop\"\n";

fn install(d: &mut Drive) {
    let data: Vec<(String, Vec<u8>)> = [
        (
            "data/lessons/lesson-pack.toml",
            "[pack]\nid = \"kit\"\ntitle = \"Kit lessons\"\n",
        ),
        (
            "data/lessons/tracks.toml",
            "[[track]]\nid = \"kit-track\"\ntitle = \"Kit track\"\n",
        ),
        ("data/lessons/kit-hoist/lesson.toml", LESSON),
        ("data/hoist.safety-set.toml", SET),
    ]
    .iter()
    .map(|(p, t)| ((*p).to_owned(), t.as_bytes().to_vec()))
    .collect();
    let bytes = pack_parts(MANIFEST.as_bytes(), &data, None).expect("packs");
    d.app
        .wb
        .addons
        .store
        .as_ref()
        .expect("store")
        .install_bytes(
            &bytes,
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .expect("installs");
    d.app.refresh_addons();
}

fn drive() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    (d, dir)
}

#[test]
fn a_lesson_pack_and_a_function_set_appear_and_go_with_the_add_on() {
    let (mut d, _dir) = drive();
    let built_in = d.app.learn.catalog.entries.len();
    assert!(d.app.learn.catalog.get("kit-hoist").is_none());
    assert!(d.app.wb.addons.safety_sets.is_empty());

    install(&mut d);
    let learn = &d.app.learn;
    assert!(
        learn.catalog.get("kit-hoist").is_some(),
        "{:?}",
        learn.notes
    );
    assert_eq!(learn.catalog.entries.len(), built_in + 1);
    assert!(learn.catalog.tracks.iter().any(|t| t.id == "kit-track"));
    assert_eq!(learn.pack_reports.len(), 1);
    assert_eq!(learn.pack_reports[0].lessons, ["kit-hoist"]);
    let sets = &d.app.wb.addons.safety_sets;
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].functions.len(), 2);
    assert_eq!(sets[0].addon_id, "kit-test");

    d.app
        .wb
        .addons
        .store
        .as_ref()
        .unwrap()
        .set_enabled("kit-test", false)
        .unwrap();
    d.app.refresh_addons();
    assert!(d.app.learn.catalog.get("kit-hoist").is_none());
    assert_eq!(d.app.learn.catalog.entries.len(), built_in);
    assert!(d.app.wb.addons.safety_sets.is_empty());
}

#[test]
fn a_stopped_add_on_brings_no_lessons_and_no_function_sets() {
    let (mut d, _dir) = drive();
    install(&mut d);
    assert!(d.app.learn.catalog.get("kit-hoist").is_some());
    assert_eq!(d.app.wb.addons.safety_sets.len(), 1);
    // The engine of the add-on stopped this run: it adds nothing until it is turned off and on.
    d.app
        .wb
        .addons
        .stopped
        .insert("kit-test".to_owned(), "the engine stopped".to_owned());
    d.app.refresh_addons();
    assert!(d.app.learn.catalog.get("kit-hoist").is_none());
    assert!(d.app.wb.addons.safety_sets.is_empty());
}
