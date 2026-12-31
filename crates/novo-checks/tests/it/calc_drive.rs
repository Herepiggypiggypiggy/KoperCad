//! The cable on a frequency converter's output, against figures worked out by
//! hand: 4.7 A over 200 m of 1.5 mm2 copper at 400 V three-phase.

use novo_checks::calc::circuit::Status;
use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{CalcSheet, StarterChoice, calc_sheet};
use novo_core::*;

fn drive_and_motor(output_a: f64, length: f64) -> (Document, DeviceId, DeviceId) {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            tx.set_info(|info| {
                info.properties
                    .insert("supply.short_circuit_ka".into(), 10.0.into());
            })?;
            let page = tx.add_page("1")?;
            let pins = |names: &[&str], y: f64| {
                names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 5.0, y))
                    .collect::<Vec<_>>()
            };
            let u = tx.add_device(DeviceTag::parse("-U1").unwrap(), "Drive")?;
            let m = tx.add_device(DeviceTag::parse("-M1").unwrap(), "Motor")?;
            tx.set_property(u, "rated_current_a", Some(output_a.into()))?;
            tx.set_property(m, "rated_current_a", Some(4.7.into()))?;
            let place = |tx: &mut Tx<'_>, key: &str, y: f64, pins, device| {
                tx.place_symbol(
                    page,
                    key,
                    Placement::at(Point::new(50.0, y)),
                    pins,
                    SymbolRole::Device { device, main: true },
                )
            };
            let us = place(
                tx,
                "iec/drives/frequency_converter",
                40.0,
                pins(&["L1", "L2", "L3", "U", "V", "W"], 0.0),
                u,
            )?;
            let ms = place(
                tx,
                "iec/motors/motor_3phase",
                90.0,
                pins(&["U1", "V1", "W1"], 0.0),
                m,
            )?;
            for i in 0..3u16 {
                let w = tx.connect(Endpoint::pin(us, 3 + i), Endpoint::pin(ms, i))?;
                tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
                tx.set_property(w, "length_m", Some(length.into()))?;
            }
            Ok((u, m))
        })
        .unwrap();
    (doc, ids.0, ids.1)
}

fn sheet(doc: &Document) -> CalcSheet {
    calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    )
}

#[test]
fn the_motor_cable_is_judged_as_its_own_circuit() {
    let (doc, drive, motor) = drive_and_motor(5.8, 200.0);
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == drive).unwrap();
    assert!(c.tag.ends_with("U1 motor output"), "{}", c.tag);
    let report = c.report.as_ref().expect("judged");
    let current = report
        .rows
        .iter()
        .find(|r| r.title == "Cable current")
        .unwrap();
    assert_eq!(current.status, Status::Pass, "{}", current.text);
    // By hand: copper at 70 degC 0.02063 ohm mm2/m, cos phi 1, so the reactance
    // adds nothing: sqrt(3) * 4.7 A * 200 m * 0.02063 / 1.5 mm2 = 22.39 V,
    // 5.60 % of 400 V.
    let drop = report
        .rows
        .iter()
        .find(|r| r.title == "Voltage drop")
        .unwrap();
    let percent = drop.value.unwrap();
    assert!((percent - 5.60).abs() < 0.02, "{percent} {}", drop.text);
    // Over the 5 % limit; 2.5 mm2 gives 3.36 %.
    assert_eq!(drop.status, Status::Fail);
    assert_eq!(c.smallest_section_mm2, Some(Some(2.5)));
    let starter = s.starters.iter().find(|s| s.motor == motor).unwrap();
    assert!(starter.result.is_none() && starter.missing.is_empty());
    assert!(starter.notes[0].contains("-U1"), "{:?}", starter.notes);
}

#[test]
fn a_drive_that_can_give_more_than_the_cable_carries_is_not_passed() {
    let (doc, drive, _) = drive_and_motor(30.0, 20.0);
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == drive).unwrap();
    let report = c.report.as_ref().unwrap();
    assert_eq!(
        report.rows[0].status,
        Status::Unknown,
        "{}",
        report.rows[0].text
    );
    let (doc, drive, _) = drive_and_motor(4.0, 20.0);
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == drive).unwrap();
    assert_eq!(c.report.as_ref().unwrap().rows[0].status, Status::Fail);
}

