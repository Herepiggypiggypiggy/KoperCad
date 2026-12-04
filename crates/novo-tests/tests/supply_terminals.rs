//! The incoming supply of the motor starter example: strip `-X0` between the
//! supply feeds and the protective devices, with its cable `-W0`
//! (IEC 60204-1, 13.1: the supply is connected at terminals).

use novo_core::{DeviceTag, Document, Endpoint, Project};
use novo_examples::{IncomingSupply, MotorStarter};
use novo_reports::Report;

fn draw(with_supply: bool) -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let starter = doc
        .transact("Draw", |tx| {
            if with_supply {
                novo_examples::motor_starter_with_supply_in(tx)
            } else {
                novo_examples::motor_starter_in(tx)
            }
        })
        .expect("draws")
        .0;
    (doc, starter)
}

fn supply(starter: &MotorStarter) -> &IncomingSupply {
    starter.supply.as_ref().expect("the supply was drawn")
}

fn wire_list_rows(project: &Project) -> usize {
    novo_reports::WireList
        .generate(project)
        .sections
        .iter()
        .map(|s| s.rows.len())
        .sum()
}

#[test]
fn the_fixture_without_supply_is_unchanged() {
    let (doc, starter) = draw(false);
    assert!(starter.supply.is_none());
    assert_eq!(doc.project().devices().count(), 8);
}

#[test]
fn f1_and_f3_are_fed_from_the_incoming_strip_not_from_a_feed() {
    let (doc, starter) = draw(true);
    let project = doc.project();
    let s = supply(&starter);
    let x0 = project
        .devices_by_tag(&DeviceTag::parse("=A1+CAB-X0").unwrap())
        .first()
        .copied()
        .expect("-X0 exists");
    assert_eq!(x0, s.x0);
    let names: Vec<_> = project
        .terminals_of_strip(x0)
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(names, ["L", "L1", "L2", "L3", "N", "PE"], "listed by name");
    // Every supply pole of F1 and the control breaker F3 has exactly one wire, and it
    // comes from an -X0 terminal.
    for (symbol, pin, terminal) in [
        (starter.f1_sym, 0, s.main_syms[0]),
        (starter.f1_sym, 2, s.main_syms[1]),
        (starter.f1_sym, 4, s.main_syms[2]),
        (starter.f3_sym, 0, s.control_syms[0]),
    ] {
        let wires: Vec<_> = project
            .wires()
            .filter(|w| {
                [w.from, w.to]
                    .contains(&Endpoint::pin(symbol, pin))
            })
            .collect();
        assert_eq!(wires.len(), 1);
        let other = if wires[0].from == Endpoint::pin(symbol, pin) {
            wires[0].to
        } else {
            wires[0].from
        };
        assert_eq!(other, Endpoint::pin(terminal, 1));
    }
}

#[test]
fn the_incoming_side_adds_exactly_the_wires_a_panel_builder_runs() {
    let (plain, _) = draw(false);
    let (with, starter) = draw(true);
    // Main page: the 4 wires from the feeds now end at -X0 and 4 new wires run on from it
    // (+4). Control page: one more at L, one more at N (+2).
    assert_eq!(
        with.project().wires().count(),
        plain.project().wires().count() + 6
    );
    // The wire list lists wires between devices: the strip to F1 (3), strip PE to the
    // motor strip (1), strip L to F3 (1) and coil to strip N (1).
    assert_eq!(
        wire_list_rows(with.project()),
        wire_list_rows(plain.project()) + 6
    );
    // The supply cable carries the four incoming wires with a stated cross-section.
    let cable = with.project().cable(supply(&starter).w0).unwrap();
    assert_eq!(cable.cores.len(), 4);
    assert!(cable.cores.iter().all(|c| c.cross_section_mm2 == Some(4.0)));
    assert!(cable.cores.iter().all(|c| c.wire.is_some()));
}

#[test]
fn the_terminal_plan_shows_the_incoming_strip_with_its_pe() {
    let (doc, starter) = draw(true);
    let project = doc.project();
    let view = novo_terminals::strip_view(project, supply(&starter).x0);
    let names: Vec<_> = view.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["L", "L1", "L2", "L3", "N", "PE"]);
    let pe = view.rows.iter().find(|r| r.name == "PE").unwrap();
    assert_eq!(pe.kind, novo_core::TerminalKind::ProtectiveEarth);
    // Each incoming terminal is wired on both sides.
    assert!(view.rows.iter().all(|r| r.occurrences.iter().all(|o| o.clamps() >= 1)));
}
