//! Templates, wizards and parts files of an installed add-on API 3 package.

mod common;

use common::*;
use novo_addons::pack::pack_parts;
use novo_addons::{AppInfo, Content, InstallOptions, Store, Version};

fn store(dir: &std::path::Path) -> Store {
    Store::new(
        dir.join("addons"),
        AppInfo {
            version: Version::new(0, 1, 0),
            api_version: novo_addons::API_VERSION,
        },
    )
}

const WIZARD: &str = r#"
format = 1
[wizard]
id = "configure"
title = "New crane project"
generator = "generate.crane_project"
[[field]]
id = "units"
label = "Hoist units"
kind = "number"
param = "hoist_units"
min = 1
max = 4
default = 1
"#;

const TEMPLATE: &str = r#"
format = 1
[template]
id = "overhead-crane"
name = "Overhead crane"
description = "Girder, hoists and radio."
wizard = "configure"
keywords = ["crane"]
"#;

const DIRECT: &str = r#"
format = 1
[template]
id = "two-hoist"
name = "Crane with two hoists"
description = "Two hoists, both on drives."
generator = "generate.crane_project"
params = { hoist_units = 2, hoist_drive = "frequency" }
"#;

const PARTS: &str = r#"
format = 1
[[part]]
manufacturer = "Acme"
order_number = "HC-25"
data = { rated_current_a = 25.0 }
sources = { rated_current_a = "maker_datasheet" }
provenance = { source = "authored" }
"#;

fn kit(extra_files: &[(&str, &str)], contribute: &str) -> Vec<u8> {
    let manifest =
        manifest("kit", "1.0.0", contribute).replace("api_version = 1", "api_version = 3");
    let mut files = files("kit", "");
    for (n, t) in extra_files {
        files.push(((*n).to_owned(), t.as_bytes().to_vec()));
    }
    pack_parts(manifest.as_bytes(), &files, None).unwrap()
}

fn contribute(kind: &str, file: &str) -> String {
    format!("\n[[contribute]]\nkind = \"{kind}\"\nfile = \"{file}\"\n")
}

fn loaded(extra_files: &[(&str, &str)], contribute: &str) -> Content {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path());
    store
        .install_bytes(
            &kit(extra_files, contribute),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    Content::load(&store.scan())
}

#[test]
fn templates_wizards_and_parts_of_a_running_add_on_are_read() {
    let c = loaded(
        &[
            ("data/crane/configure.wizard.toml", WIZARD),
            ("data/crane/overhead.template.toml", TEMPLATE),
            ("data/crane/direct.template.toml", DIRECT),
            ("data/crane/crane.parts.toml", PARTS),
        ],
        &(contribute("wizard", "data/crane/configure.wizard.toml")
            + &contribute("template", "data/crane/overhead.template.toml")
            + &contribute("template", "data/crane/direct.template.toml")
            + &contribute("parts", "data/crane/crane.parts.toml")),
    );
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    assert_eq!(c.templates.len(), 2);
    assert_eq!(
        c.templates[0].full_id(),
        "addon.kit.template.overhead-crane"
    );
    assert_eq!(c.templates[0].addon_name, "Demo kit");
    assert!(c.wizard("kit", "configure").is_some());
    assert!(c.template("addon.kit.template.two-hoist").is_some());
    assert_eq!(c.parts.len(), 1);
    assert!(c.parts[0].text.contains("HC-25"));
}

#[test]
fn a_bad_file_is_left_out_with_its_reason_and_the_rest_stays() {
    let c = loaded(
        &[
            (
                "data/a.wizard.toml",
                &WIZARD.replace("generate.crane_project", "generate.nothing"),
            ),
            ("data/b.template.toml", TEMPLATE),
            ("data/c.template.toml", DIRECT),
        ],
        &(contribute("wizard", "data/a.wizard.toml")
            + &contribute("template", "data/b.template.toml")
            + &contribute("template", "data/c.template.toml")),
    );
    assert!(c.wizards.is_empty());
    // the first template opened that wizard, so it goes too; the direct one stays
    assert_eq!(c.templates.len(), 1);
    assert_eq!(c.templates[0].template.id, "two-hoist");
    let all = c.problems.join("\n");
    assert!(all.contains("not a generator this program offers"), "{all}");
    assert!(
        all.contains("opens a wizard this add-on does not have"),
        "{all}"
    );
}

#[test]
fn a_disabled_add_on_contributes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path());
    store
        .install_bytes(
            &kit(
                &[("data/a.template.toml", DIRECT)],
                &contribute("template", "data/a.template.toml"),
            ),
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    assert_eq!(Content::load(&store.scan()).templates.len(), 1);
    store.set_enabled("kit", false).unwrap();
    assert_eq!(Content::load(&store.scan()), Content::default());
}
