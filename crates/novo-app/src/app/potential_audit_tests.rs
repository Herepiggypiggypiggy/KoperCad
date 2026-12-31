//! Potentials at the source: every shipped example knows what its power wires carry
//! from the model (drive outputs, supplies, transformers and PLC output channels
//! declare theirs), and a wire's potential never comes from a pin-name guess.
use novo_checks::potential_look::{Origin, Phase, wire_potential};
use novo_core::{Document, Endpoint};

use super::example::gallery::{Entry, GALLERY};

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

/// Building every example is the slow part, so each one is built once, side by side, and
/// all the audits read that one build.
#[test]
fn the_wire_potentials_of_every_example_hold_up() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    while let Some(entry) =
                        GALLERY.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        audit(entry);
                    }
                })
            })
            .collect();
        for worker in running {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
    });
    assert!(GALLERY.iter().any(|e| e.name.starts_with("PLC")));
}

fn audit(entry: &Entry) {
    let mut doc = Document::default();
    (entry.build)(&mut doc).unwrap();
    let p = doc.project();
    let netlist = p.netlist();
    let power = [
        "L1", "L2", "L3", "T1", "T2", "T3", "1L1", "3L2", "5L3", "2T1", "4T2", "6T3", "U", "V",
        "W", "N", "PE",
    ];
    let mut bare_power = Vec::new();
    let mut bare = Vec::new();
    // Declared on its net or carried in through switching devices: never inferred.
    let (mut declared, mut carried) = (0, 0);
    for w in p.wires() {
        match wire_potential(p, &netlist, w.id).map(|x| x.origin) {
            Some(Origin::Declared) => declared += 1,
            Some(Origin::Carried) => carried += 1,
            None => {
                bare.push(w);
                if pin_names(p, w).iter().any(|n| power.contains(&n.as_str())) {
                    bare_power.push(format!("{:?}", pin_names(p, w)));
                }
            }
        }
    }
    // The table the QA report quotes: wires without a potential per example. What stays
    // bare must be signal or analog wiring, never a wire on a power pin.
    println!(
        "BARE {}: wires {}, without potential {}",
        entry.name,
        p.wires().count(),
        bare.len()
    );
    assert!(bare_power.is_empty(), "{}: {bare_power:?}", entry.name);
    assert!(
        declared > 0 && carried > 0,
        "{}: {declared}/{carried}",
        entry.name
    );
    // What stays without a potential in the PLC example is analog and signal wiring.
    if entry.name.starts_with("PLC") {
        assert!(bare.len() <= 8, "{}: {}", entry.name, bare.len());
    }
}

#[test]
fn the_hoist_phases_come_out_as_three_different_phases() {
    let doc = hoist();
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

fn hoist() -> Document {
    let mut doc = Document::default();
    (super::example::hoist_basic::build_hoist_basic_example)(&mut doc).unwrap();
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
    // Q1 pole 4 carries L2 from the motor breaker to the up and down contactors: a switched
    // net, not a short. Drawing it to K2 pin 3 must work.
    let mut doc = hoist();
    let (q11, k12) = {
        let p = doc.project();
        (pin_of(p, "-Q1", "4"), pin_of(p, "-K2", "3"))
    };
    let wire = doc
        .project()
        .wires()
        .find(|w| w.from == k12 || w.to == k12)
        .map(|w| w.id)
        .expect("the example wires K2 3 (through a junction of the Q1 4 net)");
    doc.transact("Delete", |tx| tx.remove(novo_core::AnyId::Wire(wire)))
        .unwrap();
    redraw(&mut doc, q11, k12).expect("a switched net is not a short");
}

#[test]
fn two_defined_potentials_are_refused_with_both_sources_named_and_merge_fixes_it() {
    let mut doc = hoist();
    let (l1, l2) = {
        let p = doc.project();
        // The main breaker takes the two defined supply lines of page 1 (behind the main
        // contactor the lines are only carried, through interruption points).
        (pin_of(p, "-Q0", "1"), pin_of(p, "-Q0", "3"))
    };
    let err = redraw(&mut doc, l1, l2).unwrap_err().to_string();
    assert!(err.contains("L1.IN (") && err.contains("L2.IN ("), "{err}");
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
    // The incoming lines are one now, but behind the main switch L1 and L2 are
    // still two: the wire would join them when it closes, and says so.
    let err = redraw(&mut doc, l1, l2).unwrap_err().to_string();
    assert!(err.contains("L1 (") && err.contains("L2 ("), "{err}");
    let p = doc.project();
    let pos = |e| p.endpoint_position(e).unwrap();
    let clash = novo_editor::clash::clash_between(
        p,
        novo_editor::geometry::Target::Endpoint(l1, pos(l1)),
        novo_editor::geometry::Target::Endpoint(l2, pos(l2)),
    )
    .expect("the clash behind the switch");
    let (from, into) = clash.merge_direction().expect("a side that may be merged");
    let (from, into) = (from.potential, into.potential);
    doc.transact("Merge", |tx| {
        novo_editor::clash::merge_potential(tx, from, into)
    })
    .unwrap();
    redraw(&mut doc, l1, l2).expect("one potential left on both sides: the wire is fine");
}
