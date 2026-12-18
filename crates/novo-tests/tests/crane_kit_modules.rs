//! The machine modules of the crane kit (`addons/crane-kit/pack/data/modules`, kind `machine-module`):
//! each descriptor loads and validates, passes the matcher's self-test against the mirror of its own
//! ports, names a generator the program exposes, and the package the build script writes offers each
//! one through the capability registry. A crane's lifting zone and `crane_in_zone` interlock meet the
//! stand-ins of the other kits through the matcher.

use std::path::Path;

use novo_site::interface::{Domain, ModuleDescriptor, PortKind, Severity};
use novo_site::matcher::{Verdict, connect, mirror, self_test};

fn dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data/modules")
}

fn modules() -> Vec<(String, ModuleDescriptor)> {
    let mut v: Vec<_> = std::fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".module.toml"))
        .map(|n| {
            let d =
                ModuleDescriptor::from_file(&dir().join(&n)).unwrap_or_else(|e| panic!("{n}: {e}"));
            (n, d)
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

#[test]
fn the_kit_describes_its_four_crane_types() {
    let ids: Vec<String> = modules()
        .iter()
        .map(|(_, d)| d.id().as_str().to_owned())
        .collect();
    assert_eq!(
        ids,
        [
            "crane.gantry",
            "crane.jib",
            "crane.monorail",
            "crane.overhead"
        ]
    );
}

#[test]
fn every_descriptor_is_valid_and_passes_the_matcher_self_test() {
    for (file, d) in modules() {
        assert_eq!(d.module.kit, "crane-kit", "{file}");
        assert_eq!(d.module.domain, Domain::Crane, "{file}");
        let errors: Vec<_> = d
            .validate()
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{file}: {errors:?}");
        let warnings: Vec<_> = d
            .validate()
            .into_iter()
            .filter(|i| i.severity == Severity::Warning)
            .collect();
        assert!(warnings.is_empty(), "{file}: {warnings:?}");
        assert!(self_test(&d).is_empty(), "{file}: {:?}", self_test(&d));
        let generator = d.module.generator.as_deref().unwrap();
        assert!(
            novo_addons::kit_content::generators::generator(generator).is_some(),
            "{file}: the program has no {generator}"
        );
        for kind in [
            PortKind::Power,
            PortKind::Safety,
            PortKind::LiftZone,
            PortKind::Interlock,
        ] {
            assert!(
                d.ports_of_kind(kind).next().is_some(),
                "{file}: no {kind:?} port"
            );
        }
    }
}

#[test]
fn every_port_number_says_where_it_comes_from() {
    for (file, d) in modules() {
        for p in &d.ports {
            assert!(
                p.source.as_deref().is_some_and(|s| !s.is_empty()),
                "{file}: port {} has no source",
                p.id.as_str()
            );
        }
    }
}

#[test]
fn a_crane_meets_the_mirror_of_each_port_directly() {
    for (file, d) in modules() {
        for p in &d.ports {
            assert_eq!(
                connect(p, &mirror(p)).verdict,
                Verdict::Direct,
                "{file} {}",
                p.id.as_str()
            );
        }
    }
}

#[test]
fn a_package_of_the_modules_is_offered_through_the_registry_until_the_kit_is_off() {
    // The same shape the build script writes: the [addon] header plus one [[contribute]] per file.
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack");
    let mut manifest = std::fs::read_to_string(pack.join("manifest.toml")).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (file, _) in modules() {
        let path = format!("data/modules/{file}");
        manifest.push_str(&format!(
            "\n[[contribute]]\nkind = \"machine-module\"\nfile = \"{path}\"\n"
        ));
        files.push((path, std::fs::read(dir().join(&file)).unwrap()));
    }
    let bytes = novo_addons::pack::pack_parts(manifest.as_bytes(), &files, None).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let store = novo_addons::Store::new(
        tmp.path().join("addons"),
        novo_addons::AppInfo {
            version: novo_addons::Version::new(0, 1, 0),
            api_version: novo_addons::API_VERSION,
        },
    );
    store
        .install_bytes(
            &bytes,
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    let cap = novo_addons::Capabilities::load(&store.scan());
    assert!(cap.problems.is_empty(), "{:?}", cap.problems);
    assert_eq!(cap.modules_in("crane").len(), 4);
    assert!(cap.has(novo_addons::CapabilityKind::MachineModule, "crane.overhead"));
    store.set_enabled("crane-kit", false).unwrap();
    let off = novo_addons::Capabilities::load(&store.scan());
    assert!(
        off.modules_in("crane").is_empty(),
        "a kit that is off offers nothing"
    );
}
