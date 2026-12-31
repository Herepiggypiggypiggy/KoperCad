//! The instrument index.

use novo_examples::analog::{IndexEntry, IndexSetpoint, IndexSignal, InstrumentIndex, Level};

fn pt() -> IndexEntry {
    IndexEntry {
        tag: "PT1".into(),
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        wires: 2,
        length_m: 20.0,
        junction: "JB1".into(),
        setpoints: vec![IndexSetpoint {
            limit: "L".into(),
            value: 2.0,
            hysteresis: 0.1,
            delay_s: 0.0,
            trip: false,
        }],
        ..IndexEntry::default()
    }
}

#[test]
fn it_survives_the_project_file() {
    let index = InstrumentIndex {
        entries: vec![pt()],
        boxes: Vec::new(),
    };
    assert_eq!(InstrumentIndex::from_json(&index.to_json()).unwrap(), index);
    assert!(InstrumentIndex::from_json("not json").is_err());
}

#[test]
fn a_second_tool_adds_to_an_entry_and_keeps_what_was_there() {
    let mut index = InstrumentIndex {
        entries: vec![pt()],
        boxes: Vec::new(),
    };
    index.upsert(IndexEntry {
        tag: "PT1".into(),
        service: "Header".into(),
        ..IndexEntry::default()
    });
    let e = index.entry("PT1").unwrap();
    assert_eq!((e.service.as_str(), e.high, e.wires), ("Header", 10.0, 2));
    assert_eq!(e.setpoints.len(), 1);
    index.upsert(IndexEntry {
        tag: "LT2".into(),
        ..IndexEntry::default()
    });
    assert_eq!(index.entries.len(), 2);
}

#[test]
fn it_feeds_the_setpoint_and_junction_tools() {
    let mut rtd = pt();
    rtd.tag = "TT1".into();
    rtd.signal = IndexSignal::Rtd;
    let index = InstrumentIndex {
        entries: vec![pt(), rtd],
        boxes: Vec::new(),
    };
    let (ranges, left_out) = index.ranges();
    assert_eq!(ranges.len(), 1);
    assert_eq!(left_out, ["TT1"]);
    assert_eq!(index.setpoints().len(), 1);
    let (devices, boxes) = index.field_devices();
    assert_eq!((devices.len(), boxes.len()), (2, 1));
    assert_eq!(boxes[0].trunk_m, 50.0);
}

#[test]
fn findings_name_the_loop_and_what_is_wrong() {
    let mut bad = pt();
    bad.tag = "PT2".into();
    bad.high = 0.0;
    bad.setpoints[0].limit = "X".into();
    let index = InstrumentIndex {
        entries: vec![pt(), bad],
        boxes: Vec::new(),
    };
    assert_eq!(index.state("PT1"), Level::Ok);
    assert_eq!(index.state("PT2"), Level::Fail);
    let texts: Vec<_> = index.findings().into_iter().map(|f| f.text).collect();
    assert!(texts.iter().any(|t| t.contains("low to high")));
    assert!(texts.iter().any(|t| t.contains("not LL")));
}
