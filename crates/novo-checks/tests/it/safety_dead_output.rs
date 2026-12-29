//! A contactor or relay driven by a safety relay with no contact connected in any circuit: the stop
//! switches nothing through it.

use novo_checks::{ProblemKind, check};
use novo_core::*;

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn sym(
    tx: &mut Tx<'_>,
    page: PageId,
    key: &str,
    x: f64,
    y: f64,
    pins: &[&str],
    d: DeviceId,
) -> SymbolId {
    let pins = pins
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
        .collect();
    tx.place_symbol(
        page,
        key,
        Placement::at(Point::new(x, y)),
        pins,
        SymbolRole::Device {
            device: d,
            main: true,
        },
    )
    .unwrap()
}

fn wire(tx: &mut Tx<'_>, a: (SymbolId, u16), b: (SymbolId, u16)) {
    tx.connect(Endpoint::pin(a.0, a.1), Endpoint::pin(b.0, b.1))
        .unwrap();
}

/// How the contact of -K1 is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Contact {
    /// No contact symbol at all.
    None,
    /// Drawn, wired on both sides.
    Wired,
    /// Drawn, wired on neither side.
    Unwired,
    /// Drawn, wired on one side only.
    OneSide,
}

/// Safety relay -K10 with one e-stop, output 13 behind coil -K1 and output 23 behind coil -K2.
/// -K2 always has a wired spare contact; -K1 as asked. `drive` replaces -K2 by a drive pin.
fn project(k1: Contact, drive: bool) -> Project {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let k10 = tx.add_device(tag("-K10"), "Safety relay")?;
            let s1 = tx.add_device(tag("-S1"), "E-stop")?;
            let k1d = tx.add_device(tag("-K1"), "")?;
            let k2d = tx.add_device(tag("-K2"), "")?;
            let t1 = tx.add_device(tag("-X1"), "")?;
            let pins = [
                "A1", "A2", "S11", "S12", "S21", "S22", "S34", "13", "14", "23", "24",
            ];
            let r = sym(tx, page, "iec/safety/relay", 0.0, 0.0, &pins, k10);
            let a = sym(
                tx,
                page,
                "iec/operators/emergency_stop",
                100.0,
                0.0,
                &["1", "2"],
                s1,
            );
            wire(tx, (r, 2), (a, 0));
            wire(tx, (r, 3), (a, 1));
            let c1 = sym(
                tx,
                page,
                "iec/coils/contactor",
                300.0,
                0.0,
                &["A1", "A2"],
                k1d,
            );
            wire(tx, (r, 7), (c1, 0));
            if drive {
                let d = tx.add_device(tag("-U1"), "Drive")?;
                let u = sym(
                    tx,
                    page,
                    "iec/drives/frequency_converter",
                    400.0,
                    0.0,
                    &["STO1", "STO2"],
                    d,
                );
                wire(tx, (r, 9), (u, 0));
            } else {
                let c2 = sym(
                    tx,
                    page,
                    "iec/coils/contactor",
                    400.0,
                    0.0,
                    &["A1", "A2"],
                    k2d,
                );
                wire(tx, (r, 9), (c2, 0));
                let n = sym(
                    tx,
                    page,
                    "iec/contacts/no",
                    400.0,
                    100.0,
                    &["13", "14"],
                    k2d,
                );
                let x1 = sym(
                    tx,
                    page,
                    "iec/terminals/terminal",
                    400.0,
                    200.0,
                    &["1", "2"],
                    t1,
                );
                let x2 = tx.add_device(tag("-X2"), "")?;
                let x2s = sym(
                    tx,
                    page,
                    "iec/terminals/terminal",
                    500.0,
                    200.0,
                    &["1", "2"],
                    x2,
                );
                wire(tx, (n, 0), (x1, 0));
                wire(tx, (n, 1), (x2s, 0));
            }
            if k1 != Contact::None {
                let n = sym(
                    tx,
                    page,
                    "iec/contacts/no",
                    300.0,
                    100.0,
                    &["13", "14"],
                    k1d,
                );
                if k1 != Contact::Unwired {
                    let y1 = tx.add_device(tag("-X3"), "")?;
                    let y1s = sym(
                        tx,
                        page,
                        "iec/terminals/terminal",
                        300.0,
                        200.0,
                        &["1", "2"],
                        y1,
                    );
                    wire(tx, (n, 0), (y1s, 0));
                    if k1 == Contact::Wired {
                        let y2 = tx.add_device(tag("-X4"), "")?;
                        let y2s = sym(
                            tx,
                            page,
                            "iec/terminals/terminal",
                            350.0,
                            200.0,
                            &["1", "2"],
                            y2,
                        );
                        wire(tx, (n, 1), (y2s, 0));
                    }
                }
            }
            Ok(())
        })
        .unwrap();
    project
}

