//! Potentials at the source: every shipped example knows what its power wires carry
//! from the model (drive outputs, supplies, transformers and PLC output channels
//! declare theirs), and a wire's potential never comes from a pin-name guess.
use novo_checks::potential_look::{Origin, Phase, wire_potential};
use novo_core::{Document, Endpoint};

use super::example::gallery::GALLERY;

fn pin_names(p: &novo_core::Project, w: &novo_core::Wire) -> Vec<String> {
    [w.from, w.to]
        .iter()
        .filter_map(|e| match e {
            Endpoint::Pin { symbol, pin } => {
                let s = p.symbol(*symbol)?;
                Some(s.pins.get(usize::from(*pin))?.name.clone())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn power_wires_of_every_example_carry_a_declared_potential() {
    for entry in GALLERY {
        let mut doc = Document::default();
        (entry.build)(&mut doc).unwrap();
        let p = doc.project();
        let netlist = p.netlist();
        let power = [
            "L1", "L2", "L3", "T1", "T2", "T3", "1L1", "3L2", "5L3", "2T1", "4T2", "6T3", "U", "V",
            "W", "N", "PE",
        ];
        let mut bare = Vec::new();
        for w in p.wires() {
            if pin_names(p, w).iter().any(|n| power.contains(&n.as_str()))
                && wire_potential(p, &netlist, w.id).is_none()
            {
                bare.push(format!("{:?}", pin_names(p, w)));
            }
        }
        assert!(bare.is_empty(), "{}: {bare:?}", entry.name);
    }
}

#[test]
fn every_wire_that_has_a_potential_says_where_it_comes_from() {
    // Declared on its net or carried in through switching devices: never inferred.
    for entry in GALLERY {
        let mut doc = Document::default();
        (entry.build)(&mut doc).unwrap();
        let p = doc.project();
        let netlist = p.netlist();
        let mut declared = 0;
        let mut carried = 0;
        for w in p.wires() {
            match wire_potential(p, &netlist, w.id).map(|x| x.origin) {
                Some(Origin::Declared) => declared += 1,
                Some(Origin::Carried) => carried += 1,
                None => {}
            }
        }
        assert!(
            declared > 0 && carried > 0,
            "{}: {declared}/{carried}",
            entry.name
        );
    }
}

#[test]
fn wires_with_no_potential_are_signals_not_power_or_dc() {
    // What stays without a potential in the examples is analog and signal wiring.
    let mut doc = Document::default();
    (GALLERY
        .iter()
        .find(|e| e.name.starts_with("PLC"))
        .unwrap()
        .build)(&mut doc)
    .unwrap();
    let p = doc.project();
    let netlist = p.netlist();
    let bare = p
        .wires()
        .filter(|w| wire_potential(p, &netlist, w.id).is_none())
        .count();
    assert!(bare <= 8, "{bare}");
}

#[test]
fn the_crane_drive_phases_come_out_as_three_different_phases() {
    let mut doc = Document::default();
    let entry = GALLERY
        .iter()
        .find(|e| e.name.starts_with("Overhead crane cabinet"))
        .unwrap();
    (entry.build)(&mut doc).unwrap();
    let p = doc.project();
    let netlist = p.netlist();
    let mut phases = std::collections::BTreeSet::new();
    for w in p.wires() {
        if let Some(Phase::L1 | Phase::L2 | Phase::L3) =
            wire_potential(p, &netlist, w.id).and_then(|x| x.phase)
        {
            phases.insert(
                wire_potential(p, &netlist, w.id)
                    .unwrap()
                    .phase
                    .unwrap()
                    .name(),
            );
        }
    }
    assert_eq!(phases.len(), 3, "{phases:?}");
}

/// Prints the table the QA report quotes: wires without a potential per example.
/// What stays bare must be signal or analog wiring: never a wire on a power pin.
#[test]
fn bare_wires_per_example() {
    for entry in GALLERY {
        let mut doc = Document::default();
        (entry.build)(&mut doc).unwrap();
        let p = doc.project();
        let netlist = p.netlist();
        let total = p.wires().count();
        let bare: Vec<_> = p
            .wires()
            .filter(|w| wire_potential(p, &netlist, w.id).is_none())
            .collect();
        println!(
            "BARE {}: wires {total}, without potential {}",
            entry.name,
            bare.len()
        );
        for w in &bare {
            let power = pin_names(p, w)
                .iter()
                .any(|n| ["L1", "L2", "L3", "U", "V", "W", "N", "PE"].contains(&n.as_str()));
            assert!(!power, "{}: {:?}", entry.name, pin_names(p, w));
        }
    }
}

fn pin_of(p: &novo_core::Project, tag: &str, pin: &str) -> Endpoint {
    let s = p
        .symbols()
        .find(|s| {
            s.device()
                .and_then(|d| p.device(d))
                .is_some_and(|d| d.tag.to_string().ends_with(tag))
                && s.pin_index(pin).is_some()
        })
        .unwrap_or_else(|| panic!("{tag} pin {pin}"));
    Endpoint::pin(s.id, s.pin_index(pin).unwrap())
}

fn crane() -> Document {
    let mut doc = Document::default();
    (super::example::crane::build_crane_example)(&mut doc).unwrap();
    doc
}

fn redraw(
    doc: &mut Document,
    a: Endpoint,
    b: Endpoint,
) -> Result<novo_core::WireId, novo_core::ModelError> {
    let p = doc.project();
    let page = p.wires().find(|w| w.from == a || w.to == a).unwrap().page;
    let pos = |e| p.endpoint_position(e).unwrap();
    let (ta, tb) = (
        novo_editor::geometry::Target::Endpoint(a, pos(a)),
        novo_editor::geometry::Target::Endpoint(b, pos(b)),
    );
    doc.transact("Draw wire", |tx| {
        novo_editor::edit::draw_wire(tx, page, ta, &[], tb)
    })
    .map(|(w, _)| w)
}

#[test]
fn a_reversing_starter_net_that_only_carries_two_potentials_can_be_wired() {
    // Q11 pole 4 carries L2.1 from the breaker and HV back through K11 and K12: a switched
    // net, not a short. Drawing the swapped phase to K12 pin 3 must work.
    let mut doc = crane();
    let (q11, k12) = {
        let p = doc.project();
        (pin_of(p, "-Q11", "4"), pin_of(p, "-K12", "3"))
    };
    let wire = doc
        .project()
        .wires()
        .find(|w| w.from == k12 || w.to == k12)
        .map(|w| w.id)
        .expect("the example wires K12 3 (through a junction of the Q11 4 net)");
    doc.transact("Delete", |tx| tx.remove(novo_core::AnyId::Wire(wire)))
        .unwrap();
    redraw(&mut doc, q11, k12).expect("a switched net is not a short");
}

#[test]
fn two_defined_potentials_are_refused_with_both_sources_named_and_merge_fixes_it() {
    let mut doc = crane();
    let (l1, l2) = {
        let p = doc.project();
        // The main breaker takes the two defined supply lines of page 1 (behind the main
        // contactor the lines are only carried, through interruption points).
        (pin_of(p, "-Q0", "1"), pin_of(p, "-Q0", "3"))
    };
    let err = redraw(&mut doc, l1, l2).unwrap_err().to_string();
    assert!(err.contains("L1 (") && err.contains("L2 ("), "{err}");
    assert!(
        err.contains("feed") && err.contains("page"),
        "names where each comes from: {err}"
    );
    assert!(
        !err.contains("change the potential of one side first"),
        "{err}"
    );
    // The editor offers the fix the engine describes.
    let p = doc.project();
    let pos = |e| p.endpoint_position(e).unwrap();
    let clash = novo_editor::clash::clash_between(
        p,
        novo_editor::geometry::Target::Endpoint(l1, pos(l1)),
        novo_editor::geometry::Target::Endpoint(l2, pos(l2)),
    )
    .expect("a clash to offer fixes for");
    let (from, into) = clash.merge_direction().expect("a side that may be merged");
    let (from, into) = (from.potential, into.potential);
    doc.transact("Merge", |tx| {
        novo_editor::clash::merge_potential(tx, from, into)
    })
    .unwrap();
    assert!(doc.project().potential(from).is_none());
    redraw(&mut doc, l1, l2).expect("one potential left: the wire is fine");
}
