//! The stand-in site as a site data model (lane S3): instances with stub snapshots and the links
//! that both ends can carry. Machines the descriptors do not describe (the outside world `OP`) and
//! links between unmapped signals are left out: they are inputs of a test or scenario, not wiring.

use super::catalog::core_descriptor;
use super::spec::{BuildError, SiteSpec};
use crate::interface::{Direction, ModuleDescriptor, PortKind as DKind};
use crate::model::{
    DescriptorSnapshot, NewInstance, Placement, PortKind, PortRef, PortSnapshot, Site, SiteError,
};
use std::collections::BTreeMap;

fn kind_of(k: DKind, d: Direction) -> Option<PortKind> {
    let out = d == Direction::Out;
    Some(match k {
        DKind::Power if out => PortKind::PowerOut,
        DKind::Power => PortKind::PowerIn,
        DKind::Signal if out => PortKind::SignalOut,
        DKind::Signal => PortKind::SignalIn,
        DKind::Interlock => PortKind::Interlock,
        DKind::Safety => PortKind::Safety,
        DKind::Bus => PortKind::Bus,
        DKind::Fluid | DKind::Air | DKind::Product if out => PortKind::ProcessOut,
        DKind::Fluid | DKind::Air | DKind::Product => PortKind::ProcessIn,
        DKind::LiftZone | DKind::Heat => return None,
    })
}

/// The snapshot a site keeps of a descriptor. `stub` is true for core stand-ins.
pub fn snapshot_of(d: &ModuleDescriptor) -> DescriptorSnapshot {
    let (w, h) = d
        .physical
        .as_ref()
        .map_or((600.0, 400.0), |p| (p.footprint_mm[0], p.footprint_mm[1]));
    let height = d.physical.as_ref().map_or(1000.0, |p| p.height_mm);
    DescriptorSnapshot {
        module_id: d.id().to_string(),
        kit_id: d.module.kit.clone(),
        kit_version: d.module.kit_version.clone(),
        schema: d.schema,
        width_mm: w,
        depth_mm: h,
        height_mm: height,
        ports: d
            .ports
            .iter()
            .filter_map(|p| {
                kind_of(p.kind(), p.direction).map(|k| {
                    let mut s = PortSnapshot::new(p.id.as_str(), k);
                    s.label = p.name.clone();
                    s
                })
            })
            .collect(),
        stub: true,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SiteModelError {
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error(transparent)]
    Site(#[from] SiteError),
}

impl SiteSpec {
    /// Puts the instances on a row (3 m apart) and adds every link whose two ends are ports of
    /// described machines. Returns the site and the number of links left out.
    pub fn to_site(&self) -> Result<(Site, usize), SiteModelError> {
        let mut site = Site::new(&self.name);
        let mut ids = BTreeMap::new();
        for (i, inst) in self.instances.iter().enumerate() {
            let d = core_descriptor(&inst.module).ok_or_else(|| BuildError::UnknownModule {
                instance: inst.name.clone(),
                module: inst.module.clone(),
            })?;
            let id = site.add_instance(NewInstance {
                name: inst.name.clone(),
                tag_prefix: inst.name.clone(),
                area: None,
                placement: Placement::at(i as f64 * 3000.0, 0.0),
                wizard: BTreeMap::new(),
                snapshot: snapshot_of(&d),
            })?;
            ids.insert(inst.name.clone(), id);
        }
        let mut skipped = 0;
        for l in &self.links {
            let ends = (l.from.split_once('.'), l.to.split_once('.'));
            let (Some((fi, fp)), Some((ti, tp))) = ends else {
                skipped += 1;
                continue;
            };
            let (Some(&a), Some(&b)) = (ids.get(fi), ids.get(ti)) else {
                skipped += 1;
                continue;
            };
            if site.instance(a)?.snapshot.port(fp).is_none()
                || site.instance(b)?.snapshot.port(tp).is_none()
            {
                skipped += 1;
                continue;
            }
            site.add_link(PortRef::new(a, fp), PortRef::new(b, tp))?;
        }
        Ok((site, skipped))
    }
}

#[cfg(test)]
mod tests {
    use crate::standin::mini::mini_site_spec;

    #[test]
    fn the_mini_site_becomes_a_site_of_stub_machines() {
        let spec = mini_site_spec();
        let (site, skipped) = spec.to_site().expect("converts");
        assert_eq!(site.instances.len(), 5);
        assert!(site.instances.values().all(|i| i.snapshot.stub));
        assert!(site.instances.values().all(|i| i.snapshot.kit_id == "core"));
        // ES.status->PLC.di1, TANK.level->PLC.ai0, TANK.level_lo->PLC.di0, PLC.do0->PUMP.run_cmd,
        // PLC.do1->BELT.run_cmd, PUMP.discharge->TANK.inlet
        assert_eq!(
            site.links.len(),
            6,
            "{:?}",
            site.links
                .values()
                .map(|l| (&l.from, &l.to))
                .collect::<Vec<_>>()
        );
        // OP.* links (operator and outside world) and the unmapped trip/reset/draw/offer ports.
        assert_eq!(skipped, spec.links.len() - 6);
    }
}
