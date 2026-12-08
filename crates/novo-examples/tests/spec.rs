//! The spec format: the shipped door spec parses and validates, mistakes are named, and the
//! skeleton `example new` writes is itself a valid spec.

use novo_examples::spec::{self, Spec, SpecSources};
use novo_examples::spec_validate::validate;

fn skeleton_spec(id: &str) -> Spec {
    let files = spec::skeleton(id);
    let get = |name: &str| {
        files
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| t.clone())
            .unwrap()
    };
    Spec::parse(&SpecSources {
        example: &get("example.toml"),
        devices: &get("devices.toml"),
        drawing: &get("drawing.toml"),
        wiring: &get("wiring.toml"),
        cabinet: &get("cabinet.toml"),
    })
    .unwrap()
}

#[test]
fn the_door_spec_parses_and_validates() {
    let door = spec::embedded::roller_door();
    assert_eq!(door.example.id, "roller-door");
    assert_eq!(door.example.pages.len(), 4);
    assert_eq!(validate(&door), vec![]);
}

#[test]
fn the_pump_station_spec_parses_and_validates() {
    let pump = spec::embedded::pump_station();
    assert_eq!(pump.example.id, "pump-station");
    assert_eq!(pump.example.pages.len(), 5);
    assert_eq!(validate(&pump), vec![]);
    // The float switch gates the run relays through an interruption point, not a second source.
    assert!(
        pump.drawing
            .rungs
            .iter()
            .any(|r| r.from_interruption && r.from == "LVL")
    );
}

#[test]
fn the_skeleton_is_a_valid_spec() {
    let s = skeleton_spec("my line");
    assert_eq!(s.example.plant, "=MYL");
    assert_eq!(validate(&s), vec![]);
}

#[test]
fn unknown_keys_and_other_schemas_are_refused() {
    let files = spec::skeleton("x");
    let example = &files[0].1;
    fn src(example: &str) -> SpecSources<'_> {
        SpecSources {
            example,
            devices: "",
            drawing: "",
            wiring: "",
            cabinet: "",
        }
    }
    let err = Spec::parse(&src(&format!("{example}\nsurprise = 1\n"))).unwrap_err();
    assert_eq!(err.file, "example.toml");
    let err = Spec::parse(&src(&example.replace("schema = 1", "schema = 9"))).unwrap_err();
    assert!(err.message.contains("schema 9"), "{err}");
}

#[test]
fn mistakes_are_named_with_their_file() {
    let mut s = spec::embedded::roller_door();
    s.devices.devices[0].article = Some("NOPE".into());
    s.wiring.wires[0].from = "ghost:1".into();
    s.devices.articles[0].generic = false;
    let problems: Vec<String> = validate(&s).iter().map(ToString::to_string).collect();
    assert!(
        problems
            .iter()
            .any(|p| p.contains("devices.toml") && p.contains("NOPE"))
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("wiring.toml") && p.contains("ghost"))
    );
    assert!(problems.iter().any(|p| p.contains("generic = true")));
}

#[test]
fn a_cable_needs_one_wire_per_core() {
    let mut s = spec::embedded::roller_door();
    s.wiring.cables[0].cores.pop();
    let problems = validate(&s);
    assert!(
        problems.iter().any(|p| p.message.contains("cores")),
        "{problems:?}"
    );
}
