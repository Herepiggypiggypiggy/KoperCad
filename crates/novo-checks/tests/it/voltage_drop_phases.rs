//! Voltage drop on a 400 V system, hand-calculated for single-phase,
//! phase-to-phase and three-phase circuits.
//!
//! Copper at 70 °C is 0.020629 ohm·mm²/m: 100 m of 2.5 mm² is 0.82516 ohm per
//! conductor. At 16 A that is 13.203 V per conductor.
//! * L1-N: 2 x 13.203 = 26.405 V of 230.94 V = 11.43 %
//! * L1-L2: 26.405 V of 400 V = 6.60 %
//! * L1-L2-L3: √3 x 13.203 = 22.868 V of 400 V = 5.72 %

use novo_checks::{ProblemKind, check};
use novo_core::*;

fn drop_message(lines: usize, poles: usize) -> String {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let (_, pots) = tx.add_potential_system(
            "400 V",
            PotentialSet::ThreePhase {
                voltage: 400.0,
                neutral: true,
                pe: true,
                pen: false,
            },
            Some(50.0),
            "",
        )?;
        let q = tx.add_device(DeviceTag::product("Q1"), "")?;
        tx.set_property(q, "rated_current_a", Some(Value::Float(16.0)))?;
        let load = tx.add_device(DeviceTag::product("E1"), "")?;
        let names = |n: usize, prefix: &str| -> Vec<Pin> {
            (0..n)
                .map(|i| Pin::new(format!("{prefix}{}", i + 1), i as f64 * 8.0, 0.0))
                .collect()
        };
        let breaker = tx.place_symbol(
            page,
            "iec/protection/mcb",
            Placement::at(Point::new(0.0, 20.0)),
            names(poles * 2, ""),
            SymbolRole::Device {
                device: q,
                main: true,
            },
        )?;
        tx.update::<SymbolInstance>(breaker, |s| {
            s.pass_through = (0..poles as u16).map(|p| vec![2 * p, 2 * p + 1]).collect();
        })?;
        let heater = tx.place_symbol(
            page,
            "t/heater",
            Placement::at(Point::new(0.0, 60.0)),
            names(lines, "X"),
            SymbolRole::Device {
                device: load,
                main: true,
            },
        )?;
        for p in 0..lines as u16 {
            let feed = tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(f64::from(p) * 8.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed {
                    potential: pots[p as usize],
                },
            )?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(breaker, 2 * p))?;
            let wire = tx.connect(Endpoint::pin(breaker, 2 * p + 1), Endpoint::pin(heater, p))?;
            if p == 0 {
                tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
                tx.set_property(wire, "length_m", Some(100.0.into()))?;
            }
        }
        Ok(())
    })
    .unwrap();
    check(doc.project())
        .into_iter()
        .find(|p| p.kind == ProblemKind::VoltageDrop)
        .map(|p| p.message)
        .expect("a voltage drop problem")
}

#[test]
fn one_phase_is_counted_out_and_back_against_230_volts() {
    let m = drop_message(1, 1);
    assert!(m.contains("11.43 %") && m.contains("of 230.94 V"), "{m}");
}

#[test]
fn phase_to_phase_is_counted_out_and_back_against_400_volts() {
    let m = drop_message(2, 2);
    assert!(m.contains("6.6 %") && m.contains("of 400 V"), "{m}");
}

#[test]
fn three_phase_is_root_three_against_400_volts() {
    let m = drop_message(3, 3);
    assert!(m.contains("5.72 %") && m.contains("of 400 V"), "{m}");
}

/// The motor starter's overload relay is drawn with bridges and its contactor
/// outputs carry no potential: every power wire is still three-phase.
#[test]
fn every_power_wire_of_a_motor_starter_is_three_phase() {
    let mut doc = Document::default();
    novo_tests::motor_starter::motor_starter(&mut doc).unwrap();
    let project = doc.project();
    let netlist = Netlist::build(project);
    let feeds = novo_checks::feeding::Feeds::new(project, &netlist);
    let mains: Vec<_> = project
        .wires()
        .filter(|w| {
            netlist
                .net_of_wire(w)
                .and_then(|n| netlist.net(n).potential())
                .and_then(|p| project.potential(p))
                .is_some_and(|p| p.kind == PotentialKind::Line && p.voltage != Some(230.0))
        })
        .collect();
    assert!(!mains.is_empty());
    for wire in mains {
        // The control circuit (breaker, buttons, coil) is one line and N:
        // the contactor's main poles do not make its coil three-phase.
        let control = netlist
            .net_of_wire(wire)
            .and_then(|n| netlist.net(n).potential())
            .and_then(|p| project.potential(p))
            .is_some_and(|p| p.name == "L");
        assert_eq!(
            feeds.lines(wire),
            Some(if control { 1 } else { 3 }),
            "{wire:?}"
        );
    }
}
