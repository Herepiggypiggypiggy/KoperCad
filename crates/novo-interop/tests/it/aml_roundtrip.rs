//! AutomationML round trip of a drawn project: KoperCAD writes its pages,
//! symbols and nets; reading the file back into an empty project gives the
//! same pages, the same artwork at the same places and the same nets.

use novo_core::{
    DeviceTag, Direction, Document, Endpoint, Pin, PinRef, Placement, Point, Project, SymbolRole,
};
use novo_interop::aml::{AmlOptions, export_project, plan_import, read_aml};

fn tag(s: &str) -> DeviceTag {
    DeviceTag::parse(s).unwrap()
}

fn drawn() -> Project {
    let mut p = Project::new("Round trip");
    p.transact("setup", |tx| {
        tx.add_structure(tag("=A1"), "Pump section", false)?;
        tx.add_structure(tag("+CAB1"), "Cabinet", true)?;
        let k1 = tx.add_device(tag("=A1+CAB1-K1"), "Main contactor")?;
        let x1 = tx.add_terminal_strip(tag("=A1+CAB1-X1"))?;
        let t1 = tx.add_terminal(x1, "1")?;
        let page = tx.add_page("1")?;
        tx.update::<novo_core::Page>(page, |x| {
            x.structure = tag("=A1+CAB1");
            x.title = "Control".to_string();
        })?;
        let coil = tx.place_symbol(
            page,
            "iec/coils/relay",
            Placement::at(Point::new(42.5, 97.0)),
            vec![
                Pin::new("A1", 0.0, 0.0).with_direction(Direction::Up),
                Pin::new("A2", 0.0, 10.0).with_direction(Direction::Down),
            ],
            SymbolRole::Device {
                device: k1,
                main: true,
            },
        )?;
        let term = tx.place_symbol(
            page,
            "iec/terminals/terminal",
            Placement::at(Point::new(84.0, 50.0)),
            vec![
                Pin::new("1", 0.0, 0.0).with_direction(Direction::Up),
                Pin::new("2", 0.0, 10.0).with_direction(Direction::Down),
            ],
            SymbolRole::Terminal {
                terminals: vec![t1],
            },
        )?;
        tx.connect(PinRef::new(coil, 0), PinRef::new(term, 1))?;
        Ok(())
    })
    .unwrap();
    p
}

fn back(p: &Project) -> Project {
    let out = export_project(p, &AmlOptions::default());
    let plant = read_aml(&out.text).unwrap();
    let mut doc = Document::new(Project::new("Round trip"));
    plan_import(doc.project(), &plant).apply(&mut doc).unwrap();
    doc.project().clone()
}

#[test]
fn the_pages_and_their_symbols_come_back() {
    let before = drawn();
    let after = back(&before);
    let (pa, pb): (Vec<_>, Vec<_>) = (before.pages().collect(), after.pages().collect());
    assert_eq!(pa.len(), pb.len());
    assert_eq!(pa[0].name, pb[0].name);
    assert_eq!(pa[0].title, pb[0].title);
    assert_eq!(pa[0].structure, pb[0].structure);
    let keys = |p: &Project| {
        let mut v: Vec<String> = p.symbols().map(|s| s.symbol.0.clone()).collect();
        v.sort();
        v
    };
    assert_eq!(keys(&before), keys(&after));
    // Each pin lies where it did.
    let spots = |p: &Project| {
        let mut v: Vec<(String, i64, i64)> = Vec::new();
        for s in p.symbols() {
            for (i, pin) in s.pins.iter().enumerate() {
                let at = s.pin_position(i as u16).unwrap();
                v.push((
                    format!("{}:{}", s.symbol.0, pin.name),
                    (at.x * 100.0).round() as i64,
                    (at.y * 100.0).round() as i64,
                ));
            }
        }
        v.sort();
        v
    };
    assert_eq!(spots(&before), spots(&after));
}