fn dead(p: &Project) -> Vec<novo_checks::Problem> {
    check(p)
        .into_iter()
        .filter(|x| x.kind == ProblemKind::DeadSafetyOutput)
        .collect()
}

#[test]
fn a_coil_with_no_contact_at_all_is_reported_and_jumps_to_the_coil() {
    let found = dead(&project(Contact::None, false));
    assert_eq!(found.len(), 1, "{found:?}");
    let p = &found[0];
    assert!(
        p.message
            .starts_with("-K1 is switched by the safety relay -K10")
    );
    assert!(p.message.contains("switches nothing"));
    assert_eq!(p.at.len(), 1, "the coil symbol");
}

#[test]
fn a_wired_contact_clears_it_even_a_spare_one() {
    assert!(dead(&project(Contact::Wired, false)).is_empty());
}

#[test]
fn a_contact_drawn_but_wired_to_nothing_does_not_count() {
    assert_eq!(dead(&project(Contact::Unwired, false)).len(), 1);
}

#[test]
fn a_contact_wired_on_one_side_only_does_not_count() {
    assert_eq!(dead(&project(Contact::OneSide, false)).len(), 1);
}

#[test]
fn a_safety_output_into_a_drive_input_is_not_reported() {
    // -K1 still has no contact: only -K1 is reported, the drive pin is not a coil.
    let found = dead(&project(Contact::None, true));
    assert_eq!(found.len(), 1);
    assert!(found[0].message.starts_with("-K1 "));
    assert!(dead(&project(Contact::Wired, true)).is_empty());
}

/// A PLC output channel -Q1 behind coil -K1; `failsafe` marks the output device, `contact` draws
/// a wired contact of -K1.
fn plc_project(failsafe: bool, contact: bool) -> Project {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let q = tx.add_device(tag("-Q1"), "F-DO")?;
            let k1 = tx.add_device(tag("-K1"), "")?;
            if failsafe {
                tx.set_property(q, "failsafe", Some(Value::Bool(true)))?;
            }
            let o = sym(tx, page, "iec/plc/digital_output", 0.0, 0.0, &["1"], q);
            let c = sym(
                tx,
                page,
                "iec/coils/contactor",
                100.0,
                0.0,
                &["A1", "A2"],
                k1,
            );
            wire(tx, (o, 0), (c, 0));
            if contact {
                let n = sym(tx, page, "iec/contacts/no", 100.0, 100.0, &["13", "14"], k1);
                let x1 = tx.add_device(tag("-X1"), "")?;
                let x2 = tx.add_device(tag("-X2"), "")?;
                let a = sym(
                    tx,
                    page,
                    "iec/terminals/terminal",
                    100.0,
                    200.0,
                    &["1", "2"],
                    x1,
                );
                let b = sym(
                    tx,
                    page,
                    "iec/terminals/terminal",
                    150.0,
                    200.0,
                    &["1", "2"],
                    x2,
                );
                wire(tx, (n, 0), (a, 0));
                wire(tx, (n, 1), (b, 0));
            }
            Ok(())
        })
        .unwrap();
    project
}

#[test]
fn a_coil_behind_a_failsafe_plc_output_with_no_contact_is_reported() {
    let found = dead(&plc_project(true, false));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .message
            .starts_with("-K1 is switched by the fail-safe output -Q1")
    );
}

#[test]
fn an_output_not_marked_failsafe_is_not_judged() {
    assert!(dead(&plc_project(false, false)).is_empty());
}

#[test]
fn a_failsafe_output_with_a_wired_contact_is_fine() {
    assert!(dead(&plc_project(true, true)).is_empty());
}