/// A stated star-delta on a motor the drive starts is warned about, and Drive
/// is the method judged.
#[test]
fn a_drive_fed_motor_starts_by_the_drive() {
    let (mut doc, _, motor) = drive_and_motor(5.8, 20.0);
    let s = sheet(&doc);
    let start = s.starters.iter().find(|s| s.motor == motor).unwrap();
    let start = start.starting.as_ref().unwrap();
    assert_eq!(start.chosen.method.key(), "drive");
    assert!(warnings(&doc).is_empty(), "{:?}", warnings(&doc));

    doc.transact("Star-delta", |tx| {
        tx.set_property(motor, "start_method", Some("star-delta".into()))
    })
    .unwrap();
    let s = sheet(&doc);
    let start = s.starters.iter().find(|s| s.motor == motor).unwrap();
    assert_eq!(
        start.starting.as_ref().unwrap().chosen.method.key(),
        "drive"
    );
    let found = warnings(&doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("-U1") && found[0].contains("star-delta"),
        "{found:?}"
    );
}

/// A breaker feeding the motor beside the drive (a bypass) leaves the stated
/// method standing. One between the drive and the motor, or wired to nothing,
/// does not.
#[test]
fn only_a_bypass_beside_the_drive_keeps_the_stated_method() {
    for wiring in ["bypass", "on the output", "unwired"] {
        let (mut doc, drive, motor) = drive_and_motor(5.8, 20.0);
        let us = doc.project().symbols_of_device(drive)[0].id;
        let ms = doc.project().symbols_of_device(motor)[0].id;
        let wires: Vec<WireId> = doc.project().wires().map(|w| w.id).collect();
        let page = doc.project().pages().next().unwrap().id;
        doc.transact("Breaker", |tx| {
            let device = tx.add_device(DeviceTag::parse("-Q1").unwrap(), "Breaker")?;
            let pins = ["1", "2", "3", "4", "5", "6"]
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, i as f64 * 5.0, 0.0))
                .collect();
            let q = tx.place_symbol(
                page,
                "iec/protection/mcb_3p",
                Placement::at(Point::new(120.0, 40.0)),
                pins,
                SymbolRole::Device { device, main: true },
            )?;
            tx.set_property(motor, "start_method", Some("star-delta".into()))?;
            if wiring == "on the output" {
                for wire in &wires {
                    tx.remove(*wire)?;
                }
            }
            for i in 0..3u16 {
                if wiring == "on the output" {
                    tx.connect(Endpoint::pin(us, 3 + i), Endpoint::pin(q, 2 * i))?;
                }
                if wiring != "unwired" {
                    tx.connect(Endpoint::pin(q, 2 * i + 1), Endpoint::pin(ms, i))?;
                }
            }
            Ok(())
        })
        .unwrap();
        let found = warnings(&doc);
        assert_eq!(found.is_empty(), wiring == "bypass", "{wiring}: {found:?}");
    }
}

fn warnings(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.message.contains("fed by the drive"))
        .map(|p| p.message)
        .collect()
}

#[test]
fn the_report_of_a_drive_output_says_what_is_not_stated_and_gives_each_rule() {
    let (mut doc, drive, _) = drive_and_motor(5.8, 20.0);
    doc.transact("No rating", |tx| {
        tx.set_property(drive, "rated_current_a", None)
    })
    .unwrap();
    let s = sheet(&doc);
    let text = novo_checks::calc_report::calculation_report(&s);
    assert!(text.contains("| Device rating In | not stated |"), "{text}");
    assert!(text.contains("| Cable rating Iz |"), "{text}");
    // A drive output has no short-circuit levels: no heading over nothing.
    let drive_part = text
        .split("\n## Circuit ")
        .find(|part| part.contains("| Device rating In | not stated |"))
        .unwrap();
    assert!(
        !drive_part.contains("Short-circuit currents"),
        "{drive_part}"
    );
    for c in s.circuits.iter().filter_map(|c| c.report.as_ref()) {
        for row in &c.rows {
            assert!(
                !novo_checks::calc_report::formula(row.title).is_empty(),
                "no formula for {}",
                row.title
            );
            assert!(
                !novo_checks::calc_view::clause(row.title).is_empty(),
                "no clause for {}",
                row.title
            );
        }
    }
}
