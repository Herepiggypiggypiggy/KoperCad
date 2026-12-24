//! The I/O wizard with a maker family: the kit's real family profiles and parts rows, built into
//! a project.

use std::path::Path;

use novo_core::{Document, Project, Value};
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind, StationFamily};
use novo_parts::{CatalogPart, parse_parts_file, set_addon_parts};
use novo_plc::family::parse_family;

fn kit(sub: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(sub)
}

fn parts() -> Vec<CatalogPart> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(kit("parts")).unwrap() {
        let text = std::fs::read_to_string(e.unwrap().path()).unwrap();
        out.extend(parse_parts_file(&text).unwrap());
    }
    out
}

fn family(id: &str, parts: &[CatalogPart]) -> StationFamily {
    let text = std::fs::read_to_string(kit(&format!("families/{id}.family.toml"))).unwrap();
    StationFamily::from_profile(&parse_family(&text).unwrap(), parts).unwrap()
}

fn group(name: &str, kind: SignalKind, count: usize, node: &str) -> SignalGroup {
    SignalGroup {
        name: name.into(),
        kind,
        count,
        node: node.into(),
    }
}

fn station(id: &str, parts: &[CatalogPart]) -> PlcStation {
    PlcStation {
        family: Some(family(id, parts)),
        di_per_card: 8,
        groups: vec![
            group("Limit switch", SignalKind::DiNo, 12, ""),
            group("Valve", SignalKind::DqValve, 6, ""),
            group("Pressure", SignalKind::AiTransmitter, 3, ""),
            group("Door", SignalKind::DiNo, 4, "Hopper"),
            group("Lamp", SignalKind::DqLamp, 2, "Hopper"),
        ],
        ..PlcStation::default()
    }
}

#[test]
fn each_family_builds_a_project_with_its_own_order_numbers() {
    let all = parts();
    set_addon_parts(all.clone());
    for (id, cpu, central_di) in [
        (
            "siemens-s7-1200",
            "6ES7214-1AG40-0XB0",
            "6ES7221-1BF32-0XB0",
        ),
        // the S7-1500 has no 8 channel input module: the 16 channel one is used
        (
            "siemens-s7-1500",
            "6ES7511-1AL03-0AB0",
            "6ES7521-1BH10-0AA0",
        ),
    ] {
        let st = station(id, &all);
        let plan = st.plan().unwrap();
        assert_eq!(
            plan.cards[0].module.as_ref().unwrap().order,
            central_di,
            "{id}"
        );
        assert!(
            plan.notes.iter().any(|n| n.contains(cpu)),
            "{:?}",
            plan.notes
        );
        let spec = st.build_spec().unwrap();
        let mut doc = Document::new(Project::new("family"));
        novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let project = doc.project();
        for order in [cpu, central_di, "6ES7155-6AU01-0BN0", "6ES7131-6BF01-0BA0"] {
            assert!(
                project
                    .all::<novo_core::Part>()
                    .any(|p| p.order_number == order),
                "{id}: no part {order}"
            );
        }
        let card = project
            .all::<novo_core::Part>()
            .find(|p| p.order_number == central_di)
            .unwrap();
        assert!(matches!(
            card.properties.get("plc.channels"),
            Some(Value::Text(_))
        ));
        assert_eq!(card.manufacturer, "Siemens");
    }
    set_addon_parts(Vec::new());
}

#[test]
fn a_full_rack_is_refused_in_words() {
    let all = parts();
    let mut st = station("siemens-s7-1200", &all);
    st.groups = vec![group("Switch", SignalKind::DiNo, 80, "")];
    let e = st.plan().unwrap_err().to_string();
    assert!(e.contains("takes 8 signal modules"), "{e}");
}
