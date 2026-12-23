//! Add-on dependencies, the three Factory builder content kinds and the capability registry.

mod common;

use common::*;
use novo_addons::catalogue::{Catalogue, Why};
use novo_addons::deps;
use novo_addons::manifest::Manifest;
use novo_addons::pack::pack_parts;
use novo_addons::{
    AddonSet, AppInfo, Capabilities, CapabilityKind, InstallOptions, Status, Store, Version,
};
use std::collections::BTreeMap;

fn store(dir: &std::path::Path) -> Store {
    Store::new(
        dir.join("addons"),
        AppInfo {
            version: Version::new(0, 1, 0),
            api_version: novo_addons::API_VERSION,
        },
    )
}

fn tick() -> InstallOptions {
    InstallOptions {
        accept_unsigned: true,
        enable: true,
    }
}

/// An API 3 add-on with `extra` manifest text and extra files.
fn addon(id: &str, version: &str, extra: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let manifest = manifest(id, version, extra).replace("api_version = 1", "api_version = 3");
    let mut f = files(id, "");
    for (n, t) in more {
        f.push(((*n).to_owned(), t.as_bytes().to_vec()));
    }
    pack_parts(manifest.as_bytes(), &f, None).unwrap()
}

fn deps_block(requires: &str, recommends: &str) -> String {
    format!("\n[dependencies]\nrequires = [{requires}]\nrecommends = [{recommends}]\n")
}

fn contribute(kind: &str, file: &str) -> String {
    format!("\n[[contribute]]\nkind = \"{kind}\"\nfile = \"{file}\"\n")
}

// ---- manifest ---------------------------------------------------------------------------

fn parse(extra: &str) -> Result<Manifest, String> {
    let text = manifest("kit", "1.0.0", extra).replace("api_version = 1", "api_version = 3");
    // The manifest check wants every listed file under [files]; add them.
    let mut text = text;
    text.push_str("\n[files]\n");
    for p in [
        "data/main.panel.toml",
        "data/profile.toml",
        "data/icons.toml",
    ] {
        text.push_str(&format!("\"{p}\" = \"{}\"\n", "0".repeat(64)));
    }
    Manifest::parse(text.as_bytes()).map_err(|e| e.to_string())
}

#[test]
fn dependencies_parse_with_ranges_and_default_to_any_version() {
    let m = parse(&deps_block(
        r#"{ id = "plc-kit", version = ">=0.2, <1" }"#,
        r#"{ id = "crane-kit" }, { id = "conveyor-kit", version = "0.1" }"#,
    ))
    .unwrap();
    assert_eq!(m.dependencies.requires.len(), 1);
    assert_eq!(m.dependencies.recommends[0].version, "*");
    assert!(
        m.dependencies.requires[0]
            .requirement()
            .matches(Version::new(0, 3, 0))
    );
    assert!(
        !m.dependencies.requires[0]
            .requirement()
            .matches(Version::new(1, 0, 0))
    );
}

