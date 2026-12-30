//! The motors of a crane made from a sizing carry the sized power, and the check says so when a
//! drawing does not.

use novo_checks::sizing_mismatch::{MOTORS_KEY, motors_text};
use novo_core::{DeviceTag, Document, Project, Value};
use novo_drive::sizing::crane_config::{CraneInputs, size_crane_default};
use novo_examples::gallery::template::crane::{
    CraneOptions, Drive, build_crane_template_sized, expected_motors, motor_powers,
};
use novo_examples::gallery::template::crane_parts::{rate_parts, rows_text};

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
    let rows = rate_parts(&mut doc, options, &powers).unwrap();
    doc.transact("info", |tx| {
        novo_checks::standards::set_info_property(
            tx,
            MOTORS_KEY,
            Some(motors_text(&expected).into()),
        )?;
        novo_checks::standards::set_info_property(
            tx,
            novo_checks::sizing_mismatch::PARTS_KEY,
            Some(rows_text(&rows).into()),
        )
    })
    .unwrap();
    (doc, expected)
}

fn all_findings(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::SizingMismatch)
        .map(|p| p.message)
        .collect()
}

/// The findings that say a drawn value differs from the sizing; "no standard part covers it" is
/// the project saying a part is missing, counted apart.
fn mismatches(doc: &Document) -> Vec<String> {
    all_findings(doc)
        .into_iter()
        .filter(|m| !m.contains("no standard part covers"))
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

fn prop(doc: &Document, tag: &str, key: &str) -> Option<f64> {
    let id = *doc
        .project()
        .devices_by_tag(&DeviceTag::parse(tag).unwrap())
        .first()?;
    match doc.project().device(id)?.properties.get(key) {
        Some(Value::Float(f)) => Some(*f),
        _ => None,
    }
}

#[test]
fn the_parts_follow_the_drawn_motor_and_a_small_part_is_named() {
    let small = CraneInputs::default();
    let big = CraneInputs {
        capacity_kg: 20_000.0,
        ..CraneInputs::default()
    };
    let options = CraneOptions {
        hoist_units: 2,
        hoist_drive: Drive::Frequency,
        travel_drive: Drive::Frequency,
    };
    let (small_doc, _) = sized(&small, options);
    let (mut big_doc, _) = sized(&big, options);
    let q = "=CRN+HU1+CTL-Q1";
    let (a, b) = (
        prop(&small_doc, q, "setting_max_a").unwrap(),
        prop(&big_doc, q, "setting_max_a").unwrap(),
    );
    assert!(b > a, "{b} A for 20 t against {a} A");
    assert!(prop(&big_doc, "=CRN+HU1+CTL-K1", "ac3_current_a").unwrap() >= b * 0.5);
    assert!(prop(&big_doc, "=CRN+HU1+CTL-M1", "rated_current_a").unwrap() > 20.0);
    assert!(
        mismatches(&big_doc).is_empty(),
        "{:?}",
        mismatches(&big_doc)
    );
    // Wires between the rated parts carry a section.
    let sections: Vec<f64> = big_doc
        .project()
        .wires()
        .filter_map(|w| w.cross_section_mm2)
        .collect();
    assert!(!sections.is_empty());
    // A breaker set below what the motor needs is named.
    let id = *big_doc
        .project()
        .devices_by_tag(&DeviceTag::parse(q).unwrap())
        .first()
        .unwrap();
    big_doc
        .transact("edit", |tx| {
            tx.update::<novo_core::Device>(id, |d| {
                d.properties
                    .insert("setting_max_a".into(), Value::Float(16.0));
            })
        })
        .unwrap();
    let found = mismatches(&big_doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("breaker setting") && found[0].contains("16"));
}

#[test]
fn what_the_other_checks_say_about_the_sized_crane() {
    let big = CraneInputs {
        capacity_kg: 20_000.0,
        ..CraneInputs::default()
    };
    let (doc, _) = sized(
        &big,
        CraneOptions {
            hoist_units: 2,
            hoist_drive: Drive::Frequency,
            travel_drive: Drive::Frequency,
        },
    );
    for p in novo_checks::check(doc.project()) {
        if p.severity != novo_checks::Severity::Info
            && p.kind != novo_checks::ProblemKind::UnconnectedPin
        {
            println!("PROB {:?} {:?}: {}", p.kind, p.severity, p.message);
        }
    }
}

/// A two-speed motor's nameplate reads "18.5 / 4.7 kW" (PW-B-130): the slow power is rounded to one
/// decimal, not printed as a long fraction.
#[test]
fn the_two_speed_motor_text_rounds_the_slow_power() {
    let inputs = CraneInputs {
        capacity_kg: 20_000.0,
        ..CraneInputs::default()
    };
    let options = CraneOptions {
        hoist_units: 2,
        hoist_drive: Drive::TwoSpeed,
        travel_drive: Drive::TwoSpeed,
    };
    let (doc, _) = sized(&inputs, options);
    for d in doc.project().devices() {
        if d.description.starts_with("Hoist motor") || d.description.starts_with("Travel motor") {
            for part in d.description.split(['/', ' ']) {
                if let Ok(x) = part.parse::<f64>() {
                    let text = format!("{x}");
                    let decimals = text.split('.').nth(1).map_or(0, str::len);
                    assert!(decimals <= 1, "{}", d.description);
                }
            }
            assert!(!d.description.contains("0000"), "{}", d.description);
        }
    }
}

/// PW-B-212: a limit switch stands on the crane, so no list may put it in the cabinet.
#[test]
fn the_limit_switches_of_a_generated_crane_are_in_the_field() {
    let (doc, _) = sized(&CraneInputs::default(), CraneOptions::default());
    let project = doc.project();
    let switches: Vec<_> = project
        .devices()
        .filter(|d| {
            project
                .symbols_of_device(d.id)
                .iter()
                .any(|s| s.symbol.0.contains("/position_"))
        })
        .collect();
    assert!(!switches.is_empty(), "the crane draws limit switches");
    for device in switches {
        assert_eq!(
            novo_layout::site::site_of(project, device).0,
            novo_layout::site::Site::Field,
            "{}",
            device.tag
        );
    }
}

/// Walk row PW-B-188: what the configurator draws passes its own checks, up to the largest
/// cranes it sizes.
#[test]
fn a_sized_crane_has_no_errors_on_its_own_output() {
    let mut bad = Vec::new();
    for (capacity_kg, falls, units) in [
        (1_000.0, 2, 1),
        (5_000.0, 4, 1),
        (10_000.0, 4, 1),
        (20_000.0, 6, 2),
        (50_000.0, 8, 1),
        (50_000.0, 8, 3),
        (50_000.0, 8, 4),
        (200_000.0, 16, 3),
    ] {
        for (hoist, travel) in [
            (Drive::Frequency, Drive::Frequency),
            (Drive::Frequency, Drive::TwoSpeed),
            (Drive::TwoSpeed, Drive::Frequency),
            (Drive::TwoSpeed, Drive::TwoSpeed),
        ] {
            let inputs = CraneInputs {
                capacity_kg,
                falls,
                spectrum: 4,
                ..CraneInputs::default()
            };
            let options = CraneOptions {
                hoist_units: units,
                hoist_drive: hoist,
                travel_drive: travel,
            };
            let (mut doc, _) = sized(&inputs, options);
            // The app completes the calculation inputs of every generated project.
            novo_examples::calc_inputs::complete(&mut doc).unwrap();
            let errors: std::collections::BTreeMap<String, usize> =
                novo_checks::check(doc.project())
                    .into_iter()
                    .filter(|p| p.severity == novo_checks::Severity::Error)
                    .fold(Default::default(), |mut all, p| {
                        *all.entry(p.message).or_default() += 1;
                        all
                    });
            if !errors.is_empty() {
                bad.push(format!("{capacity_kg} kg, {units} units, hoist {hoist:?}, travel {travel:?}: {errors:#?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// PW-B-213: a wire on a contact, a coil, a sensor or a converter's control terminal is control
/// wiring, and no motor cable or feeder size reaches it.
#[test]
fn control_wires_of_a_sized_crane_stay_small() {
    let mut bad = Vec::new();
    for (capacity_kg, falls, units) in [
        (1_000.0, 2, 1),
        (5_000.0, 4, 1),
        (20_000.0, 6, 2),
        (50_000.0, 8, 4),
        (200_000.0, 16, 3),
    ] {
        for (hoist, travel) in [
            (Drive::Frequency, Drive::Frequency),
            (Drive::Frequency, Drive::TwoSpeed),
            (Drive::TwoSpeed, Drive::Frequency),
            (Drive::TwoSpeed, Drive::TwoSpeed),
        ] {
            let inputs = CraneInputs {
                capacity_kg,
                falls,
                spectrum: 4,
                ..CraneInputs::default()
            };
            let options = CraneOptions {
                hoist_units: units,
                hoist_drive: hoist,
                travel_drive: travel,
            };
            let (mut doc, _) = sized(&inputs, options);
            novo_examples::calc_inputs::complete(&mut doc).unwrap();
            let project = doc.project();
            let control = |e: novo_core::Endpoint| match e {
                novo_core::Endpoint::Pin { symbol, pin } => {
                    let s = project.symbol(symbol).unwrap();
                    let key = &s.symbol.0;
                    let name = &s.pins[usize::from(pin)].name;
                    key.contains("/contacts/")
                        || key.contains("/coils/")
                        || key.contains("/sensors/")
                        || (key.ends_with("/device_pin") && !name.starts_with('P'))
                }
                _ => false,
            };
            for w in project.wires() {
                if (control(w.from) || control(w.to))
                    && w.cross_section_mm2.is_some_and(|a| a > 2.5)
                {
                    bad.push(format!(
                        "{capacity_kg} kg, hoist {hoist:?}, travel {travel:?}: {:?} mm2",
                        w.cross_section_mm2
                    ));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} thick control wires, first:\n{}",
        bad.len(),
        bad[..bad.len().min(12)].join("\n")
    );
}

/// PW-B-265: the wire list of a configured crane has a section for every wire, and the program's
/// own sizing finds none of them too thin.
#[test]
fn every_wire_of_a_sized_crane_has_a_section_that_carries_it() {
    let tables = novo_checks::calc::tables::TableSet::builtin();
    for (capacity_kg, hoist_units) in [(1_000.0, 1), (5_000.0, 1), (50_000.0, 2)] {
        let inputs = CraneInputs {
            capacity_kg,
            ..CraneInputs::default()
        };
        let options = CraneOptions {
            hoist_units,
            ..CraneOptions::default()
        };
        let (doc, _) = sized(&inputs, options);
        let project = doc.project();
        let bare = project
            .wires()
            .filter(|w| w.cross_section_mm2.is_none())
            .count();
        assert_eq!(bare, 0, "{capacity_kg} kg: of {}", project.wires().count());
        let sizes = novo_checks::wire_size::size_wires(project, &project.netlist(), &tables);
        let thin: Vec<String> = sizes
            .undersized()
            .map(|w| format!("{:?} needs {:?}", w.stated_mm2, w.required_mm2))
            .collect();
        assert!(thin.is_empty(), "{capacity_kg} kg: {thin:?}");
    }
}

#[test]
fn the_largest_cranes_get_wires_and_a_transformer_that_hold() {
    for (capacity_kg, falls, units, hoist_drive) in [
        (20_000.0, 4, 2u8, Drive::TwoSpeed),
        (50_000.0, 8, 4, Drive::Frequency),
        (50_000.0, 8, 4, Drive::TwoSpeed),
        (50_000.0, 4, 3, Drive::Frequency),
    ] {
        let inputs = CraneInputs {
            capacity_kg,
            falls,
            ..CraneInputs::default()
        };
        let options = CraneOptions {
            hoist_units: units,
            hoist_drive,
            travel_drive: Drive::Frequency,
        };
        let (doc, _) = sized(&inputs, options);
        let wrong: Vec<String> = novo_checks::check(doc.project())
            .into_iter()
            .filter(|p| {
                use novo_checks::ProblemKind as K;
                matches!(
                    p.kind,
                    K::CableRating | K::UndersizedWire | K::TransformerRegulation
                )
            })
            .map(|p| p.message)
            .collect();
        assert!(
            wrong.is_empty(),
            "{capacity_kg} kg, {falls} falls, {units} units, {hoist_drive:?}: {wrong:#?}"
        );
    }
}