#[test]
fn the_wire_between_the_pins_comes_back_as_one_net() {
    let after = back(&drawn());
    let find = |name: &str, key: &str| {
        let s = after
            .symbols()
            .find(|s| s.symbol.0 == key && s.pins.iter().any(|x| x.name == name))
            .unwrap();
        Endpoint::pin(
            s.id,
            s.pins.iter().position(|x| x.name == name).unwrap() as u16,
        )
    };
    let (a1, t2, a2) = (
        find("A1", "iec/coils/relay"),
        find("2", "iec/terminals/terminal"),
        find("A2", "iec/coils/relay"),
    );
    let nets = after.netlist();
    let net_of = |e: Endpoint| {
        nets.nets()
            .iter()
            .find(|n| n.endpoints.contains(&e))
            .map(|n| n.id)
    };
    assert!(net_of(a1).is_some());
    assert_eq!(net_of(a1), net_of(t2));
    assert_ne!(net_of(a1), net_of(a2));
}

#[test]
fn the_roles_come_back_too() {
    let after = back(&drawn());
    assert!(
        after
            .symbols()
            .any(|s| matches!(&s.role, SymbolRole::Device { main: true, .. }))
    );
    assert!(
        after
            .symbols()
            .any(|s| matches!(&s.role, SymbolRole::Terminal { terminals } if terminals.len() == 1))
    );
}

/// A cable deleted after the export comes back on the wires it was on, and the
/// preview names it without adding a location the tags already use.
#[test]
fn a_deleted_cable_comes_back_on_its_wires() {
    let mut doc = Document::new(drawn());
    let wire = doc.project().wires().next().unwrap().id;
    let (cable, _) = doc
        .transact("cable", |tx| {
            tx.update::<novo_core::Wire>(wire, |w| w.number = Some("5".into()))?;
            tx.add_device(tag("=A1+FLD-M1"), "Motor")?;
            let core = novo_core::CableCore {
                wire: Some(wire),
                ..novo_core::CableCore::new("1")
            };
            tx.add_cable(tag("=A1-W0"), vec![core, novo_core::CableCore::new("2")])
        })
        .unwrap();
    let text = export_project(doc.project(), &AmlOptions::default()).text;
    doc.transact("delete", |tx| tx.remove(cable)).unwrap();

    let plan = plan_import(doc.project(), &read_aml(&text).unwrap());
    let summary = plan.summary();
    assert!(summary.contains("0 sections or locations"), "{summary}");
    assert!(summary.contains("New: =A1-W0."), "{summary}");
    plan.apply(&mut doc).unwrap();
    let back = doc.project().cables().next().unwrap();
    assert_eq!(back.cores[0].wire, Some(wire));
    assert_eq!(back.cores[1].wire, None);
}

/// A supply cable runs from the supply points to the terminals, where the
/// same number also sits on the wire behind the terminal.
#[test]
fn a_cable_from_supply_points_finds_its_wire_again() {
    let mut doc = Document::new(drawn());
    let (cable_wire, _) = doc
        .transact("supply", |tx| {
            let page = tx.project().pages().next().unwrap().id;
            let strip = tx
                .project()
                .symbols()
                .find(|s| matches!(s.role, SymbolRole::Terminal { .. }))
                .unwrap()
                .id;
            let l1 = tx.add_potential("L1", novo_core::PotentialKind::Line)?;
            let from = tx.place_symbol(
                page,
                "iec/references/interruption",
                Placement::at(Point::new(84.0, 20.0)),
                vec![Pin::new("1", 0.0, 0.0).with_direction(Direction::Down)],
                SymbolRole::PotentialFeed { potential: l1 },
            )?;
            let supply = tx.connect(PinRef::new(from, 0), PinRef::new(strip, 0))?;
            tx.update::<novo_core::Wire>(supply, |w| w.number = Some("1".into()))?;
            let others: Vec<_> = tx
                .project()
                .wires()
                .map(|w| w.id)
                .filter(|w| *w != supply)
                .collect();
            for w in others {
                tx.update::<novo_core::Wire>(w, |w| w.number = Some("1".into()))?;
            }
            Ok(supply)
        })
        .unwrap();
    let (cable, _) = doc
        .transact("cable", |tx| {
            let core = novo_core::CableCore {
                wire: Some(cable_wire),
                ..novo_core::CableCore::new("1")
            };
            tx.add_cable(tag("=A1-W0"), vec![core])
        })
        .unwrap();
    let text = export_project(doc.project(), &AmlOptions::default()).text;
    doc.transact("delete", |tx| tx.remove(cable)).unwrap();
    let plan = plan_import(doc.project(), &read_aml(&text).unwrap());
    plan.apply(&mut doc).unwrap();
    assert_eq!(
        doc.project().cables().next().unwrap().cores[0].wire,
        Some(cable_wire)
    );
}
