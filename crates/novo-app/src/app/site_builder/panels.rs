//! Interface panels for the bought-in machines of the site (the packaging line's filler,
//! labeller, case packer and palletiser): their descriptor names a generator that only plans, so
//! Generate draws the panel that feeds, stops and talks to each of them.

use std::collections::BTreeMap;

use novo_core::Document;
use novo_examples::lineup::{MachinePanel, MachineSignal, MachineSupply};
use novo_site::interface::{Direction, PortSpec, SafetyFunction};
use novo_site::model::{Instance, InstanceId, Site};
use novo_site::report::Ratings;

use super::feeders;

/// The generator a kit names for a machine that is drawn as an interface panel.
pub(super) const GENERATOR: &str = "generate.packaging_cell";

pub(super) fn draws_panel(generator: &str) -> bool {
    generator == GENERATOR
}

/// The panel of `inst`, when its descriptor has a mains inlet.
fn panel(site: &Site, ratings: &Ratings, inst: &Instance) -> Option<MachinePanel> {
    let d = ratings.get(&inst.snapshot.module_id)?;
    let supply = d.ports.iter().find_map(|p| match &p.spec {
        PortSpec::Power(s) if p.direction == Direction::In && s.voltage_v >= 100.0 => Some(s),
        _ => None,
    })?;
    let signals = d
        .ports
        .iter()
        .filter(|p| matches!(p.spec, PortSpec::Signal(_) | PortSpec::Interlock(_)))
        .filter(|p| p.direction != Direction::Both)
        .map(|p| MachineSignal {
            name: p.name.clone(),
            from_machine: p.direction == Direction::Out,
        })
        .collect();
    let has = |function: SafetyFunction| {
        d.ports
            .iter()
            .any(|p| matches!(&p.spec, PortSpec::Safety(s) if s.function == function))
    };
    Some(MachinePanel {
        id: "machine-panel".to_owned(),
        name: inst.name.clone(),
        key: inst
            .tag_prefix
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect(),
        plant: "=M".to_owned(),
        short_circuit_ka: site.supply.short_circuit_ka.value,
        supply: MachineSupply {
            voltage_v: supply.voltage_v,
            phases: supply.phases,
            current_a: supply.rated_current_a,
            cable_m: feeders::run_length(None, inst),
        },
        signals,
        emergency_stop: has(SafetyFunction::EStop),
        light_curtain: has(SafetyFunction::LightCurtain),
    })
}

/// The panel of every machine of the site that is drawn as one.
pub(super) fn plan(site: &Site, ratings: &Ratings) -> BTreeMap<InstanceId, MachinePanel> {
    site.instances
        .values()
        .filter(|i| i.wizard.get("generator").is_some_and(|g| draws_panel(g)))
        .filter_map(|i| Some((i.id, panel(site, ratings, i)?)))
        .collect()
}

/// What makes the drawings different, for the ownership mark.
pub(super) fn hash_text(p: &MachinePanel) -> String {
    format!("{p:?}")
}

pub(super) fn build(p: &MachinePanel) -> Result<Document, String> {
    let spec = p.build_spec().map_err(|e| e.to_string())?;
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).map_err(|e| e.to_string())?;
    Ok(doc)
}
