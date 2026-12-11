//! Examples an add-on carries (add-on API 3, kind `example`): an installed package adds a row to
//! Ctrl+K, running it opens the project, and turning the add-on off takes the row away.

use std::path::Path;

use novo_addons::{InstallOptions, pack};
use novo_workflow::palette::{Mode, Target};

use crate::app::gate1_tests::Drive;

const DOOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/roller-door");

fn kit(dir: &Path) -> Vec<u8> {
    let src = dir.join("kit");
    let data = src.join("data/examples/door");
    std::fs::create_dir_all(&data).unwrap();
    for f in [
        "example.toml",
        "devices.toml",
        "drawing.toml",
        "wiring.toml",
        "cabinet.toml",
    ] {
        std::fs::copy(Path::new(DOOR).join(f), data.join(f)).unwrap();
    }
    std::fs::write(
        src.join("manifest.toml"),
        r#"[addon]
id = "kit"
name = "Door kit"
version = "1.0.0"
publisher = "Tester"
api_version = 3
permissions = []

[[contribute]]
kind = "example"
file = "data/examples/door/example.toml"
"#,
    )
    .unwrap();
    pack::pack_dir(&src, None).unwrap()
}

fn rows(d: &mut Drive, query: &str) -> Vec<novo_workflow::palette::Row> {
    d.app.wb.field.open(Mode::All, None);
    d.app.wb.field.type_text(query);
    let rows = d.app.with_field(|field, sources| field.rows(sources));
    d.app.wb.field.close();
    rows
}

#[test]
fn an_add_on_example_is_found_in_ctrl_k_and_opens_and_goes_with_the_add_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    assert!(
        rows(&mut d, "roller door")
            .iter()
            .all(|r| !matches!(r.target, Target::Addon(_))),
        "nothing before the add-on is installed"
    );
    let bytes = kit(dir.path());
    d.app
        .wb
        .addons
        .store
        .as_ref()
        .unwrap()
        .install_bytes(
            &bytes,
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    assert_eq!(d.app.wb.addons.examples.len(), 1);
    assert!(d.app.wb.addons.example_errors.is_empty());

    let found = rows(&mut d, "roller door");
    let row = found
        .iter()
        .find(|r| matches!(&r.target, Target::Addon(id) if id == "addon-example:kit:roller-door"))
        .expect("Ctrl+K lists the add-on's example");
    let ctx = d.ctx.clone();
    d.app.run_target(&ctx, row.target.clone());
    d.frame();
    let doc = d.app.backend.document().expect("a project is open");
    assert_eq!(doc.project().info().name, "Roller door (example)");
    assert!(doc.project().devices().count() > 5);

    d.app
        .wb
        .addons
        .store
        .as_ref()
        .unwrap()
        .set_enabled("kit", false)
        .unwrap();
    d.app.refresh_addons();
    assert!(d.app.wb.addons.examples.is_empty());
    assert!(
        rows(&mut d, "roller door")
            .iter()
            .all(|r| !matches!(&r.target, Target::Addon(id) if id.starts_with("addon-example:"))),
        "turned off: the row is gone"
    );
}

#[test]
fn a_broken_add_on_example_is_kept_out_of_the_list_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let src = dir.path().join("kit");
    let bytes = kit(dir.path());
    // Break one file of the example and pack again.
    std::fs::write(src.join("data/examples/door/wiring.toml"), "not = [valid").unwrap();
    let broken = pack::pack_dir(&src, None).unwrap();
    assert_ne!(bytes, broken);
    d.app
        .wb
        .addons
        .store
        .as_ref()
        .unwrap()
        .install_bytes(
            &broken,
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    assert!(d.app.wb.addons.examples.is_empty());
    assert_eq!(d.app.wb.addons.example_errors.len(), 1);
    assert!(
        d.app.wb.addons.example_errors[0]
            .message
            .contains("wiring.toml")
    );
}

#[test]
fn an_add_on_cog_is_read_with_its_program_and_goes_with_the_add_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons/kit-cogs-0.1.0.kcaddon");
    d.app
        .wb
        .addons
        .store
        .as_ref()
        .unwrap()
        .install_file(
            &fixture,
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    let cogs = &d.app.wb.addons.cogs;
    assert_eq!(cogs.len(), 1);
    assert_eq!(cogs[0].file, "kit-delay.cog.toml");
    assert_eq!(cogs[0].addon_name, "Cogs kit");
    assert!(!cogs[0].st.is_empty());
    d.app
        .wb
        .addons
        .store
        .as_ref()
        .unwrap()
        .set_enabled("kit-cogs", false)
        .unwrap();
    d.app.refresh_addons();
    assert!(d.app.wb.addons.cogs.is_empty(), "turned off: no cogs");
}
