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
const MIN_OCCUPIED: f64 = 0.20;
/// Devices and ducts take at most this share, or there is no spare room left.
const MAX_OCCUPIED: f64 = 0.75;

fn builders() -> Vec<(&'static str, Build)> {
    // The starter and every gallery example, so a new example is held to it from the day it is added.
    let mut all: Vec<(&'static str, Build)> = vec![
        ("motor starter", crate::app::example::build_example),
        ("emc", crate::app::emc::demo::build_emc_example),
    ];
    all.extend(
        crate::app::example::gallery::GALLERY
            .iter()
            .map(|e| (e.name, e.build as Build)),
    );
    all
}

#[test]
fn every_example_cabinet_fits_its_contents() {
    let bad = std::sync::Mutex::new(Vec::new());
    crate::app::test_support::for_each_side_by_side(&builders(), |&(name, build)| {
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
            eprintln!(
                "{line}; plate {:?}",
                novo_layout::model::load(p, s.id).unwrap().plate
            );
            // The one-sheet live demo has seven small devices on the smallest stock enclosure, so
            // low fill is allowed for it (the example gate reports it as a warning). It is still held
            // to everything else: no defects, no overlong rails and never oversize (MAX_OCCUPIED).
            let small_on_purpose = name == crate::app::example::live_demo::LIVE_DEMO_EXAMPLE_NAME
                || name == crate::app::example::estop_machine::ESTOP_MACHINE_EXAMPLE_NAME;
            let too_empty =
                !small_on_purpose && (r.device_fill < MIN_DEVICE_FILL || r.occupied < MIN_OCCUPIED);
            if r.defects() > 0 || r.overlong_rails > 0 || too_empty || r.occupied > MAX_OCCUPIED {
                bad.lock().unwrap().push(line);
            }
        }
    });
    let mut bad = bad.into_inner().unwrap();
    bad.sort();
    assert!(
        bad.is_empty(),
        "cabinets that do not fit:\n{}",
        bad.join("\n")
    );
}

/// Builds an example of the crane kit (`addons/crane-kit/pack/data/examples/<id>/`), which is where
/// the crane examples live now: the program itself no longer carries them.
pub(super) fn kit_example(id: &str, doc: &mut Document) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::external_registry(&root)
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("the crane kit has no example {id}"));
    (spec.build)(doc).unwrap_or_else(|e| panic!("{id}: {e}"));
}

/// A hot example gets cooling in a stock box instead of a stretched one: with the phone monitor
/// and the safety relay the crane needs the 600 x 1800 stock floor box for its rows, and the
/// closed box still leaves a device over its limit, so it carries a pair of openings (grilles or
/// fans, as the heat sweep finds), and with them every device keeps the margin.
#[test]
fn the_crane_cabinet_is_cooled_by_a_fan_not_by_a_tall_box() {
    let mut doc = Document::default();
    kit_example("crane-cabinet", &mut doc);
    let p = doc.project();
    let cab = p.structures().find(|s| s.plate.is_some()).unwrap().id;
    let plate = novo_layout::model::load(p, cab).unwrap().plate;
    assert!(
        plate.width <= 800.0 && plate.height <= 1800.0,
        "a stock floor box, not {plate:?}"
    );
    let scenario = crate::app::example::heat_scenario(p, cab).unwrap();
    assert!(!scenario.fans.is_empty(), "the crane has a fan");
    let margin = crate::app::example::worst_margin(&scenario).unwrap();
    assert!(margin >= 2.0, "margin {margin:.1} K");
    let mut closed = scenario.clone();
    closed.fans.clear();
    closed.vents.clear();
    assert!(crate::app::example::worst_margin(&closed).unwrap() < 2.0);
}
