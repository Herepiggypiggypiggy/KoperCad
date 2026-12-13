//! Every rail of every shipped example holds its devices plus the 10 mm end allowance at both
//! ends (a row filled to the plate edge used to leave the rail shorter; found by the crane kit).

use novo_core::{DeviceTag, Document};

#[test]
fn no_example_rail_is_shorter_than_its_devices_plus_the_end_allowance() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for spec in novo_examples::all_examples(&repo) {
        let Some(cab) = spec.cabinet else { continue };
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let tag = DeviceTag::parse(cab).unwrap();
        for s in doc.project().structures().filter(|s| s.enclosure) {
            let layout = novo_layout::model::load(doc.project(), s.id).unwrap();
            let tight = novo_layout::stock::tight_rails(&layout.rails, &layout.placements);
            assert!(
                tight.is_empty(),
                "{} {}: rails {tight:?} are shorter than their devices plus 10 mm (cabinet {tag:?})",
                spec.id,
                s.tag
            );
        }
    }
}


