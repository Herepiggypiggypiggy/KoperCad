//! Junction box and multipair allocation.

use novo_examples::analog::{FieldDevice, FieldSignal, JunctionBox, JunctionPlan};

fn device(tag: &str, signal: FieldSignal, wires: u32) -> FieldDevice {
    FieldDevice {
        tag: tag.into(),
        junction: "JB1".into(),
        signal,
        wires,
        drop_m: 10.0,
    }
}

fn plan(devices: Vec<FieldDevice>) -> JunctionPlan {
    JunctionPlan {
        pairs_per_cable: 4,
        spare_pct: 25.0,
        boxes: vec![JunctionBox {
            name: "JB1".into(),
            trunk_m: 90.0,
            mm2: 0.75,
        }],
        devices,
    }
}

#[test]
fn pairs_and_terminals_follow_each_other_and_a_full_cable_starts_the_next() {
    let devices = (1..=4)
        .map(|n| device(&format!("PT{n}"), FieldSignal::Current, 2))
        .collect();
    let r = plan(devices).allocate().unwrap();
    // 4 pairs less 25 % spare leaves 3 usable
    assert_eq!(r.cables.len(), 2);
    assert_eq!((r.cables[0].used, r.cables[1].used), (3, 1));
    assert_eq!(r.allocations[1].first_pair, 2);
    assert_eq!(r.allocations[1].first_terminal, 4);
    assert_eq!(r.allocations[1].screen_terminal, 6);
    assert_eq!(r.allocations[3].cable, "W-JB1-2");
    // 2 * 100 m * 0.0175 / 0.75
    assert!((r.allocations[0].loop_ohm - 4.6667).abs() < 1e-3);
}

#[test]
fn signal_kinds_get_their_own_cable_and_three_wire_takes_two_pairs() {
    let r = plan(vec![
        device("PT1", FieldSignal::Current, 2),
        device("TT1", FieldSignal::Rtd, 3),
        device("LS1", FieldSignal::Digital, 2),
    ])
    .allocate()
    .unwrap();
    assert_eq!(r.cables.len(), 3);
    assert_eq!(r.allocations[1].last_pair, 2);
    assert!(r.checks.iter().any(|c| c.1.contains("3-wire")));
}

#[test]
fn mistakes_are_refused() {
    assert!(plan(vec![]).allocate().is_err());
    assert!(
        plan(vec![device("A", FieldSignal::Current, 5)])
            .allocate()
            .is_err()
    );
    let mut lost = device("A", FieldSignal::Current, 2);
    lost.junction = "JB9".into();
    assert!(plan(vec![lost]).allocate().is_err());
    let twice = vec![
        device("A", FieldSignal::Current, 2),
        device("A", FieldSignal::Current, 2),
    ];
    assert!(plan(twice).allocate().is_err());
}

#[test]
fn report_csv_and_pages_hold_every_device() {
    let r = plan(vec![device("PT1", FieldSignal::Current, 2)])
        .allocate()
        .unwrap();
    assert!(
        r.report()
            .contains("1 devices on 1 multipair cables, 3 spare pairs")
    );
    assert_eq!(r.csv().lines().count(), 2);
    assert_eq!(r.pages().len(), 1);
}

#[test]
fn thermocouples_get_their_own_cable_and_a_warning() {
    let r = plan(vec![
        device("TT1", FieldSignal::Rtd, 2),
        device("TE2", FieldSignal::from_word("tc").unwrap(), 2),
    ])
    .allocate()
    .unwrap();
    assert_eq!(r.cables.len(), 2);
    assert!(r.report().contains("extension or compensating cable"));
    assert!(r.report().contains("thermocouple cable"));
}

#[test]
fn a_box_named_twice_is_refused() {
    let mut p = plan(vec![device("PT1", FieldSignal::Current, 2)]);
    p.boxes.push(p.boxes[0].clone());
    assert!(p.allocate().is_err());
}
