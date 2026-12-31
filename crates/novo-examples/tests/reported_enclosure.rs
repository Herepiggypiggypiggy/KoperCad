//! The enclosure a build reports (the command line line, the configurator's fit text) is the one it
//! saved in the project (PW-B-160).

use novo_core::{Document, Project};
use novo_layout::sizing::starter_sizes;

#[test]
fn a_build_reports_the_enclosure_it_saved() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/process-pumping/pack/data/examples/booster-set");
    let spec = novo_examples::spec::Spec::load(&folder).expect("the booster set loads");
    let mut doc = Document::new(Project::new(""));
    let built = novo_examples::build::build_spec(&mut doc, &spec).expect("it builds");
    let project = doc.project();
    let saved = project
        .structures()
        .find_map(|s| novo_layout::model::load(project, s.id).and_then(|l| l.enclosure))
        .expect("the build made an enclosure");
    let named = starter_sizes()
        .into_iter()
        .find(|s| s.name == built.enclosure)
        .expect("a standard size");
    // The project keeps the inside of the box, the size list the outside.
    assert_eq!(
        (saved.width, saved.height),
        (
            named.width - 2.0 * named.wall,
            named.height - 2.0 * named.wall
        ),
        "reported {}",
        built.enclosure
    );
}
