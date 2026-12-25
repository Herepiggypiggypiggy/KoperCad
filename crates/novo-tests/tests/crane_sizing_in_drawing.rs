//! The motors of a crane made from a sizing carry the sized power, and the check says so when a
//! drawing does not.

use novo_checks::sizing_mismatch::{MOTORS_KEY, motors_text};
use novo_core::{DeviceTag, Document, Project, Value};
use novo_drive::sizing::crane_config::{CraneInputs, size_crane_default};
use novo_examples::gallery::template::crane::{
    CraneOptions, Drive, build_crane_template_sized, expected_motors, motor_powers,
};

fn kw(doc: &Document, tag: &str) -> f64 {
    let id = *doc
        .project()
        .devices_by_tag(&DeviceTag::parse(tag).unwrap())
        .first()
        .unwrap_or_else(|| panic!("no {tag}"));
    match doc.project().device(id).unwrap().properties.get("power_kw") {
        Some(Value::Float(f)) => *f,
        other => panic!("{tag}: {other:?}"),
    }
}

fn sized(inputs: &CraneInputs, options: CraneOptions) -> (Document, Vec<(String, f64)>) {
    let sizing = size_crane_default(inputs).unwrap();
    let powers = motor_powers(&sizing, options.hoist_units);
    let mut doc = Document::new(Project::new(""));
    build_crane_template_sized(&mut doc, "2026-12-25", options, &powers).unwrap();
    let expected = expected_motors(options, &powers);
    doc.transact("info", |tx| {
        novo_checks::standards::set_info_property(
            tx,
            MOTORS_KEY,
            Some(motors_text(&expected).into()),
        )
    })
    .unwrap();
    (doc, expected)
}

fn mismatches(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::SizingMismatch)
        .map(|p| p.message)
        .collect()
}

#[test]
fn every_motor_of_the_drawing_is_the_sized_one_for_several_cranes() {
    let loads = [1_000.0, 5_000.0, 20_000.0, 50_000.0];
    for capacity_kg in loads {
        for units in 1..=2u8 {
            for (hoist_drive, travel_drive) in [
                (Drive::TwoSpeed, Drive::Frequency),
                (Drive::Frequency, Drive::TwoSpeed),
            ] {
                let inputs = CraneInputs {
                    capacity_kg,
                    ..CraneInputs::default()
                };
                let options = CraneOptions {
                    hoist_units: units,
                    hoist_drive,
                    travel_drive,
                };
                let (doc, expected) = sized(&inputs, options);
                assert_eq!(expected.len(), 2 + usize::from(units));
                for (tag, sized_kw) in &expected {
                    assert_eq!(kw(&doc, tag), *sized_kw, "{tag} at {capacity_kg} kg");
                }
                assert!(mismatches(&doc).is_empty(), "{:?}", mismatches(&doc));
            }
        }
    }
}

#[test]
fn twenty_tonnes_on_two_hoists_is_not_drawn_with_the_default_motor() {
    let inputs = CraneInputs {
        capacity_kg: 20_000.0,
        ..CraneInputs::default()
    };
    let options = CraneOptions {
        hoist_units: 2,
        ..CraneOptions::default()
    };
    let (doc, _) = sized(&inputs, options);
    assert!(kw(&doc, "=CRN+HU1+CTL-M1") > 5.5);
    assert_eq!(kw(&doc, "=CRN+HU1+CTL-M1"), kw(&doc, "=CRN+HU2+CTL-M1"));
}

#[test]
fn the_default_template_has_no_sizing_and_is_not_judged() {
    let mut doc = Document::new(Project::new(""));
    novo_examples::gallery::template::crane::build_crane_template_on(
        &mut doc,
        "2026-12-25",
        CraneOptions::default(),
    )
    .unwrap();
    assert!(mismatches(&doc).is_empty());
}

#[test]
fn a_motor_edited_away_from_the_sizing_is_named() {
    let inputs = CraneInputs {
        capacity_kg: 20_000.0,
        ..CraneInputs::default()
    };
    let (mut doc, expected) = sized(&inputs, CraneOptions::default());
    let (tag, sized_kw) = expected[0].clone();
    let id = *doc
        .project()
        .devices_by_tag(&DeviceTag::parse(&tag).unwrap())
        .first()
        .unwrap();
    doc.transact("edit", |tx| {
        tx.update::<novo_core::Device>(id, |d| {
            d.properties.insert("power_kw".into(), Value::Float(1.1));
        })
    })
    .unwrap();
    let found = mismatches(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains(&tag)
            && found[0].contains("1.1")
            && found[0].contains(&sized_kw.to_string())
    );
}

#[test]
fn the_limits_of_each_input_still_size_and_draw() {
    let low = CraneInputs {
        capacity_kg: 100.0,
        hoist_speed_m_min: 1.0,
        ..CraneInputs::default()
    };
    let high = CraneInputs {
        capacity_kg: 200_000.0,
        ..CraneInputs::default()
    };
    for inputs in [low, high] {
        for units in 1..=4u8 {
            let options = CraneOptions {
                hoist_units: units,
                ..CraneOptions::default()
            };
            let (doc, expected) = sized(&inputs, options);
            for (tag, k) in &expected {
                assert_eq!(kw(&doc, tag), *k);
            }
            assert!(mismatches(&doc).is_empty());
        }
    }
}
