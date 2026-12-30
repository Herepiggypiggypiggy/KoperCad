//! The inspection report compares measured values with the program's calculation.

use novo_core::Document;
use novo_examples::board::inspection::{Limits, Measured, decode, encode, inspect, report};
use novo_examples::board::{plan, presets, spec_texts};

fn drawn() -> Document {
    let (input, rows) = presets::apartment();
    let texts = spec_texts(&plan(&rows, &input).unwrap()).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
    doc
}

#[test]
fn measured_loop_impedance_is_compared_with_the_calculated_one() {
    let doc = drawn();
    let calc = novo_checks::protection::earth_fault::study(doc.project(), &doc.project().netlist());
    let c = calc
        .iter()
        .find(|c| c.tag.ends_with("-F1"))
        .and_then(|c| c.zs_ohm)
        .expect("a calculated Zs for way 1");
    let better = Measured {
        way: 1,
        zs_ohm: Some(c * 0.8),
        insulation_mohm: Some(200.0),
        rcd_trip_ms: Some(25.0),
        rcd_trip_ma: Some(21.0),
    };
    let worse = Measured {
        way: 2,
        zs_ohm: Some(c * 3.0 + 5.0),
        ..Default::default()
    };
    let none = Limits::default();
    let lines = inspect(doc.project(), &[better.clone(), worse.clone()], &none);
    assert_eq!(lines.len(), 2);
    assert!(!lines[0].problem);
    assert!(
        lines[0]
            .verdicts
            .iter()
            .any(|v| v.contains("calculated disconnection time stands"))
    );
    // Without entered limits the other values are listed, not judged.
    assert!(
        lines[0]
            .verdicts
            .iter()
            .any(|v| v.contains("not judged: no limit entered"))
    );
    assert!(
        lines[0]
            .verdicts
            .iter()
            .any(|v| v.contains("Residual current trip 25 ms listed, not judged"))
    );
    // Way 2 has its own calculated value; a much higher measurement is a problem.
    assert!(lines[1].problem, "{:?}", lines[1]);
    assert!(lines[1].verdicts[0].contains("redo the disconnection check"));
    // With limits entered they are judged.
    let limits = Limits {
        insulation_mohm_min: Some(500.0),
        rcd_trip_ms_max: Some(20.0),
    };
    let judged = inspect(doc.project(), &[better], &limits);
    assert!(judged[0].problem);
    assert!(
        judged[0]
            .verdicts
            .iter()
            .any(|v| v.contains("below the entered 500.0 Mohm"))
    );
    assert!(
        judged[0]
            .verdicts
            .iter()
            .any(|v| v.contains("above the entered 20 ms"))
    );
    let out = report(&judged, &limits);
    assert_eq!(out.sections.len(), 2);
}

#[test]
fn measured_values_survive_being_kept_as_text() {
    let m = vec![
        Measured {
            way: 3,
            insulation_mohm: Some(150.5),
            zs_ohm: None,
            rcd_trip_ma: Some(22.0),
            rcd_trip_ms: None,
        },
        Measured {
            way: 12,
            ..Default::default()
        },
    ];
    assert_eq!(decode(&encode(&m)), m);
}

/// PW-B-246: a measured value that prints the same as the calculated one is not a finding, and the
/// calculated value is written to two decimals.
#[test]
fn a_measured_loop_impedance_equal_to_the_printed_calculation_is_not_flagged() {
    let doc = drawn();
    let calc = novo_checks::protection::earth_fault::study(doc.project(), &doc.project().netlist());
    let c = calc
        .iter()
        .find(|c| c.tag.ends_with("-F1"))
        .and_then(|c| c.zs_ohm)
        .unwrap();
    // The value as it prints, nudged by less than half of the last printed digit.
    let printed = (c * 100.0).round() / 100.0;
    let m = Measured {
        way: 1,
        zs_ohm: Some(printed + if printed < c { 0.004 } else { -0.004 }),
        ..Default::default()
    };
    let lines = inspect(doc.project(), &[m], &Limits::default());
    assert!(!lines[0].problem, "{:?}", lines[0].verdicts);
    let shown = lines[0].calculated_zs_ohm.unwrap();
    assert!(
        (shown * 100.0 - (shown * 100.0).round()).abs() < 1e-9,
        "{shown}"
    );
}
