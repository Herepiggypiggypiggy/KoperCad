//! Every shipped example has a cabinet sized to what is in it: no device over a duct or another
//! device, rails no longer than their devices need, and a plate that is neither mostly empty nor
//! packed. The sizes come from `novo_layout::fit` (smallest stock enclosure whose plate takes the
//! devices with 20 percent for ducts and 20 percent spare; a planning rule, not a standard).

use novo_core::Document;
use novo_layout::fit::report;

type Build = fn(&mut Document) -> novo_core::Result<novo_core::ChangeSet>;

/// Devices alone take at least this share of the usable plate.
const MIN_DEVICE_FILL: f64 = 0.10;
/// Devices and ducts together take at least this share (the rest is the spare room and gaps).
const MIN_OCCUPIED: f64 = 0.25;
/// Devices and ducts take at most this share, or there is no spare room left.
const MAX_OCCUPIED: f64 = 0.75;

fn builders() -> Vec<(&'static str, Build)> {
    // The starter and every gallery example, so a new example is held to it from the day it is added.
    let mut all: Vec<(&'static str, Build)> = vec![("motor starter", crate::app::example::build_example)];
    all.extend(
        crate::app::example::gallery::GALLERY
            .iter()
            .map(|e| (e.name, e.build as Build)),
    );
    all
}

#[test]
fn every_example_cabinet_fits_its_contents() {
    let mut bad = Vec::new();
    for (name, build) in builders() {
        let mut doc = Document::default();
        build(&mut doc).unwrap();
        let p = doc.project();
        let cabs: Vec<_> = p.structures().filter(|s| s.plate.is_some()).collect();
        assert!(!cabs.is_empty(), "{name} has a cabinet");
        for s in cabs {
            let r = report(p, s.id).unwrap();
            let line = format!(
                "{name} {}: {} devices, device fill {:.1}%, occupied {:.1}%, defects {} (collisions {}, outside {}, duct overlaps {}), overlong rails {}",
                s.tag,
                r.devices,
                100.0 * r.device_fill,
                100.0 * r.occupied,
                r.defects(),
                r.collisions,
                r.outside,
                r.duct_overlaps,
                r.overlong_rails
            );
            eprintln!("{line}; plate {:?}", novo_layout::model::load(p, s.id).unwrap().plate);
            if r.defects() > 0
                || r.overlong_rails > 0
                || r.device_fill < MIN_DEVICE_FILL
                || !(MIN_OCCUPIED..=MAX_OCCUPIED).contains(&r.occupied)
            {
                bad.push(line);
            }
        }
    }
    assert!(
        bad.is_empty(),
        "cabinets that do not fit:\n{}",
        bad.join("\n")
    );
}
