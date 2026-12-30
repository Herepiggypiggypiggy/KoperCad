//! The dosing station generator: every variant builds without a slanted wire or a cabinet rule
//! broken, and the drawn relays do what the station needs.

mod process_common;

use novo_core::Document;
use novo_examples::lineup::{DosingStation, DosingStationInput, dosing_station};
use process_common::{
    build, cabinet_is_clean, coil, crooked, dump, findings, op, relays_have_the_contacts, walk,
};

fn station(standby: bool, proportional: bool) -> (DosingStation, Document) {
    let input = DosingStationInput {
        standby,
        proportional,
        ..DosingStationInput::default()
    };
    let got = dosing_station(&input).unwrap_or_else(|e| panic!("{standby} {proportional}: {e}"));
    let doc = build(&got.texts);
    (got, doc)
}

#[test]
fn every_variant_builds_straight_and_clean() {
    for (standby, proportional) in [(false, false), (false, true), (true, false), (true, true)] {
        let what = format!("dosing-standby-{standby}-proportional-{proportional}");
        let (got, doc) = station(standby, proportional);
        dump(&got.texts, &what);
        assert_eq!(crooked(&doc), Vec::<String>::new(), "{what}");
        cabinet_is_clean(&doc, &what);
        relays_have_the_contacts(&got.texts, &what);
        assert_eq!(findings(&doc), Vec::<String>::new(), "{what}");
    }
}

#[test]
fn the_sizing_is_what_the_formulas_give() {
    let r = station(true, true).0.report;
    // 40 m3/h x 2 mg/l / 25 g/l = 3.2 l/h; a week of that and a tenth that stays in the tank.
    assert!((r.spec.design_lph() - 3.2).abs() < 1e-9);
    assert!((r.spec.pump_lph - 4.0).abs() < 1e-9);
    assert_eq!(r.spec.tank_l, 598.0);
    assert!((r.spec.contact_m3 - 20.0).abs() < 1e-9);
    // 1.4 mg/l over four cells of 7.5 minutes at 0.4 per hour: 1.4 / 1.05^4.
    assert!((r.residual_mg_l - 1.4 / 1.05f64.powi(4)).abs() < 1e-9);
}

#[test]
fn what_cannot_be_drawn_is_refused_in_words() {
    let d = DosingStationInput::default();
    for (input, word) in [
        (
            DosingStationInput {
                flow_m3h: 0.0,
                ..d.clone()
            },
            "flow",
        ),
        (
            DosingStationInput {
                demand_mg_l: 3.0,
                ..d.clone()
            },
            "uses up",
        ),
        (DosingStationInput { cells: 0, ..d }, "out of range"),
    ] {
        let e = dosing_station(&input).expect_err(word).to_string();
        assert!(e.contains(word), "{e}");
    }
}

const PUMP_1: &str = "=DS+CAB-K11";
const PUMP_2: &str = "=DS+CAB-K12";
const FLOW: &str = "=DS+FLD-B1";
const TANK: &str = "=DS+FLD-B2";
const BUND: &str = "=DS+FLD-B3";

/// Both pumps on automatic, solution in the tank and water in the pipe.
fn dosing() -> Vec<novo_sim::walkthrough::Step> {
    vec![
        op(0.0, "=DS+CAB-S112", true),
        op(0.0, "=DS+CAB-S122", true),
        op(0.0, TANK, true),
        coil(0.5, PUMP_1, false, "no dosing into standing water"),
        op(1.0, FLOW, true),
        coil(1.5, PUMP_1, true, "dosing with the flow"),
        coil(1.5, PUMP_2, false, "the other one stands by"),
    ]
}

#[test]
fn the_other_pump_takes_over_and_either_can_lead() {
    let (_, doc) = station(true, true);
    let mut steps = dosing();
    steps.extend([
        op(2.0, "=DS+CAB-Q11", true),
        coil(2.5, PUMP_1, false, "tripped"),
        coil(2.5, PUMP_2, true, "takes over"),
        op(3.0, "=DS+CAB-Q11", false),
        coil(3.5, PUMP_2, false, "back to the pump that leads"),
        op(4.0, "=DS+CAB-S90", true),
        coil(4.5, PUMP_1, false, "pump 2 leads"),
        coil(4.5, PUMP_2, true, "pump 2 leads"),
        op(5.0, "=DS+CAB-Q12", true),
        coil(5.5, PUMP_1, true, "takes over"),
    ]);
    walk(&doc, steps);
}

#[test]
fn an_empty_tank_a_wet_bund_and_no_flow_stop_the_dosing() {
    for proportional in [true, false] {
        let (_, doc) = station(false, proportional);
        let steps = vec![
            op(0.0, "=DS+CAB-S112", true),
            op(0.0, TANK, true),
            op(0.0, FLOW, true),
            coil(0.5, PUMP_1, true, "dosing"),
            op(1.0, FLOW, false),
            coil(1.5, PUMP_1, false, "no flow"),
            op(2.0, FLOW, true),
            op(2.0, BUND, true),
            coil(2.5, PUMP_1, false, "liquid in the bund"),
            op(3.0, BUND, false),
            op(3.0, TANK, false),
            coil(3.5, PUMP_1, false, "tank empty"),
            op(4.0, "=DS+CAB-S111", true),
            coil(4.5, PUMP_1, false, "also by hand"),
            op(5.0, TANK, true),
            op(5.0, FLOW, false),
            // The empty tank dropped the hand latch, so hand needs Start again.
            op(5.1, "=DS+CAB-S61", true),
            op(5.2, "=DS+CAB-S61", false),
            coil(
                5.5,
                PUMP_1,
                true,
                "by hand without a flow, to fill the hose",
            ),
        ];
        walk(&doc, steps);
    }
}

/// The generated station states what the checks on process plants read, and passes them.
#[test]
fn a_station_without_its_flow_switch_is_a_finding() {
    let (_, mut doc) = station(true, true);
    let switch = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == FLOW)
        .unwrap()
        .id;
    doc.transact("take the flow switch out of use", |tx| {
        tx.set_property(switch, "process.dosing_watch", None)
    })
    .unwrap();
    let got = findings(&doc);
    assert!(
        got.iter()
            .any(|f| f.contains("nothing stops the dosing when no water flows")),
        "{got:?}"
    );
}
