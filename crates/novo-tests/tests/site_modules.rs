//! Machine modules shipped by the kits (Factory builder, lanes D5 PLC and bus nodes, D7 radio): every
//! `*.module.toml` under `addons/*/pack/data` loads, validates without errors, passes the matcher self-test, has a
//! header the add-on capability registry reads, and meets its neighbours the way the data sheets say.

use novo_addons::capabilities::{CapabilityKind, read_header};
use novo_site::interface::{ModuleDescriptor, Severity};
use novo_site::matcher::{Code, Verdict, connect_ports, self_test};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn module_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".module.toml"))
            {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    let addons = root().join("addons");
    for kit in std::fs::read_dir(addons).unwrap().flatten() {
        walk(&kit.path().join("pack/data"), &mut out);
    }
    out.sort();
    out
}

fn load(id: &str) -> ModuleDescriptor {
    for f in module_files() {
        let text = std::fs::read_to_string(&f).unwrap();
        let d = ModuleDescriptor::from_toml(&text).unwrap();
        if d.id().as_str() == id {
            return d;
        }
    }
    panic!("no module {id}");
}

#[test]
fn every_kit_module_loads_validates_and_passes_the_self_test() {
    let files = module_files();
    assert!(files.len() >= 4, "{files:?}");
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let d =
            ModuleDescriptor::from_toml(&text).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for i in d.validate() {
            // Only the missing stand-in is allowed: stand-ins arrive with the simulation lane.
            if i.path == "sim" {
                continue;
            }
            assert!(i.severity != Severity::Error, "{}: {i}", f.display());
            assert!(
                !i.path.ends_with(".source") && !i.path.ends_with(".behaviour"),
                "{}: {i}",
                f.display()
            );
        }
        assert_eq!(self_test(&d), vec![], "{}", f.display());
        let (id, _, _, domain) = read_header(CapabilityKind::MachineModule, &text)
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(id, d.id().as_str());
        assert!(!domain.is_empty(), "{}", f.display());
    }
}

#[test]
fn exact_ports_name_their_data_sheet() {
    for f in module_files() {
        let d = ModuleDescriptor::from_toml(&std::fs::read_to_string(&f).unwrap()).unwrap();
        // Other kits state their own sources; this lane checks its own two kits.
        if !matches!(d.module.kit.as_str(), "plc-kit" | "controllers") {
            continue;
        }
        for p in &d.ports {
            if p.basis == novo_site::interface::Basis::Exact {
                let s = p.source.as_deref().unwrap_or("");
                assert!(s.contains("data sheet"), "{} port {}", d.id(), p.id);
            }
        }
    }
}

#[test]
fn controller_meets_remote_io_and_switch_on_profinet() {
    let cpu = load("plc.siemens-s7-1511-1-pn");
    let io = load("bus.siemens-et200sp-im155-6-pn-st");
    let sw = load("bus.siemens-scalance-xc208");
    for other in [&io, &sw] {
        let p = connect_ports(&cpu, "net", other, "net").unwrap();
        assert_eq!(p.verdict, Verdict::Direct, "{:?}", p.findings);
    }
    // A switch chains to a remote I/O head on Profinet.
    let p = connect_ports(&sw, "net", &io, "net").unwrap();
    assert_ne!(p.verdict, Verdict::Mismatch, "{:?}", p.findings);
}

#[test]
fn the_24_v_supplies_of_the_siemens_modules_fit_one_psu() {
    // Sum of rated currents the three modules draw from one 24 V DC feeder: 0.7 + 0.45 + 0.175 A.
    let total: f64 = [
        "plc.siemens-s7-1511-1-pn",
        "bus.siemens-et200sp-im155-6-pn-st",
        "bus.siemens-scalance-xc208",
    ]
    .iter()
    .map(|id| match &load(id).port("supply").unwrap().spec {
        novo_site::interface::PortSpec::Power(s) => s.rated_current_a,
        _ => panic!(),
    })
    .sum();
    assert!((total - 1.325).abs() < 1e-9);
}

#[test]
fn the_generic_radio_claims_no_safety_rating() {
    let radio = load("radio.generic-3x2");
    // A site that needs a category 3 dual-channel E-stop must refuse the unrated stand-in.
    let mut need = radio.port("estop").unwrap().clone();
    need.direction = novo_site::interface::Direction::In;
    if let novo_site::interface::PortSpec::Safety(s) = &mut need.spec {
        s.category = 3;
        s.channels = 2;
    }
    let p = novo_site::matcher::connect(radio.port("estop").unwrap(), &need);
    assert_eq!(p.verdict, Verdict::Mismatch, "{:?}", p.findings);
    assert!(p.has(Code::SafetyCategory));
}
