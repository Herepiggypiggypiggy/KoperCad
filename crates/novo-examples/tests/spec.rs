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
    assert_eq!(door.example.pages.len(), 5);
    assert_eq!(validate(&door), vec![]);
}

#[test]
fn the_pump_station_spec_parses_and_validates() {
    let pump = spec::embedded::pump_station();
    assert_eq!(pump.example.id, "pump-station");
    assert_eq!(pump.example.pages.len(), 6);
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

/// A wire can define the potential of its net by name (the output of a brake rectifier): the
/// build sets it, the net carries it, an unknown name is refused and an export names it again.
#[test]
fn a_wire_can_define_the_potential_of_its_net() {
    use novo_core::{Document, Netlist, Project};
    let mut door = spec::embedded::roller_door();
    let name = door.example.potentials[0].name.clone();
    let probe = door
        .wiring
        .wires
        .iter()
        .position(|w| w.cable.is_none())
        .unwrap();
    door.wiring.wires[probe].potential = Some("NO_SUCH".into());
    assert!(
        validate(&door)
            .iter()
            .any(|p| p.to_string().contains("unknown potential NO_SUCH"))
    );
    door.wiring.wires[probe].potential = Some(name.clone());
    assert_eq!(validate(&door), vec![]);

    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &door).unwrap();
    let project = doc.project();
    let defined: Vec<_> = project.wires().filter(|w| w.potential.is_some()).collect();
    assert_eq!(defined.len(), 1);
    let net = Netlist::build(project);
    let id = net.net_of_wire(defined[0]).unwrap();
    let pot = project.potentials().find(|p| p.name == name).unwrap().id;
    assert!(
        net.nets()
            .iter()
            .find(|n| n.id == id)
            .unwrap()
            .defined
            .contains(&pot)
    );

    let out = novo_examples::spec_export::export(project, "x");
    assert!(out.wiring.contains(&format!("potential = \"{name}\"")));
}

/// A symbol element can say which pins hand a potential on to each other (a box that stands for a
/// switch, the rows of a distribution block): the built instance carries the groups.
#[test]
fn a_symbol_element_can_name_pins_that_pass_a_potential() {
    use novo_core::{Document, Project};
    use novo_examples::spec::Element;
    let count = |spec: &spec::Spec| {
        let mut doc = Document::new(Project::new(""));
        novo_examples::build::build_spec(&mut doc, spec).unwrap();
        doc.project()
            .all::<novo_core::SymbolInstance>()
            .map(|s| s.pass_through.len())
            .sum::<usize>()
    };
    let mut door = spec::embedded::roller_door();
    let before = count(&door);
    let at = door
        .drawing
        .elements
        .iter()
        .position(
            |e| matches!(e, Element::Symbol { symbol, .. } if symbol.ends_with("motors/motor_3ph")),
        )
        .expect("the door has a motor");
    if let Element::Symbol { pass, .. } = &mut door.drawing.elements[at] {
        *pass = vec![vec!["U1".into(), "V1".into()]];
    }
    // A motor ends a potential, so the named group is the only one it gains.
    assert_eq!(count(&door), before + 1);
}

/// A converter output in `[continues]` can only be checked against the built drawing: a name
/// that no drawing gives is an error there, not a statement silently left out.
#[test]
fn a_continues_entry_for_an_output_that_does_not_exist_stops_the_build() {
    let mut s = skeleton_spec("x");
    s.example
        .continues
        .insert("-T9:L+".to_owned(), "L1".to_owned());
    assert_eq!(validate(&s), vec![]);
    let mut doc = novo_core::Document::default();
    let err = novo_examples::build::build_spec(&mut doc, &s).unwrap_err();
    assert!(
        err.to_string().contains("names no potential: -T9:L+"),
        "{err}"
    );
}
