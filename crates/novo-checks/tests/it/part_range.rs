//! A current stated on a protective device must be one its chosen part can have (PC2-365):
//! otherwise Problems says so and the calculation does not pass it.

use novo_checks::calc::circuit::Status;
use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{Problem, ProblemKind, Severity, check};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

/// The motor starter with a part on its fuse, the figures of the part, and a current stated on
/// the device.
fn case(part_data: &[(&str, f64)], stated: f64) -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the load side");
    doc.transact("Numbers", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 10.0.into());
        })?;
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
        tx.set_property(wire, "length_m", Some(20.0.into()))?;
        tx.set_property(wire, "load_current_a", Some(3.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(stated.into()))?;
        tx.set_property(ms.f1, "breaking_capacity_ka", Some(50.0.into()))?;
        // The fixture's own part goes: the case is about this one.
        tx.update::<Device>(ms.f1, |d| d.parts.clear())?;
        let part = tx.add_part("Maker", "P-1")?;
        tx.update::<Part>(part, |p| {
            for (key, value) in part_data {
                p.properties.insert((*key).into(), (*value).into());
            }
        })?;
        tx.assign_part(ms.f1, part)
    })
    .unwrap();
    (doc, ms)
}

fn findings(doc: &Document) -> Vec<Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::PartRange)
        .collect()
}

/// The Overload row of the fuse, and the notes under it.
fn overload(doc: &Document, ms: &MotorStarter) -> (Status, String, Vec<String>) {
    let sheet = calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let c = sheet.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    let report = c.report.as_ref().expect("judged");
    let row = report.rows.iter().find(|r| r.title == "Overload").unwrap();
    (row.status, row.text.clone(), report.assumptions.clone())
}

const ADJUSTABLE: &[(&str, f64)] = &[("setting_min_a", 3.5), ("setting_max_a", 5.0)];

#[test]
fn a_current_outside_the_setting_range_of_the_part_is_an_error_and_does_not_pass() {
    for stated in [16.0, 3.0] {
        let (doc, ms) = case(ADJUSTABLE, stated);
        // A rated current outside the range is `SettingOutsideRange`'s finding, said once.
        assert_eq!(findings(&doc), Vec::new(), "{stated}");
        let setting: Vec<Problem> = check(doc.project())
            .into_iter()
            .filter(|p| p.kind == ProblemKind::SettingOutsideRange)
            .collect();
        assert_eq!(setting.len(), 1, "{stated}: {setting:?}");
        assert_eq!(setting[0].severity, Severity::Error);
        let (status, text, _) = overload(&doc, &ms);
        assert_eq!(status, Status::Fail, "{stated}: {text}");
        assert!(text.contains("3.5 to 5 A"), "{text}");
    }
}

/// The setting of the dial, which `SettingOutsideRange` does not look at.
#[test]
fn a_setting_outside_the_range_of_the_part_is_an_error_and_does_not_pass() {
    let (mut doc, ms) = case(ADJUSTABLE, 5.0);
    doc.transact("Setting", |tx| {
        tx.set_property(ms.f1, "setting_a", Some(16.0.into()))
    })
    .unwrap();
    let found = findings(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Error);
    for text in ["-F1", "Maker P-1", "3.5", "5 A"] {
        assert!(found[0].message.contains(text), "{}", found[0].message);
    }
    let (status, text, _) = overload(&doc, &ms);
    assert_eq!(status, Status::Fail, "{text}");
    assert!(text.contains("Maker P-1"), "{text}");
}

#[test]
fn a_current_inside_the_range_is_not_reported() {
    // The motor draws 4.58 A: 5 A is inside the range and carries it.
    let (doc, ms) = case(ADJUSTABLE, 5.0);
    assert_eq!(findings(&doc), Vec::new());
    let (status, text, _) = overload(&doc, &ms);
    assert_eq!(status, Status::Pass, "{text}");
}

/// The setting of an electronic trip unit may lie below the part's rating, never above it.
#[test]
fn an_electronic_trip_unit_may_be_set_below_its_rating_and_not_above() {
    for (setting, wrong) in [(10.0, false), (20.0, true)] {
        let (mut doc, ms) = case(&[("rated_current_a", 16.0)], 16.0);
        doc.transact("Unit", |tx| {
            tx.set_property(ms.f1, "trip_unit", Some("electronic".into()))?;
            tx.set_property(ms.f1, "setting_a", Some(setting.into()))
        })
        .unwrap();
        assert_eq!(findings(&doc).len(), usize::from(wrong), "{setting}");
    }
}

#[test]
fn a_fixed_rating_must_be_the_rating_of_the_part() {
    let (doc, ms) = case(&[("rated_current_a", 10.0)], 16.0);
    assert_eq!(findings(&doc).len(), 1);
    assert_eq!(overload(&doc, &ms).0, Status::Fail);
    let (doc, _) = case(&[("rated_current_a", 16.0)], 16.0);
    assert_eq!(findings(&doc), Vec::new());
}

