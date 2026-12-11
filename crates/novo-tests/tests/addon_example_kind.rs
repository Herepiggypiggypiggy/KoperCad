//! Add-on API 3, contribution kind `example`: a package that carries a spec folder is installed
//! into a store, its example is found through `AddonSet::contributions("example")`, read through
//! `AddonSet::read_file` (hashes checked again) and built, and it builds the same project as the
//! embedded copy of the same files. Also: a kit that is disabled serves nothing.

use std::path::Path;

use novo_addons::{AppInfo, InstallOptions, Store, Version, pack};
use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};

const DOOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/roller-door");

fn kit_folder(dir: &Path) -> std::path::PathBuf {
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
name = "Kit"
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
    src
}

fn store(dir: &Path) -> Store {
    Store::new(
        dir.join("addons"),
        AppInfo {
            version: Version::new(0, 1, 0),
            api_version: novo_addons::API_VERSION,
        },
    )
}

#[test]
fn an_installed_kit_example_builds_the_same_project() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = pack::pack_dir(&kit_folder(dir.path()), None).unwrap();
    let store = store(dir.path());
    store
        .install_bytes(
            &bytes,
            InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    let set = store.scan();
    let list = set.contributions("example");
    assert_eq!(list.len(), 1);
    let read = |id: &str, path: &str| {
        set.read_file(id, path)
            .map_err(|e| e.to_string())
            .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
    };
    let (ok, bad) = external::load_all(&list, &read);
    assert!(bad.is_empty(), "{bad:?}");
    assert_eq!(ok.len(), 1);
    let mut a = Document::new(Project::new(""));
    build_spec(&mut a, &ok[0].spec).unwrap();
    let mut b = Document::new(Project::new(""));
    build_spec(&mut b, &novo_examples::spec::embedded::roller_door()).unwrap();
    assert_eq!(a.project().to_json(), b.project().to_json());

    // Off: nothing is served, nothing is listed.
    store.set_enabled("kit", false).unwrap();
    let set = store.scan();
    assert!(set.contributions("example").is_empty());
    assert!(
        set.read_file("kit", "data/examples/door/example.toml")
            .is_err()
    );
}

#[test]
fn an_example_under_api_2_is_refused_at_install() {
    let dir = tempfile::tempdir().unwrap();
    let src = kit_folder(dir.path());
    let m = std::fs::read_to_string(src.join("manifest.toml")).unwrap();
    std::fs::write(
        src.join("manifest.toml"),
        m.replace("api_version = 3", "api_version = 2"),
    )
    .unwrap();
    let err = pack::pack_dir(&src, None)
        .and_then(|b| {
            novo_addons::Package::read(&b, &novo_addons::TrustStore::default()).map(|_| ())
        })
        .unwrap_err()
        .to_string();
    assert!(err.contains("needs add-on API 3"), "{err}");
}

#[test]
fn a_package_cannot_point_an_example_outside_itself() {
    // The manifest check refuses `..` at install; the loader refuses it too if a reader ever
    // serves it.
    let dir = tempfile::tempdir().unwrap();
    let src = kit_folder(dir.path());
    let m = std::fs::read_to_string(src.join("manifest.toml")).unwrap();
    std::fs::write(
        src.join("manifest.toml"),
        m.replace(
            "data/examples/door/example.toml",
            "data/../../outside/example.toml",
        ),
    )
    .unwrap();
    assert!(pack::pack_dir(&src, None).is_err(), "the packer refuses ..");
    let read = |_: &str, path: &str| -> Result<String, String> {
        panic!("the reader was asked for {path:?}")
    };
    let list = vec![(
        "kit".to_owned(),
        "data/../../outside/example.toml".to_owned(),
    )];
    let (ok, bad) = external::load_all(&list, &read);
    assert!(ok.is_empty());
    assert_eq!(bad.len(), 1);
}
