//! Site-wide reports: the cable schedule and the load balance.
//!
//! Both read the site, the drawn plan and the ratings in the module descriptors, and change
//! nothing. Every figure is a planning value and says what it assumes.

pub mod autowire;
pub mod cables;
pub mod causes;
pub mod commissioning;
pub mod compare;
pub mod cost;
pub mod dossier;
pub mod energy;
pub mod faults;
pub mod io;
pub mod load;
pub mod sld;
pub mod throughput;

use std::collections::BTreeMap;

use crate::interface::{Direction, ModuleDescriptor, Port, PortSpec, PowerSpec};
use crate::model::{Instance, InstanceId, LinkKind, Site};

/// The descriptors the reports read ratings from, keyed by module id. A machine whose module is
/// not in here is listed as unrated, never guessed.
pub type Ratings = BTreeMap<String, ModuleDescriptor>;

/// A rating map from a list of descriptors.
pub fn ratings_of(list: impl IntoIterator<Item = ModuleDescriptor>) -> Ratings {
    list.into_iter()
        .map(|d| (d.id().as_str().to_string(), d))
        .collect()
}

pub(crate) fn port_of<'a>(ratings: &'a Ratings, inst: &Instance, port: &str) -> Option<&'a Port> {
    ratings
        .get(&inst.snapshot.module_id)?
        .ports
        .iter()
        .find(|p| p.id.as_str() == port)
}

pub(crate) fn power_of<'a>(
    ratings: &'a Ratings,
    inst: &Instance,
    port: &str,
) -> Option<&'a PowerSpec> {
    match &port_of(ratings, inst, port)?.spec {
        PortSpec::Power(p) => Some(p),
        _ => None,
    }
}

/// The power ports of an instance in one direction, with their ratings.
pub(crate) fn power_ports<'a>(
    ratings: &'a Ratings,
    inst: &Instance,
    direction: Direction,
) -> Vec<(&'a Port, &'a PowerSpec)> {
    let Some(d) = ratings.get(&inst.snapshot.module_id) else {
        return Vec::new();
    };
    d.ports
        .iter()
        .filter(|p| p.direction == direction)
        .filter_map(|p| match &p.spec {
            PortSpec::Power(s) => Some((p, s)),
            _ => None,
        })
        .collect()
}

/// The machines a power output port feeds.
pub(crate) fn fed_from<'a>(
    site: &'a Site,
    from: InstanceId,
    port: &'a str,
) -> impl Iterator<Item = (InstanceId, &'a str)> {
    site.links
        .values()
        .filter(move |l| {
            l.kind == LinkKind::Power && l.from.instance == from && l.from.port == port
        })
        .map(|l| (l.to.instance, l.to.port.as_str()))
}

/// The tag of an instance as written on drawings (`=PLANT+AREA-P1`).
pub(crate) fn tag(site: &Site, id: InstanceId) -> String {
    let Some(i) = site.instances.get(&id) else {
        return "?".into();
    };
    let area = i
        .area
        .and_then(|a| site.areas.get(&a))
        .map(|a| format!("+{}", a.code))
        .unwrap_or_default();
    format!("{area}-{}", i.tag_prefix.trim_start_matches('-'))
}

/// A CSV field, quoted when it needs to be.
pub(crate) fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
pub(crate) mod testing;
