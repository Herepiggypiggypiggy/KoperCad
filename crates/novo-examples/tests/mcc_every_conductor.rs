//! The motor control centre's star-delta motor: every conductor is judged on
//! its own section, not only the first wires behind the breaker.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{ProblemKind, check};
use novo_core::{Document, Wire, WireId};
use novo_examples::all_examples;

fn mcc() -> Document {
    let mut doc = Document::default();
    let e =
        all_examples(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
            .into_iter()
            .find(|e| e.id == "motor-control-centre")
            .expect("the example");
    (e.build)(&mut doc).unwrap();
    doc
}

/// The wires that end on `=MCC+FLD-M4`'s winding ends W2, U2, V2.
fn leads(doc: &Document) -> Vec<WireId> {
    let p = doc.project();
    p.wires()
        .filter(|w| {
            [w.from, w.to].into_iter().any(|e| {
                let novo_core::Endpoint::Pin { symbol, pin } = e else {
                    return false;
                };
                let s = p.symbol(symbol).unwrap();
                s.symbol.0.ends_with("motor_3ph_6t")
                    && ["W2", "U2", "V2"].contains(&s.pins[usize::from(pin)].name.as_str())
            })
        })
        .map(|w| w.id)
        .collect()
}

#[test]
fn the_shipped_leads_are_not_thinner_than_the_table() {
    let doc = mcc();
    for id in leads(&doc) {
        let w = doc.project().wire(id).unwrap();
        assert!(w.cross_section_mm2.is_some_and(|a| a >= 1.5), "{w:?}");
    }
    assert!(
        !check(doc.project())
            .iter()
            .any(|p| p.message.contains("thinner than the rating table"))
    );
}

#[test]
fn a_thin_lead_of_the_star_delta_motor_is_found() {
    let mut doc = mcc();
    let lead = leads(&doc)[0];
    doc.transact("Thin", |tx| {
        tx.update::<Wire>(lead, |w| w.cross_section_mm2 = Some(0.75))
    })
    .unwrap();
    let problems = check(doc.project());
    assert!(
        problems
            .iter()
            .any(|p| p.kind == ProblemKind::CableRating && p.message.contains("0.75")),
        "{problems:?}"
    );
    let sheet = calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let q4 = sheet
        .circuits
        .iter()
        .find(|c| c.tag == "=MCC+CAB-Q4")
        .expect("Q4");
    assert!(
        q4.unchecked.iter().any(|u| u.contains("0.75"))
            || q4.report.as_ref().is_some_and(|r| r.has_failure()),
        "{q4:?}"
    );
}

/// Six leads carry the phase current, and each winding has two of them in series: the drop on
/// one is 2 R I/√3, two thirds of the √3 R I of the same motor started direct on line.
#[test]
fn a_star_delta_lead_drops_two_thirds_of_what_a_direct_on_line_wire_would() {
    let mut doc = mcc();
    let lead = leads(&doc)[0];
    let motor = novo_checks::motor_current;
    let p = doc.project();
    let wire = p.wire(lead).unwrap();
    let device = [wire.from, wire.to]
        .into_iter()
        .filter_map(|e| novo_checks::plant::endpoint_device(p, e))
        .find(|d| p.device(*d).unwrap().tag.letter_code().starts_with('M'))
        .expect("the lead ends on the motor");
    let line = motor(p, device).expect("a motor current").0;
    // The percent the drop warning of `lead` states, over 400 m of 1.5 mm².
    let percent = |doc: &mut Document, stated: Option<f64>| {
        doc.transact("Long lead", |tx| {
            novo_checks::standards::set_info_property(
                tx,
                "check.voltage_drop_pct",
                Some(1.0.into()),
            )?;
            // The leads' nets carry no potential: the motor's network says the voltage.
            novo_checks::standards::set_info_property(
                tx,
                novo_checks::plant::NETWORKS,
                Some(novo_core::Value::Text("Drive; 400; 50; 3".into())),
            )?;
            let network = novo_core::Value::Text("Drive".into());
            tx.set_property(device, "network", Some(network))?;
            tx.set_property(lead, "length_m", Some(400.0.into()))?;
            tx.set_property(lead, "load_current_a", stated.map(Into::into))?;
            tx.update::<Wire>(lead, |w| w.cross_section_mm2 = Some(1.5))
        })
        .unwrap();
        let problem = check(doc.project())
            .into_iter()
            .find(|q| q.kind == ProblemKind::VoltageDrop && q.at == vec![lead.into()])
            .expect("a drop warning on the lead");
        let text = problem.message.split("voltage drop is ").nth(1).unwrap();
        text.split(' ').next().unwrap().parse::<f64>().unwrap()
    };
    let as_lead = percent(&mut doc, None);
    let direct = percent(&mut doc, Some(line));
    assert!(
        (as_lead / direct - 2.0 / 3.0).abs() < 0.01,
        "{as_lead} of {direct}"
    );
}
