//! A small site of core stand-ins for the report tests.

use super::{Ratings, ratings_of};
use crate::model::{InstanceId, PortRef, Site};
use crate::standin::{catalog::core_descriptors, site_model::snapshot_of};

pub(crate) fn ratings() -> Ratings {
    ratings_of(core_descriptors())
}

pub(crate) fn add(site: &mut Site, module: &str, name: &str, x: f64) -> InstanceId {
    let d = core_descriptors()
        .into_iter()
        .find(|d| d.id().as_str() == module)
        .expect("core module");
    site.add_instance(crate::model::NewInstance {
        name: name.into(),
        tag_prefix: format!("-{}", name.replace(' ', "")),
        area: None,
        placement: crate::model::Placement::at(x, 1000.0),
        wizard: Default::default(),
        snapshot: snapshot_of(&d),
    })
    .expect("instance")
}

pub(crate) fn connect(site: &mut Site, a: InstanceId, ap: &str, b: InstanceId, bp: &str) {
    site.add_link(PortRef::new(a, ap), PortRef::new(b, bp))
        .map(|_| ())
        .expect("link");
}
