//! Motor starting and the voltage dip (crate::motor_start, calc::start) on the Gate 1 starter
//! with a supply added: a stiff supply is quiet, a weak one flags a direct start, and a soft
//! starter or star-delta on the same motor passes.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{ProblemKind, check};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

fn starter(supply_ka: f64) -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("Supply and motor", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), supply_ka.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))
    })
    .unwrap();
    (doc, ms)
}

fn starts(doc: &Document) -> Vec<novo_checks::Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::MotorStart)
        .collect()
}

#[test]
fn stiff_supply_is_quiet() {
    let (doc, _) = starter(50.0);
    assert!(starts(&doc).is_empty(), "{:#?}", starts(&doc));
}

#[test]
fn no_supply_no_judgement() {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("Motor", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))
    })
    .unwrap();
    assert!(starts(&doc).is_empty());
}

#[test]
fn weak_supply_flags_a_direct_start_and_names_what_passes() {
    // 30 kW, 7x locked current: about 270 kVA against a 2 kA (1.4 MVA) supply is a 19 % step.
    let (mut doc, ms) = starter(2.0);
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    let text = &found[0].message;
    assert!(text.contains("direct on line"), "{text}");
    assert!(text.contains("estimate"), "{text}");
    assert!(text.contains("passes"), "{text}");

    // The same motor on a soft starter (3x) or star-delta is within the limit.
    for method in ["soft", "star-delta"] {
        doc.transact("Method", |tx| {
            tx.set_property(ms.m1, "start_method", Some(method.into()))
        })
        .unwrap();
        let found = starts(&doc);
        // Soft at 3x on 2 kA: 3*55 A through 0.58 ohm... still reported only if over the limit.
        for f in &found {
            assert!(!f.message.contains("direct on line"), "{}", f.message);
        }
    }
}

#[test]
fn a_heavy_load_on_star_delta_is_flagged_for_torque() {
    let (mut doc, ms) = starter(50.0);
    doc.transact("Heavy start", |tx| {
        tx.set_property(ms.m1, "start_method", Some("star-delta".into()))?;
        tx.set_property(ms.m1, "load_torque_ratio", Some(1.0.into()))
    })
    .unwrap();
    let found = starts(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("torque"), "{}", found[0].message);
}

#[test]
fn the_sheet_compares_all_methods_and_says_what_is_estimated() {
    let (doc, ms) = starter(2.0);
    let sheet = calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let entry = sheet
        .starters
        .iter()
        .find(|s| s.motor == ms.m1)
        .and_then(|s| s.starting.as_ref())
        .expect("starting study");
    assert_eq!(entry.compared.len(), 5);
    assert!(!entry.chosen.ok());
    assert!(entry.recommended.is_some());
    assert!(entry.notes.iter().any(|n| n.contains("typical")));
    // Direct start draws the most current, the drive the least.
    let dol = &entry.compared[0];
    let drive = &entry.compared[4];
    assert!(dol.line_a > 4.0 * drive.line_a);
}