#[test]
fn bad_dependencies_are_refused_with_a_reason() {
    let e = |extra: String| parse(&extra).unwrap_err();
    assert!(e(deps_block(r#"{ id = "kit" }"#, "")).contains("cannot name itself"));
    assert!(e(deps_block(r#"{ id = "Bad Id" }"#, "")).contains("not a valid add-on id"));
    assert!(
        e(deps_block(r#"{ id = "plc-kit", version = "soon" }"#, "")).contains("must be versions")
    );
    assert!(
        e(deps_block(r#"{ id = "plc-kit" }"#, r#"{ id = "plc-kit" }"#)).contains("listed twice")
    );
    let many: Vec<String> = (0..17)
        .map(|i| format!("{{ id = \"kit-{i:02}\" }}"))
        .collect();
    assert!(e(deps_block(&many.join(","), "")).contains("at most 16"));
    // API 1 may not use them
    let text = manifest("kit", "1.0.0", &deps_block(r#"{ id = "plc-kit" }"#, ""));
    let err = Manifest::parse(text.as_bytes()).unwrap_err().to_string();
    assert!(err.contains("needs add-on API 3"), "{err}");
    // unknown keys are refused
    assert!(parse("\n[dependencies]\nrequirez = []\n").is_err());
}

#[test]
fn the_three_site_kinds_need_api_3_and_their_suffix() {
    let with_file = |kind: &str, file: &str, api: u32| {
        let mut text = manifest("kit", "1.0.0", &contribute(kind, file))
            .replace("api_version = 1", &format!("api_version = {api}"));
        text.push_str("\n[files]\n");
        for p in [
            "data/main.panel.toml",
            "data/profile.toml",
            "data/icons.toml",
            file,
        ] {
            text.push_str(&format!("\"{p}\" = \"{}\"\n", "0".repeat(64)));
        }
        Manifest::parse(text.as_bytes())
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    for (kind, ok, bad) in [
        (
            "machine-module",
            "data/crane.module.toml",
            "data/crane.toml",
        ),
        (
            "plc-library",
            "data/pump.plc-library.toml",
            "data/pump.lib.toml",
        ),
        (
            "site-template",
            "data/mini.site-template.toml",
            "data/mini.template.toml",
        ),
        (
            "standard-profile",
            "data/mini.standard.toml",
            "data/mini.template.toml",
        ),
        (
            "plc-family",
            "data/mini.family.toml",
            "data/mini.template.toml",
        ),
        (
            "rule-set",
            "data/mini.rules.toml",
            "data/mini.template.toml",
        ),
        (
            "module-set",
            "data/mini.module-set.toml",
            "data/mini.module.toml",
        ),
        (
            "symbol-map",
            "data/mini.symbols.toml",
            "data/mini.template.toml",
        ),
    ] {
        with_file(kind, ok, 3).unwrap();
        let e = with_file(kind, bad, 3).unwrap_err();
        assert!(e.contains(&format!("a {kind} file must be named")), "{e}");
        let e = with_file(kind, ok, 2).unwrap_err();
        assert!(e.contains("needs add-on API 3"), "{e}");
    }
    assert_eq!(novo_addons::CONTENT_KINDS.len(), 16);
}

// ---- enforcement in a scan ----------------------------------------------------------------

fn install(store: &Store, bytes: Vec<u8>) {
    store.install_bytes(&bytes, tick()).unwrap();
}

fn status(set: &AddonSet, id: &str) -> Status {
    set.get(id).unwrap().status.clone()
}

#[test]
fn a_required_add_on_that_is_missing_keeps_the_dependent_off_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    install(
        &s,
        addon(
            "site",
            "1.0.0",
            &deps_block(
                r#"{ id = "plc-kit", version = ">=0.2" }"#,
                r#"{ id = "crane-kit" }"#,
            ),
            &[],
        ),
    );
    let set = s.scan();
    match status(&set, "site") {
        Status::Incompatible(why) => assert!(why.contains("needs plc-kit >=0.2"), "{why}"),
        other => panic!("{other:?}"),
    }
    // too old
    install(&s, addon("plc-kit", "0.1.0", "", &[]));
    match status(&s.scan(), "site") {
        Status::Incompatible(why) => assert!(why.contains("version 0.1.0 is installed"), "{why}"),
        other => panic!("{other:?}"),
    }
    // update in range: the dependent runs, and the recommended one never mattered
    install(&s, addon("plc-kit", "0.2.0", "", &[]));
    let set = s.scan();
    assert_eq!(status(&set, "site"), Status::Enabled);
    let rep = deps::check(
        set.get("site").unwrap().manifest.as_ref().unwrap(),
        &set.entries,
    );
    assert!(rep.satisfied());
    assert_eq!(rep.missing_recommended().len(), 1);
    // switching the required one off switches the dependent off
    s.set_enabled("plc-kit", false).unwrap();
    match status(&s.scan(), "site") {
        Status::Incompatible(why) => assert!(why.contains("switched off"), "{why}"),
        other => panic!("{other:?}"),
    }
    // removing it: missing again
    s.remove("plc-kit").unwrap();
    assert!(
        matches!(status(&s.scan(), "site"), Status::Incompatible(w) if w.contains("not installed"))
    );
}

#[test]
fn a_chain_of_requirements_settles_and_a_cycle_does_not_loop() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    install(
        &s,
        addon("top", "1.0.0", &deps_block(r#"{ id = "middle" }"#, ""), &[]),
    );
    install(
        &s,
        addon(
            "middle",
            "1.0.0",
            &deps_block(r#"{ id = "base-kit" }"#, ""),
            &[],
        ),
    );
    let set = s.scan();
    assert!(matches!(status(&set, "top"), Status::Incompatible(_)));
    assert!(matches!(status(&set, "middle"), Status::Incompatible(_)));
    install(&s, addon("base-kit", "1.0.0", "", &[]));
    let set = s.scan();
    assert!(set.is_enabled("top") && set.is_enabled("middle"));
    // a cycle of two installed add-ons stays on
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    install(
        &s,
        addon(
            "aa-kit",
            "1.0.0",
            &deps_block(r#"{ id = "bb-kit" }"#, ""),
            &[],
        ),
    );
    install(
        &s,
        addon(
            "bb-kit",
            "1.0.0",
            &deps_block(r#"{ id = "aa-kit" }"#, ""),
            &[],
        ),
    );
    let set = s.scan();
    assert!(set.is_enabled("aa-kit") && set.is_enabled("bb-kit"));
}

// ---- capabilities ---------------------------------------------------------------------------

const CRANE: &str = "[module]\nid = \"crane.overhead\"\nversion = \"0.2.0\"\nname = \"Overhead crane\"\ndomain = \"crane\"\n[ports]\nwhatever = 1\n";
const PUMP: &str = "[module]\nid = \"pump.station\"\ndomain = \"pump-station\"\n";
const LIB: &str = "[library]\nid = \"fb.pump-duty\"\nversion = \"1.1\"\n";
const TEMPLATE: &str = "[template]\nid = \"site.mini\"\nname = \"Mini site\"\n";

fn kit_with_modules(id: &str, files: &[(&str, &str)]) -> Vec<u8> {
    let mut extra = String::new();
    for (path, _) in files {
        let kind = if path.ends_with(".module.toml") {
            "machine-module"
        } else if path.ends_with(".plc-library.toml") {
            "plc-library"
        } else {
            "site-template"
        };
        extra.push_str(&contribute(kind, path));
    }
    addon(id, "1.0.0", &extra, files)
}

#[test]
fn the_registry_lists_what_running_add_ons_offer() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    install(
        &s,
        kit_with_modules(
            "crane-kit",
            &[
                ("data/crane.module.toml", CRANE),
                ("data/pump.plc-library.toml", LIB),
            ],
        ),
    );
    install(
        &s,
        kit_with_modules(
            "pump-kit",
            &[
                ("data/pump.module.toml", PUMP),
                ("data/mini.site-template.toml", TEMPLATE),
            ],
        ),
    );
    let set = s.scan();
    let cap = Capabilities::load(&set);
    assert!(cap.problems.is_empty(), "{:?}", cap.problems);
    assert_eq!(cap.items.len(), 4);
    assert!(cap.has(CapabilityKind::MachineModule, "crane.overhead"));
    assert!(!cap.has(CapabilityKind::MachineModule, "fb.pump-duty"));
    assert!(cap.has(CapabilityKind::PlcLibrary, "fb.pump-duty"));
    assert!(cap.has_version(CapabilityKind::MachineModule, "crane.overhead", ">=0.2"));
    assert!(!cap.has_version(CapabilityKind::MachineModule, "crane.overhead", ">=0.3"));
    assert!(!cap.has_version(CapabilityKind::MachineModule, "crane.overhead", "garbage"));
    // a missing version is 1.0.0, a missing name is the id
    let p = cap
        .get(CapabilityKind::MachineModule, "pump.station")
        .unwrap();
    assert_eq!(p.version, Version::new(1, 0, 0));
    assert_eq!(p.name, "pump.station");
    assert_eq!(cap.modules_in("crane").len(), 1);
    assert_eq!(cap.addon_ids(), vec!["crane-kit", "pump-kit"]);
    // switched off: nothing offered
    s.set_enabled("crane-kit", false).unwrap();
    let cap = Capabilities::load(&s.scan());
    assert!(!cap.has(CapabilityKind::MachineModule, "crane.overhead"));
    assert!(cap.has(CapabilityKind::MachineModule, "pump.station"));
}

#[test]
fn bad_headers_and_repeated_ids_are_named_not_fatal() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    install(
        &s,
        kit_with_modules(
            "one-kit",
            &[
                ("data/a.module.toml", "[module]\nid = \"Bad Id\"\n"),
                ("data/b.module.toml", "[wrong]\nid = \"x\"\n"),
                ("data/c.module.toml", CRANE),
            ],
        ),
    );
    install(
        &s,
        kit_with_modules("two-kit", &[("data/d.module.toml", CRANE)]),
    );
    let cap = Capabilities::load(&s.scan());
    assert_eq!(cap.items.len(), 1);
    assert_eq!(cap.problems.len(), 3, "{:?}", cap.problems);
    assert!(cap.problems.iter().any(|p| p.contains("already offered")));
}

// ---- the catalogue's install plan -------------------------------------------------------------

fn row(id: &str, version: &str, extra: &str) -> String {
    format!(
        r#"{{"id":"{id}","name":"{id}","version":"{version}","api_version":3,"size":10,"sha256":"{}","url":"https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/{id}-{version}/{id}-{version}.kcaddon"{extra}}}"#,
        "a".repeat(64)
    )
}

fn catalogue(rows: &[String]) -> Catalogue {
    let text = format!(r#"{{"format":1,"addons":[{}]}}"#, rows.join(","));
    let c = Catalogue::parse(&text).unwrap();
    assert!(c.skipped.is_empty(), "{:?}", c.skipped);
    c
}

#[test]
fn install_selected_lists_requirements_first_and_each_once() {
    let c = catalogue(&[
        row(
            "factory-builder",
            "0.1.0",
            r#","requires":[{"id":"plc-kit","version":">=0.2"}],"recommends":[{"id":"crane-kit"},{"id":"pump-kit"}]"#,
        ),
        row("plc-kit", "0.2.1", r#","requires_addons":["base-kit"]"#),
        row("base-kit", "1.0.0", ""),
        row("crane-kit", "0.3.0", ""),
        row("pump-kit", "0.1.0", ""),
    ]);
    let app = Version::new(0, 1, 0);
    let none = BTreeMap::new();
    let plan = c.install_plan(&["factory-builder", "crane-kit"], app, &none);
    assert!(plan.blocked.is_empty());
    let ids: Vec<&str> = plan.steps.iter().map(|s| s.entry.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["base-kit", "plc-kit", "factory-builder", "crane-kit"]
    );
    assert_eq!(plan.steps[0].why, Why::RequiredBy("plc-kit".into()));
    assert_eq!(plan.steps[3].why, Why::Selected);
    // what is already running in range is skipped; too old is an update
    let mut running = BTreeMap::new();
    running.insert("base-kit".to_owned(), Version::new(1, 0, 0));
    running.insert("plc-kit".to_owned(), Version::new(0, 1, 0));
    let plan = c.install_plan(&["factory-builder"], app, &running);
    let ids: Vec<&str> = plan.steps.iter().map(|s| s.entry.id.as_str()).collect();
    assert_eq!(ids, vec!["plc-kit", "factory-builder"]);
    assert_eq!(plan.steps[0].update_from, Some(Version::new(0, 1, 0)));
    // companions the person may tick
    let rec: Vec<&str> = c
        .recommended_for("factory-builder", app, &running)
        .iter()
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(rec, vec!["crane-kit", "pump-kit"]);
    running.insert("crane-kit".to_owned(), Version::new(0, 3, 0));
    assert_eq!(c.recommended_for("factory-builder", app, &running).len(), 1);
}

#[test]
fn a_requirement_the_catalogue_cannot_meet_blocks_only_its_dependent() {
    let c = catalogue(&[
        row(
            "needy",
            "1.0.0",
            r#","requires":[{"id":"plc-kit","version":">=2"}]"#,
        ),
        row("plc-kit", "0.2.1", ""),
        row("fine", "1.0.0", ""),
        row("lost", "1.0.0", r#","requires":[{"id":"nowhere-kit"}]"#),
    ]);
    let plan = c.install_plan(
        &["needy", "fine", "lost"],
        Version::new(0, 1, 0),
        &BTreeMap::new(),
    );
    let ids: Vec<&str> = plan.steps.iter().map(|s| s.entry.id.as_str()).collect();
    assert_eq!(ids, vec!["fine"]);
    assert_eq!(plan.blocked.len(), 2, "{:?}", plan.blocked);
    assert!(plan.blocked[0].contains("needy needs plc-kit >=2"));
}

#[test]
fn a_catalogue_row_with_a_bad_companion_is_skipped_with_the_reason() {
    let text = format!(
        r#"{{"format":1,"addons":[{}]}}"#,
        row("odd-kit", "1.0.0", r#","requires":[{"id":"odd-kit"}]"#)
    );
    let c = Catalogue::parse(&text).unwrap();
    assert!(c.entries.is_empty());
    assert!(c.skipped[0].contains("not a valid other add-on id"));
}
