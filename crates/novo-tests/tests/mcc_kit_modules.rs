//! The MCC kit's machine-module descriptors (`addons/mcc-kit/pack/data/modules/*.module.toml`): every one
//! loads and passes the site matcher's `self_test`, the generator it names exists, and the feeder ports
//! connect directly to the lineup's ports (and the lineup to a PLC cabinet's) with no converter in between.

use std::path::Path;

use novo_site::interface::{Domain, ModuleDescriptor};
use novo_site::matcher::{Verdict, connect, self_test};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(rel: &str) -> ModuleDescriptor {
    ModuleDescriptor::from_file(&root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn module(name: &str) -> ModuleDescriptor {
    load(&format!(
        "addons/mcc-kit/pack/data/modules/{name}.module.toml"
    ))
}

#[test]
fn every_module_passes_the_matcher_self_test() {
    let dir = root().join("addons/mcc-kit/pack/data/modules");
    let mut n = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".module.toml") {
            continue;
        }
        let d = ModuleDescriptor::from_file(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let findings = self_test(&d);
        assert!(findings.is_empty(), "{path:?}: {findings:?}");
        assert_eq!(d.module.kit, "mcc-kit");
        assert_eq!(d.module.domain, Domain::Mcc);
        n += 1;
    }
    assert_eq!(n, 4);
}

#[test]
fn the_lineup_names_the_generator_of_the_kit_wizard() {
    let d = module("mcc-lineup");
    let g = d.module.generator.as_deref().unwrap();
    let template = std::fs::read_to_string(
        root().join("addons/mcc-kit/pack/data/wizards/configure-mcc-lineup.wizard.toml"),
    )
    .unwrap();
    assert!(template.contains(g), "{g} is not what the kit wizard runs");
}

fn direct(a: &ModuleDescriptor, ap: &str, b: &ModuleDescriptor, bp: &str) {
    let pa = a.port(ap).unwrap_or_else(|| panic!("no port {ap}"));
    let pb = b.port(bp).unwrap_or_else(|| panic!("no port {bp}"));
    let r = connect(pa, pb);
    assert_eq!(r.verdict, Verdict::Direct, "{ap} -> {bp}: {:?}", r.findings);
}

#[test]
fn each_lineup_feeder_port_feeds_its_feeder_module_directly() {
    let lineup = module("mcc-lineup");
    direct(&lineup, "feeder_dol", &module("mcc-feeder-dol"), "supply");
    direct(
        &lineup,
        "feeder_star_delta",
        &module("mcc-feeder-star-delta"),
        "supply",
    );
    direct(
        &lineup,
        "feeder_drive",
        &module("mcc-feeder-drive"),
        "supply",
    );
}

#[test]
fn a_drive_feeder_does_not_fit_a_direct_on_line_port() {
    let lineup = module("mcc-lineup");
    let r = connect(
        lineup.port("feeder_drive").unwrap(),
        module("mcc-feeder-dol").port("supply").unwrap(),
    );
    assert_ne!(r.verdict, Verdict::Direct, "{:?}", r.findings);
}

#[test]
fn the_lineup_meets_a_plc_cabinet_without_converters() {
    let lineup = module("mcc-lineup");
    let plc = load("crates/novo-site/tests/data/plc-cabinet.module.toml");
    direct(&plc, "net", &lineup, "net");
    direct(&plc, "do_run", &lineup, "run_cmd");
    direct(&lineup, "fault", &plc, "di_fault");
    direct(&plc, "estop_out", &lineup, "estop");
}
