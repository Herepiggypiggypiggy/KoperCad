//! A digital PLC output that is declared as a source (its pin carries the
//! card's supply as a feed, as `declare_plc_outputs` writes it) puts that
//! supply on its pin only while it is on: no program, a program that holds the
//! output off, a program that switches it on and off, and a manual force.

use std::collections::BTreeSet;

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx,
};
use novo_sim::program::{Bench, ClosedLoop, IoMap, Program};
use novo_sim::{Clock, PoleState, settle_timed};

fn put(tx: &mut Tx<'_>, page: novo_core::PageId, key: &str, y: f64, role: SymbolRole) -> SymbolId {
    let pins = (0..2)
        .map(|i| Pin::new(format!("{}", i + 1), 0.0, i as f64 * 8.0))
        .collect();
    let pins = if key.ends_with("digital_output") {
        vec![Pin::new("1", 0.0, 0.0)]
    } else {
        pins
    };
    tx.place_symbol(page, key, Placement::at(Point::new(0.0, y)), pins, role)
        .unwrap()
}

/// DQ0 (declared source of 24 V) -> coil K1 -> 0 V.
fn plant() -> (Document, SymbolId, SymbolId, IoMap) {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let v24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
            let v0 = tx.add_potential("0V", PotentialKind::DcNegative)?;
            let plc = tx.add_device(DeviceTag::product("A1"), "")?;
            let k1 = tx.add_device(DeviceTag::product("K1"), "")?;
            let dq = put(
                tx,
                page,
                "iec/plc/digital_output",
                0.0,
                SymbolRole::Device {
                    device: plc,
                    main: false,
                },
            );
            let coil = put(
                tx,
                page,
                "t/coil",
                10.0,
                SymbolRole::Device {
                    device: k1,
                    main: true,
                },
            );
            let f0 = put(
                tx,
                page,
                "t/feed",
                20.0,
                SymbolRole::PotentialFeed { potential: v0 },
            );
            tx.connect(Endpoint::pin(dq, 0), Endpoint::pin(coil, 0))?;
            tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(f0, 1))?;
            // The declaration: the channel pin is a source of the card supply.
            tx.set_pin_feed(dq, 0, Some(v24))?;
            Ok((dq, coil))
        })
        .unwrap();
    let mut map = IoMap::new();
    assert!(map.add_output("Q0.0", ids.0));
    (doc, ids.0, ids.1, map)
}

fn coil_on(doc: &Document, coil: SymbolId, forced: &[SymbolId]) -> bool {
    let project = doc.project();
    let netlist = project.netlist();
    let forced: BTreeSet<SymbolId> = forced.iter().copied().collect();
    settle_timed(
        project,
        &netlist,
        &PoleState::all_open(),
        &forced,
        &BTreeSet::new(),
        &mut Clock::new(),
    )
    .energized
    .contains(&coil)
}

fn run(doc: &Document, coil: SymbolId, map: &IoMap, src: &str, seconds: f64) -> bool {
    let bench = Bench::new(Program::parse(src).unwrap(), map.clone());
    let mut sim = ClosedLoop::new(bench);
    let project = doc.project();
    let netlist = project.netlist();
    for _ in 0..(seconds / 0.02).round() as usize {
        sim.step(
            project,
            &netlist,
            &PoleState::all_open(),
            &BTreeSet::new(),
            0.02,
        );
    }
    sim.settled().is_some_and(|s| s.energized.contains(&coil))
}

#[test]
fn with_no_program_a_declared_output_leaves_the_coil_off() {
    let (doc, _dq, coil, _) = plant();
    assert!(!coil_on(&doc, coil, &[]));
}

#[test]
fn a_manual_force_switches_the_declared_output_on() {
    let (doc, dq, coil, _) = plant();
    assert!(coil_on(&doc, coil, &[dq]));
    assert!(!coil_on(&doc, coil, &[]), "and off again when released");
}

#[test]
fn a_running_program_drives_the_declared_output() {
    let (doc, _, coil, map) = plant();
    let on = "VAR q AT %QX0.0 : BOOL; END_VAR\nRUNG \"on\" { [q] } -- (q);";
    // Seal-in alone stays off; a constant-true rung switches on.
    assert!(!run(&doc, coil, &map, on, 0.2), "program holds it off");
    let always = "VAR q AT %QX0.0 : BOOL; END_VAR\nq := TRUE;";
    assert!(run(&doc, coil, &map, always, 0.2), "program on");
    let off = "VAR q AT %QX0.0 : BOOL; END_VAR\nq := FALSE;";
    assert!(!run(&doc, coil, &map, off, 0.2), "program off");
}

fn why(
    doc: &Document,
    coil: SymbolId,
    forced: &[SymbolId],
) -> (novo_sim::explain::Verdict, String) {
    let project = doc.project();
    let netlist = project.netlist();
    let forced: BTreeSet<SymbolId> = forced.iter().copied().collect();
    let settled = settle_timed(
        project,
        &netlist,
        &PoleState::all_open(),
        &forced,
        &BTreeSet::new(),
        &mut Clock::new(),
    );
    let e = novo_sim::explain::explain_endpoint(
        project,
        &netlist,
        &settled,
        Endpoint::pin(coil, 0),
        None,
    )
    .unwrap();
    let text = e
        .lines(project, &|s| format!("sym{}", s.raw()))
        .into_iter()
        .map(|l| l.text)
        .collect::<Vec<_>>()
        .join(" ");
    (e.verdict, text)
}

#[test]
fn why_never_says_an_off_output_carries_24v() {
    use novo_sim::explain::Verdict;
    let (doc, dq, coil, _) = plant();
    let (verdict, text) = why(&doc, coil, &[]);
    assert!(matches!(verdict, Verdict::OutputOff(..)), "{verdict:?}");
    assert!(text.contains("which is off"), "{text}");
    assert!(!text.contains("It carries"), "{text}");
    let (verdict, text) = why(&doc, coil, &[dq]);
    assert!(matches!(verdict, Verdict::Carries(_)), "{verdict:?}");
    assert!(text.contains("It carries 24V"), "{text}");
}
