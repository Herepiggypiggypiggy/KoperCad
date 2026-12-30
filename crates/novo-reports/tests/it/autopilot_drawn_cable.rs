//! A motor cable drawn before Autopilot is run (PW-A-035): the type it got
//! then states no current, so Accept all has to enlarge it with the wires.

use novo_checks::calc::tables::TableSet;
use novo_core::{Command, Document, Value, Wire};
use novo_reports::autopilot::{Basis, plan_for};
use novo_tests::motor_starter;

/// The fixture with no wire size stated, a motor of `kw` and the motor cable
/// drawn the way the Cable tool draws it.
fn drawn(kw: f64, fuse_a: Option<f64>) -> (Document, novo_tests::MotorStarter) {
    let mut doc = Document::default();
    let m = motor_starter(&mut doc).unwrap();
    doc.execute(Command::Remove { id: m.w1.into() }).unwrap();
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("motor", |tx| {
        for wire in &wires {
            tx.update::<Wire>(*wire, |w| w.cross_section_mm2 = None)?;
        }
        tx.set_property(m.m1, "power_kw", Some(Value::Float(kw)))?;
        if let Some(a) = fuse_a {
            tx.set_property(m.f1, "rated_current_a", Some(Value::Float(a)))?;
        }
        Ok(())
    })
    .unwrap();
    let proposal = novo_cables::proposal_for_wires(doc.project(), &m.motor_wires).unwrap();
    doc.transact("Draw cable", |tx| {
        novo_cables::accept_proposals(tx, &[proposal], None)
    })
    .unwrap();
    (doc, m)
}

#[test]
fn accept_all_leaves_no_drawn_motor_cable_below_what_the_current_needs() {
    // Every motor size alone, then small motors behind a large fuse.
    let motors = [0.75, 4.0, 11.0, 15.0, 22.0, 37.0, 55.0, 75.0].map(|kw| (kw, None));
    for (kw, fuse_a) in motors
        .into_iter()
        .chain([(0.75, Some(63.0)), (37.0, Some(125.0))])
    {
        let (mut doc, m) = drawn(kw, fuse_a);
        let tables = TableSet::builtin();
        let plan = plan_for(doc.project(), &tables);
        // Autopilot's "Accept all except assumed", what the walk pressed.
        let keep = plan
            .proposals
            .iter()
            .filter(|p| p.basis != Basis::Assumed)
            .map(|p| p.id)
            .collect();
        doc.transact("Autopilot", |tx| plan.apply(tx, Some(&keep)))
            .unwrap();
        let project = doc.project();
        let netlist = project.netlist();
        let needs = novo_checks::wire_size::size_wires(project, &netlist, &tables);
        let cable = project.cable_of_wire(m.motor_wires[0]).unwrap();
        let cable = project.cable(cable).unwrap();
        // The largest need of any conductor in the cable; its cores are all
        // one size, the protective conductor's included.
        let need = m
            .motor_wires
            .iter()
            .filter_map(|w| needs.get(*w)?.required_mm2)
            .fold(0.0, f64::max);
        assert!(need > 0.0, "{kw} kW: nothing was judged");
        for wire in &m.motor_wires {
            let own = project.wire(*wire).unwrap().cross_section_mm2;
            let core = cable
                .cores
                .iter()
                .find(|c| c.wire == Some(*wire))
                .and_then(|c| c.cross_section_mm2);
            assert!(
                core.unwrap() >= need && own.unwrap_or(core.unwrap()) >= need,
                "{kw} kW: core {core:?}, wire {own:?}, needs {need}"
            );
        }
        let section = novo_cables::CableType::of_cable(cable);
        assert_eq!(cable.description, section.name(), "{kw} kW");
        if let Some(a) = fuse_a {
            let amps = m
                .motor_wires
                .iter()
                .filter_map(|w| needs.get(*w).map(|n| n.design_a))
                .fold(0.0, f64::max);
            assert!(amps >= a, "{kw} kW: sized for {amps} A behind {a} A");
        }
    }
}

#[test]
fn a_cable_with_a_part_is_left_alone_and_named() {
    let (mut doc, m) = drawn(37.0, None);
    let cable = doc.project().cable_of_wire(m.motor_wires[0]).unwrap();
    let part = doc.project().parts().next().expect("fixture parts").id;
    doc.transact("part", |tx| {
        tx.update::<novo_core::Cable>(cable, |c| c.part = Some(part))
    })
    .unwrap();
    let tables = TableSet::builtin();
    let plan = plan_for(doc.project(), &tables);
    assert!(
        plan.left_to_you
            .iter()
            .any(|n| n.contains("has a part assigned")),
        "{:?}",
        plan.left_to_you
    );
    doc.transact("Autopilot", |tx| plan.apply(tx, None))
        .unwrap();
    let cable = doc.project().cable(cable).unwrap();
    assert_eq!(
        novo_cables::CableType::of_cable(cable).cross_section_mm2,
        1.5
    );
}