#[test]
fn a_part_without_the_figures_is_said_to_be_unchecked() {
    let (doc, ms) = case(&[], 16.0);
    let found = findings(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Info);
    assert!(
        found[0].message.contains("cannot be checked"),
        "{}",
        found[0].message
    );
    let (status, _, notes) = overload(&doc, &ms);
    assert_eq!(status, Status::Pass);
    assert!(
        notes.iter().any(|n| n.contains("cannot be checked")),
        "{notes:?}"
    );
}

/// An overload relay or motor protection breaker is set, not fixed: a part that carries only a
/// rated current does not say what its dial can reach.
#[test]
fn an_adjustable_device_without_a_setting_range_is_unchecked_not_wrong() {
    let (mut doc, ms) = case(&[("rated_current_a", 10.0)], 8.5);
    let relay = doc
        .project()
        .symbols()
        .find(|s| s.symbol.0.contains("overload_relay"))
        .expect("the starter's relay")
        .clone();
    let SymbolRole::Device { device, .. } = relay.role else {
        panic!("a device");
    };
    let part = doc.project().device(ms.f1).unwrap().parts[0];
    doc.transact("Relay", |tx| {
        tx.update::<Device>(device, |d| d.parts.clear())?;
        tx.assign_part(device, part)?;
        tx.set_property(device, "setting_a", Some(8.5.into()))
    })
    .unwrap();
    let found: Vec<Problem> = findings(&doc)
        .into_iter()
        .filter(|p| {
            p.message
                .contains(&doc.project().device(device).unwrap().tag.to_string())
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Info);
    assert!(
        found[0].message.contains("cannot be checked"),
        "{}",
        found[0].message
    );
}

/// A holder is rated above the link in it, whichever of the two is listed first: the link's
/// rating is the fuse's.
#[test]
fn a_fuse_takes_the_rating_of_its_link_not_of_its_holder() {
    for (stated, problems) in [(16.0, 0), (32.0, 1)] {
        let (mut doc, ms) = case(&[("rated_current_a", 32.0)], stated);
        doc.transact("Link", |tx| {
            let link = tx.add_part("Maker", "Link-16")?;
            tx.update::<Part>(link, |p| {
                p.properties.insert("rated_current_a".into(), 16.0.into());
            })?;
            tx.assign_part(ms.f1, link)
        })
        .unwrap();
        let found = findings(&doc);
        assert_eq!(found.len(), problems, "{stated}: {found:?}");
        if let Some(problem) = found.first() {
            assert!(
                problem.message.contains("Maker Link-16"),
                "{}",
                problem.message
            );
        }
    }
}

/// A holder carries the rating of the largest link it takes, not the fuse's: on its own it
/// cannot confirm a current, and only one above it is wrong.
#[test]
fn a_holder_on_its_own_is_unchecked_below_its_rating_and_wrong_above_it() {
    for holder in [
        "Blade fuse holder block, 6 ways",
        "Fuse switch disconnector 3-pole",
        "Fuse base NH00",
        "Cylindrical fuse carrier 10x38",
        "Switch-disconnector with fuses, 3-pole",
    ] {
        for (stated, severity) in [(10.0, Severity::Info), (125.0, Severity::Error)] {
            let (mut doc, ms) = case(&[("rated_current_a", 100.0)], stated);
            doc.transact("Holder", |tx| {
                let part = tx.project().device(ms.f1).unwrap().parts[0];
                tx.update::<Part>(part, |p| p.description = holder.into())
            })
            .unwrap();
            let found = findings(&doc);
            assert_eq!(found.len(), 1, "{holder} {stated}: {found:?}");
            assert_eq!(
                found[0].severity, severity,
                "{holder}: {}",
                found[0].message
            );
        }
    }
}

/// A holder and its fuse may share a rating: the fuse's figure is the one checked, in either
/// order, and the holder's only caps it.
#[test]
fn a_fuse_and_its_holder_of_the_same_rating_are_checked_against_the_fuse() {
    for holder_first in [true, false] {
        for (stated, severities) in [
            (16.0, vec![Severity::Error]),
            (32.0, vec![]),
            (63.0, vec![Severity::Error]),
        ] {
            let (mut doc, ms) = case(&[("rated_current_a", 32.0)], stated);
            doc.transact("Holder", |tx| {
                let first = tx.project().device(ms.f1).unwrap().parts[0];
                let second = tx.add_part("Maker", "P-2")?;
                tx.update::<Part>(second, |p| {
                    p.properties.insert("rated_current_a".into(), 32.0.into());
                })?;
                let holder = if holder_first { first } else { second };
                tx.update::<Part>(holder, |p| p.description = "Fuse holder".into())?;
                tx.assign_part(ms.f1, second)
            })
            .unwrap();
            let found = findings(&doc);
            assert_eq!(
                found.iter().map(|p| p.severity).collect::<Vec<_>>(),
                severities,
                "holder first {holder_first}, {stated}: {found:?}"
            );
        }
    }
}
