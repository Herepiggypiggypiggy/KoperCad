//! Shared checks for the machine modules of a kit (D2 Process and pumping, D3 Conveyor and packaging):
//! every descriptor loads without a finding, passes the matcher self-test, is readable by the add-on host's
//! capability registry and says honestly what is an estimate.
#![allow(dead_code)]

use novo_addons::capabilities::{CapabilityKind, read_header};
use novo_site::interface::*;
use novo_site::matcher::*;
use std::collections::HashSet;
use std::path::PathBuf;

pub fn kit_dir(kit: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons")
        .join(kit)
        .join("pack/data/modules")
}

pub fn raw_files(kit: &str) -> Vec<(PathBuf, String)> {
    let mut v: Vec<_> = std::fs::read_dir(kit_dir(kit))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".module.toml"))
        .map(|p| {
            let t = std::fs::read_to_string(&p).unwrap();
            (p, t)
        })
        .collect();
    v.sort();
    v
}

pub fn modules(kit: &str) -> Vec<ModuleDescriptor> {
    ModuleDescriptor::load_dir(&kit_dir(kit))
        .unwrap()
        .into_iter()
        .map(|(p, r)| r.unwrap_or_else(|e| panic!("{}: {e}", p.display())))
        .collect()
}

pub fn module(kit: &str, id: &str) -> ModuleDescriptor {
    modules(kit)
        .into_iter()
        .find(|d| d.id().as_str() == id)
        .unwrap_or_else(|| panic!("no module {id} in {kit}"))
}

pub fn link(kit: &str, a: &str, pa: &str, b: &str, pb: &str) -> Proposal {
    connect_ports(&module(kit, a), pa, &module(kit, b), pb).unwrap()
}

/// All checks that hold for every kit; `count` is the number of module files the kit ships today.
pub fn check_kit(kit: &str, count: usize, domains: &[Domain]) {
    let files = raw_files(kit);
    assert_eq!(files.len(), count, "{kit}");
    let mut ids = HashSet::new();
    let mut tags = HashSet::new();
    for (path, text) in &files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let d = ModuleDescriptor::from_toml(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let issues = d.validate();
        assert!(issues.is_empty(), "{}: {issues:?}", d.id());
        let findings = self_test(&d);
        assert!(findings.is_empty(), "{}: {findings:?}", d.id());
        // file name, kit, uniqueness
        assert_eq!(name, format!("{}.module.toml", d.id()));
        assert_eq!(d.module.kit, kit, "{name}");
        assert!(
            domains.contains(&d.module.domain),
            "{name}: {:?}",
            d.module.domain
        );
        assert!(ids.insert(d.id().to_string()), "duplicate id {}", d.id());
        assert!(!d.docs.tag_prefix.is_empty(), "{name}");
        assert!(
            tags.insert(d.docs.tag_prefix.clone()),
            "tag {}",
            d.docs.tag_prefix
        );
        // the capability registry of the add-on host reads the same identity
        let (id, version, hname, domain) = read_header(CapabilityKind::MachineModule, text)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(id, d.id().as_str());
        assert_eq!(version.to_string(), d.module.kit_version);
        assert_eq!(hname, d.module.name);
        assert!(!domain.is_empty());
        // No number of these modules has been read from a maker data sheet, so none may claim to be exact:
        // only the yes-or-no signals and the interlocks (which carry no rating) are "exact", and every
        // estimate says where its number comes from.
        for p in &d.ports {
            let rated = !matches!(p.kind(), PortKind::Signal | PortKind::Interlock)
                || matches!(&p.spec, PortSpec::Signal(s) if s.form == SignalForm::Analog);
            if rated {
                assert_eq!(p.basis, Basis::Estimate, "{}.{}", d.id(), p.id);
            }
            if p.basis == Basis::Estimate {
                let s = p.source.as_deref().unwrap_or_default();
                assert!(s.len() > 20, "{}.{}: source note too short", d.id(), p.id);
            }
        }
        // physical data
        let ph = d
            .physical
            .as_ref()
            .unwrap_or_else(|| panic!("{} has no physical", d.id()));
        assert!(ph.scene.is_some(), "{}", d.id());
        for a in &ph.attach {
            let Some(port) = &a.port else { continue };
            let kind = d.port(port.as_str()).unwrap().kind();
            let fits = match a.kind {
                AttachKind::PipeFlange => matches!(kind, PortKind::Fluid | PortKind::Air),
                AttachKind::TransferEdge => kind == PortKind::Product,
                AttachKind::CableEntry => kind == PortKind::Power,
                _ => true,
            };
            assert!(fits, "{}.{}: {:?} on a {kind:?} port", d.id(), a.id, a.kind);
        }
        for p in d.ports.iter().filter(|p| {
            matches!(
                p.kind(),
                PortKind::Fluid | PortKind::Air | PortKind::Product
            )
        }) {
            assert!(
                ph.attach.iter().any(|a| a.port.as_ref() == Some(&p.id)),
                "{}.{} has no attach point",
                d.id(),
                p.id
            );
        }
    }
}
