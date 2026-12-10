//! The response time of a function, summed from its parts.

use novo_checks::safety::{B10D_CYCLES, Basis, PartRef, RESPONSE_MS, Role, SafetyFunction, rate};
use novo_checks::safety_response::sum;
use novo_checks::safety_spec::{Spec, findings};
use novo_core::*;

fn doc() -> Document {
    let mut doc = Document::default();
    doc.transact("Devices", |tx| {
        let tag = |t: &str| DeviceTag::parse(t).unwrap();
        for (t, ms) in [
            ("-S1", Some(10.0)),
            ("-K1", Some(30.0)),
            ("-K2", Some(20.0)),
            ("-K3", None),
        ] {
            let d = tx.add_device(tag(t), "Device")?;
            tx.set_property(d, B10D_CYCLES, Some(Value::Float(2.0e6)))?;
            if let Some(ms) = ms {
                tx.set_property(d, RESPONSE_MS, Some(Value::Float(ms)))?;
            }
        }
        Ok(())
    })
    .unwrap();
    doc
}

fn part(tag: &str) -> PartRef {
    PartRef {
        name: tag.into(),
        device: Some(tag.into()),
        basis: Basis::B10d,
        value: None,
        response_ms: None,
    }
}

fn function() -> SafetyFunction {
    let mut f = SafetyFunction::new("E-stop");
    f.blocks[0].channel1 = vec![part("-S1")];
    f.blocks[1].channel1 = vec![part("-K2")];
    f.blocks[2].channel1 = vec![part("-K1")];
    f
}

#[test]
fn the_blocks_add_up_from_the_device_properties() {
    let d = doc();
    let r = sum(d.project(), &function());
    assert_eq!(r.total_ms, Some(60.0));
    assert!(r.missing.is_empty());
    assert_eq!(
        r.blocks.iter().map(|b| b.ms).collect::<Vec<_>>(),
        vec![Some(10.0), Some(20.0), Some(30.0)]
    );
}

#[test]
fn parts_of_a_channel_add_and_the_slower_channel_decides() {
    let d = doc();
    let mut f = function();
    f.blocks[2].channel1 = vec![part("-K1"), part("-K2")]; // 50
    f.blocks[2].channel2 = vec![part("-K1")]; // 30
    let r = sum(d.project(), &f);
    assert_eq!(r.blocks[2].ms, Some(50.0));
    assert_eq!(r.total_ms, Some(80.0));
}

#[test]
fn an_own_value_beats_the_device_and_a_bad_one_counts_as_missing() {
    let d = doc();
    let mut f = function();
    f.blocks[0].channel1[0].response_ms = Some(5.0);
    assert_eq!(sum(d.project(), &f).total_ms, Some(55.0));
    f.blocks[0].channel1[0].response_ms = Some(-1.0);
    let r = sum(d.project(), &f);
    assert_eq!(r.total_ms, None);
    assert_eq!(r.known_ms, 50.0);
    assert_eq!(r.missing.len(), 1);
}

#[test]
fn a_part_without_data_stops_the_total_and_is_named() {
    let d = doc();
    let mut f = function();
    f.blocks[1].channel1 = vec![part("-K3")];
    let r = sum(d.project(), &f);
    assert_eq!(r.total_ms, None);
    assert_eq!(r.known_ms, 40.0);
    assert!(r.missing[0].contains("-K3") && r.missing[0].contains("no response time"));
}

#[test]
fn the_spec_budget_is_checked_against_the_sum() {
    let d = doc();
    let mut f = function();
    f.spec = Some(Spec {
        response_ms: Some(50.0),
        ..Spec::default()
    });
    let text = |f: &SafetyFunction| {
        findings(d.project(), f, &rate(d.project(), f))
            .unwrap()
            .into_iter()
            .map(|x| x.text)
            .collect::<Vec<_>>()
            .join("|")
    };
    assert!(
        text(&f).contains("add up to 60 ms, over the 50 ms"),
        "{}",
        text(&f)
    );
    f.spec.as_mut().unwrap().response_ms = Some(60.0);
    assert!(!text(&f).contains("add up"));
    f.blocks[1].channel1 = vec![part("-K3")];
    assert!(text(&f).contains("cannot be summed: 1 part"));
    f.spec.as_mut().unwrap().response_ms = None;
    assert!(!text(&f).contains("summed"));
    let _ = Role::Sensor;
}
