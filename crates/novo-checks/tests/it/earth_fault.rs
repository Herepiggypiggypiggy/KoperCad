//! Worked cases for the earth fault loop study and the RCD rules: a B16
//! socket circuit on 2.5 mm² with a 0.35 ohm supply, checked by hand.
//!
//! Copper at 70 °C is 0.020629 ohm·mm²/m, so line plus protective conductor
//! of 2.5 mm² add 16.5 milliohm per metre: 20 m give Zs = 0.68 ohm
//! (0.35 + 0.33) and, with c = 0.95 at 230 V, 321 A. 250 m give 4.48 ohm and
//! 49 A, below the 80 A that trips a B16 at once.

use novo_checks::calc::circuit::Status;
use novo_checks::protection::earth_fault::{EarthFault, Earthing, max_disconnection_time, study};
use novo_checks::{ProblemKind, Severity, check};
use novo_core::*;

struct Board {
    doc: Document,
    q: DeviceId,
    rcd: Option<DeviceId>,
    socket: DeviceId,
}

fn pins(names: &[&str]) -> Vec<Pin> {
    names
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
        .collect()
}

fn put(
    tx: &mut Tx<'_>,
    page: PageId,
    key: &str,
    y: f64,
    names: &[&str],
    groups: &[[u16; 2]],
    device: DeviceId,
) -> SymbolId {
    let id = tx
        .place_symbol(
            page,
            key,
            Placement::at(Point::new(0.0, y)),
            pins(names),
            SymbolRole::Device { device, main: true },
        )
        .unwrap();
    if !groups.is_empty() {
        tx.update::<SymbolInstance>(id, |s| {
            s.pass_through = groups.iter().map(|g| g.to_vec()).collect();
        })
        .unwrap();
    }
    id
}

fn cable(tx: &mut Tx<'_>, from: Endpoint, to: Endpoint, length: f64) -> Result<()> {
    let wire = tx.connect(from, to)?;
    tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
    tx.set_property(wire, "length_m", Some(length.into()))
}

/// Supply - B16 `-Q1` - (30 mA RCD) - `lengths` of 2.5 mm², one socket outlet
/// at the end of each (daisy chained).
fn board(lengths: &[f64], rcd: bool) -> Board {
    let mut doc = Document::default();
    let (q, rcd_id, socket) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let (_, pots) = tx.add_potential_system(
                "230 V",
                PotentialSet::ThreePhase {
                    voltage: 400.0,
                    neutral: true,
                    pe: true,
                    pen: false,
                },
                Some(50.0),
                "",
            )?;
            tx.set_info(|i| {
                i.properties.insert("supply.ze_ohm".into(), 0.35.into());
            })?;
            let q = tx.add_device(DeviceTag::product("Q1"), "")?;
            tx.set_property(q, "rated_current_a", Some(Value::Float(16.0)))?;
            tx.set_property(q, "trip_curve", Some(Value::Text("B".into())))?;
            let q_sym = put(
                tx,
                page,
                "iec/protection/mcb_1p",
                0.0,
                &["1", "2"],
                &[[0, 1]],
                q,
            );
            let feed = tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(0.0, -20.0)),
                pins(&["1"]),
                SymbolRole::PotentialFeed { potential: pots[0] },
            )?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(q_sym, 0))?;
            let mut at = Endpoint::pin(q_sym, 1);
            let rcd_id = if rcd {
                let r = tx.add_device(DeviceTag::product("Q2"), "")?;
                tx.set_property(r, "rcd_ma", Some(Value::Float(30.0)))?;
                let r_sym = put(
                    tx,
                    page,
                    "iec/protection/rcd_2p",
                    20.0,
                    &["1", "2"],
                    &[[0, 1]],
                    r,
                );
                tx.connect(at, Endpoint::pin(r_sym, 0))?;
                at = Endpoint::pin(r_sym, 1);
                Some(r)
            } else {
                None
            };
            let mut socket = None;
            for (i, &length) in lengths.iter().enumerate() {
                let d = tx.add_device(DeviceTag::product(format!("X{}", i + 1)), "")?;
                let s = put(
                    tx,
                    page,
                    "iec/terminals/socket_outlet",
                    40.0 + i as f64 * 20.0,
                    &["L", "N", "PE"],
                    &[],
                    d,
                );
                cable(tx, at, Endpoint::pin(s, 0), length)?;
                at = Endpoint::pin(s, 0);
                socket = Some(d);
            }
            Ok((q, rcd_id, socket.unwrap()))
        })
        .unwrap()
        .0;
    Board {
        doc,
        q,
        rcd: rcd_id,
        socket,
    }
}

impl Board {
    fn circuit(&self) -> EarthFault {
        let netlist = Netlist::build(self.doc.project());
        study(self.doc.project(), &netlist)
            .into_iter()
            .find(|c| c.device == self.q)
            .expect("a circuit behind -Q1")
    }

    fn info(&mut self, key: &str, value: Value) {
        let key = key.to_owned();
        self.doc
            .transact("Info", |tx| {
                tx.set_info(|i| {
                    i.properties.insert(key, value);
                })
            })
            .unwrap();
    }

    fn set(&mut self, device: DeviceId, key: &str, value: Value) {
        self.doc
            .transact("Set", |tx| tx.set_property(device, key, Some(value)))
            .unwrap();
    }

    fn problems(&self, kind: ProblemKind) -> Vec<novo_checks::Problem> {
        check(self.doc.project())
            .into_iter()
            .filter(|p| p.kind == kind)
            .collect()
    }
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn table_41_1_by_earthing_and_voltage() {
    assert_eq!(max_disconnection_time(Earthing::Tn, 230.0, true), 0.4);
    assert_eq!(max_disconnection_time(Earthing::Tt, 230.0, true), 0.2);
    assert_eq!(max_disconnection_time(Earthing::Tn, 400.0, true), 0.2);
    assert_eq!(max_disconnection_time(Earthing::Tt, 400.0, true), 0.07);
    assert_eq!(max_disconnection_time(Earthing::Tn, 230.0, false), 5.0);
    assert_eq!(max_disconnection_time(Earthing::Tt, 230.0, false), 1.0);
}

#[test]
fn twenty_metres_give_the_hand_calculated_loop() {
    let c = board(&[20.0], false).circuit();
    assert_eq!(c.u0, 230.0);
    assert!(c.final_circuit && c.has_sockets);
    assert_eq!(c.length_m, Some(20.0));
    assert!(close(c.zs_ohm.unwrap(), 0.68, 0.005), "{:?}", c.zs_ohm);
    assert!(close(c.ik_a.unwrap(), 321.3, 1.5), "{:?}", c.ik_a);
    assert_eq!(c.status, Status::Pass, "{}", c.text);
    assert_eq!(c.limit_s, 0.4);
}

#[test]
fn daisy_chained_outlets_add_up_to_the_farthest_one() {
    let c = board(&[10.0, 10.0], false).circuit();
    assert_eq!(c.length_m, Some(20.0));
    assert!(close(c.zs_ohm.unwrap(), 0.68, 0.005), "{:?}", c.zs_ohm);
}

#[test]
fn a_long_circuit_fails_until_an_rcd_is_put_in() {
    let b = board(&[250.0], false);
    let c = b.circuit();
    assert!(close(c.zs_ohm.unwrap(), 4.48, 0.02), "{:?}", c.zs_ohm);
    assert_eq!(c.status, Status::Fail, "{}", c.text);
    let found = b.problems(ProblemKind::DisconnectionTime);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0]
            .message
            .starts_with("-Q1 may trip too late on an earth fault"),
        "{}",
        found[0].message
    );

    let b = board(&[250.0], true);
    let c = b.circuit();
    assert_eq!(c.status, Status::Pass, "{}", c.text);
    assert_eq!(c.cleared_by.as_deref(), Some("-Q2"));
    assert!(b.problems(ProblemKind::DisconnectionTime).is_empty());
}

#[test]
fn a_typed_circuit_length_replaces_the_wires() {
    let mut b = board(&[20.0], false);
    b.set(b.q, "circuit_length_m", 250.0.into());
    let c = b.circuit();
    assert_eq!(c.length_m, Some(250.0));
    assert_eq!(c.status, Status::Fail, "{}", c.text);
}

#[test]
fn missing_data_is_unknown_and_quiet() {
    let mut b = board(&[20.0], false);
    b.doc
        .transact("No length", |tx| {
            let ids: Vec<WireId> = tx.project().wires().map(|w| w.id).collect();
            for id in ids {
                tx.set_property(id, "length_m", None)?;
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(b.circuit().status, Status::Unknown);
    assert!(b.problems(ProblemKind::DisconnectionTime).is_empty());
}

#[test]
fn tt_needs_an_rcd_and_a_good_enough_electrode() {
    let mut b = board(&[20.0], false);
    b.info("plant.earthing", Value::Text("TT".into()));
    assert_eq!(b.circuit().status, Status::Unknown);
    b.info("plant.earth_electrode_ohm", 100.0.into());
    let c = b.circuit();
    assert_eq!(c.status, Status::Fail, "{}", c.text);

    let mut b = board(&[20.0], true);
    b.info("plant.earthing", Value::Text("TT".into()));
    b.info("plant.earth_electrode_ohm", 100.0.into());
    // 100 ohm x 30 mA = 3 V, 2.3 A of fault current.
    let c = b.circuit();
    assert_eq!(c.status, Status::Pass, "{}", c.text);
    assert_eq!(c.limit_s, 0.2);
    assert!(close(c.ik_a.unwrap(), 2.3, 0.01));
    // Above 166 ohm is never allowed, whatever the RCD.
    b.info("plant.earth_electrode_ohm", 200.0.into());
    assert_eq!(b.circuit().status, Status::Fail);
    // 100 ohm with a 1 A device: 100 V, above the 50 V limit.
    b.info("plant.earth_electrode_ohm", 100.0.into());
    b.set(b.rcd.unwrap(), "rcd_ma", 1000.0.into());
    let c = b.circuit();
    assert_eq!(c.status, Status::Fail, "{}", c.text);
    assert!(c.text.contains("100 V"), "{}", c.text);
}

#[test]
fn a_dwelling_socket_circuit_needs_a_30_ma_rcd() {
    let mut b = board(&[20.0], false);
    assert!(b.problems(ProblemKind::ResidualCurrent).is_empty());
    b.info("building.function", Value::Text("dwelling".into()));
    let found = b.problems(ProblemKind::ResidualCurrent);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Error);
    let mut with = board(&[20.0], true);
    with.info("building.function", Value::Text("dwelling".into()));
    assert!(with.problems(ProblemKind::ResidualCurrent).is_empty());
}

#[test]
fn leakage_above_a_third_of_the_rating_warns() {
    let mut b = board(&[20.0], true);
    b.set(b.socket, "leakage_ma", 9.0.into());
    assert!(b.problems(ProblemKind::ResidualCurrent).is_empty());
    b.set(b.socket, "leakage_ma", 12.0.into());
    let found = b.problems(ProblemKind::ResidualCurrent);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert!(found[0].message.contains("12 mA"), "{}", found[0].message);
}

#[test]
fn it_judges_the_first_and_the_second_fault() {
    let mut b = board(&[20.0], false);
    b.info("plant.earthing", Value::Text("IT".into()));
    // Second fault: half of 321 A still trips the B16 (80 A) at once, but
    // without first-fault data the circuit stays unknown.
    let c = b.circuit();
    assert!(close(c.ik_a.unwrap(), 160.6, 1.0), "{:?}", c.ik_a);
    assert_eq!(c.status, Status::Unknown, "{}", c.text);
    b.info("plant.earth_electrode_ohm", 100.0.into());
    b.info("plant.it_first_fault_ma", 20.0.into());
    let c = b.circuit();
    assert_eq!(c.status, Status::Pass, "{}", c.text);
    assert!(c.text.contains("2 V"), "{}", c.text);
    // 100 ohm x 600 mA = 60 V.
    b.info("plant.it_first_fault_ma", 600.0.into());
    assert_eq!(b.circuit().status, Status::Fail);
    // 100 m: Zs 2.0 ohm, 109 A, half is 55 A: below 80 A.
    let mut b = board(&[100.0], false);
    b.info("plant.earthing", Value::Text("IT".into()));
    let c = b.circuit();
    assert_eq!(c.status, Status::Fail, "{}", c.text);
}

#[test]
fn the_live_view_drives_an_earth_fault_through_the_calculated_loop() {
    use novo_checks::protection::live::Bench;
    let b = board(&[250.0], false);
    let netlist = Netlist::build(b.doc.project());
    let bench = Bench::read(b.doc.project(), &netlist);
    let c = b.circuit();
    let socket = *c
        .points
        .iter()
        .find(|p| {
            matches!(p, Endpoint::Pin { symbol, .. }
                if b.doc.project().symbol(*symbol).unwrap().symbol.0.contains("socket"))
        })
        .unwrap();
    let ohm = bench.loops[&socket];
    assert!(close(230.0 / ohm, c.ik_a.unwrap(), 0.01), "{ohm}");
}

/// 10 m to a terminal, 10 m on from it: the loop runs through both cables.
#[test]
fn a_terminal_in_the_run_does_not_hide_the_cable_before_it() {
    let mut b = board(&[20.0], false);
    b.doc
        .transact("Terminal", |tx| {
            let page = tx.project().pages().next().expect("page").id;
            let socket = tx
                .project()
                .symbols()
                .find(|s| s.symbol.0.ends_with("socket_outlet"))
                .expect("outlet")
                .id;
            let wire = tx
                .project()
                .wires_at(Endpoint::pin(socket, 0))
                .next()
                .expect("cable");
            let w = tx.project().wire(wire).expect("wire").clone();
            let supply = if w.from == Endpoint::pin(socket, 0) {
                w.to
            } else {
                w.from
            };
            tx.remove(wire)?;
            let strip = tx.add_terminal_strip(DeviceTag::product("X9"))?;
            let terminal = tx.add_terminal(strip, "1")?;
            let t = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(40.0, 40.0)),
                pins(&["1", "2"]),
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            )?;
            tx.update::<SymbolInstance>(t, |s| s.bridges = vec![vec![0, 1]])?;
            cable(tx, supply, Endpoint::pin(t, 0), 10.0)?;
            cable(tx, Endpoint::pin(t, 1), Endpoint::pin(socket, 0), 10.0)
        })
        .unwrap();
    let c = b.circuit();
    assert_eq!(c.length_m, Some(20.0), "{}", c.text);
    assert!(close(c.zs_ohm.unwrap(), 0.68, 0.005), "{:?}", c.zs_ohm);
}

/// A board drawn with potentials: the supply L1, a junction naming it
/// `L1.1` behind the group RCD (or straight through without one), and on
/// another sheet B16 `-Q1` drawn from `L1.1`. `-Q3` hangs from the supply
/// itself, beside the RCD.
fn potential_board(rcd: bool) -> Document {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let other = tx.add_page("2")?;
        let (_, pots) = tx.add_potential_system(
            "230 V",
            PotentialSet::ThreePhase {
                voltage: 400.0,
                neutral: true,
                pe: true,
                pen: false,
            },
            Some(50.0),
            "",
        )?;
        let after = tx.add_potential("L1.1", PotentialKind::Line)?;
        tx.set_info(|i| {
            i.properties.insert("supply.ze_ohm".into(), 0.35.into());
            i.properties
                .insert("plant.earthing".into(), Value::Text("TT".into()));
            i.properties
                .insert("plant.earth_electrode_ohm".into(), 30.0.into());
        })?;
        let feed = |tx: &mut Tx<'_>, page, x: f64, potential| {
            tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(x, -20.0)),
                pins(&["1"]),
                SymbolRole::PotentialFeed { potential },
            )
        };
        let supply = feed(tx, page, 0.0, pots[0])?;
        let junction = tx.add_junction(page, Point::new(0.0, 40.0))?;
        let out = if rcd {
            let r = tx.add_device(DeviceTag::product("F101"), "")?;
            tx.set_property(r, "rcd_ma", Some(Value::Float(30.0)))?;
            let s = put(
                tx,
                page,
                "iec/protection/rcd_2p",
                20.0,
                &["1", "2"],
                &[[0, 1]],
                r,
            );
            tx.connect(Endpoint::pin(supply, 0), Endpoint::pin(s, 0))?;
            Endpoint::pin(s, 1)
        } else {
            Endpoint::pin(supply, 0)
        };
        let named = tx.connect(out, Endpoint::junction(junction))?;
        tx.update::<Wire>(named, |w| w.potential = Some(after))?;
        for (name, sheet, potential) in [("Q1", other, after), ("Q3", page, pots[0])] {
            let q = tx.add_device(DeviceTag::product(name), "")?;
            tx.set_property(q, "rated_current_a", Some(Value::Float(16.0)))?;
            tx.set_property(q, "trip_curve", Some(Value::Text("B".into())))?;
            let x = if name == "Q1" { 40.0 } else { 80.0 };
            let f = feed(tx, sheet, x, potential)?;
            let q_sym = put(
                tx,
                sheet,
                "iec/protection/mcb_1p",
                x,
                &["1", "2"],
                &[[0, 1]],
                q,
            );
            tx.connect(Endpoint::pin(f, 0), Endpoint::pin(q_sym, 0))?;
            let d = tx.add_device(DeviceTag::product(format!("X{name}")), "")?;
            let s = put(
                tx,
                sheet,
                "iec/terminals/socket_outlet",
                x + 100.0,
                &["L", "N", "PE"],
                &[],
                d,
            );
            cable(tx, Endpoint::pin(q_sym, 1), Endpoint::pin(s, 0), 20.0)?;
        }
        Ok(())
    })
    .unwrap();
    doc
}

#[test]
fn a_group_rcd_is_followed_through_the_potential_it_feeds() {
    for with_rcd in [true, false] {
        let doc = potential_board(with_rcd);
        let project = doc.project();
        let circuits = study(project, &project.netlist());
        let circuit = |tag: &str| circuits.iter().find(|c| c.tag == tag).unwrap();
        let behind = circuit("-Q1");
        assert_eq!(behind.protected_by_rcd(30.0), with_rcd, "{}", behind.text);
        assert_eq!(
            behind.status,
            if with_rcd { Status::Pass } else { Status::Fail },
            "{}",
            behind.text
        );
        // The circuit beside the RCD is not behind it.
        assert!(circuit("-Q3").rcds.is_empty(), "{with_rcd}");
    }
}

#[test]
fn a_breaker_on_an_extra_low_voltage_potential_is_not_judged() {
    let mut b = board(&[20.0], false);
    assert_eq!(b.circuit().tag, "-Q1");
    b.doc
        .transact("48 V", |tx| {
            let supply: Vec<_> = tx.project().potentials().map(|p| p.id).collect();
            for id in supply {
                tx.update::<Potential>(id, |p| p.voltage = Some(48.0))?;
            }
            Ok(())
        })
        .unwrap();
    let project = b.doc.project();
    assert!(study(project, &project.netlist()).is_empty());
}

/// Walk B PW-B-170: the device's own auxiliary contact switches a control
/// circuit. Its wires are not part of the circuit the device protects.
#[test]
fn an_auxiliary_contact_of_the_device_does_not_lengthen_the_loop() {
    let mut b = board(&[20.0], false);
    let before = b.circuit().ik_a.unwrap();
    let q = b.q;
    b.doc
        .transact("Aux", |tx| {
            let page = tx.add_page("2")?;
            let aux = tx.place_symbol(
                page,
                "iec/contacts/normally_closed",
                Placement::at(Point::new(0.0, 0.0)),
                pins(&["11", "12"]),
                SymbolRole::Device {
                    device: q,
                    main: false,
                },
            )?;
            let k = tx.add_device(DeviceTag::product("K9"), "")?;
            let coil = put(tx, page, "iec/coils/coil", 40.0, &["A1", "A2"], &[], k);
            cable(tx, Endpoint::pin(aux, 1), Endpoint::pin(coil, 0), 500.0)
        })
        .unwrap();
    let after = b.circuit().ik_a.unwrap();
    assert!(close(before, after, 0.01), "{before} A became {after} A");
}

/// A catalogue motor breaker states a setting range and no rated current. Its
/// circuit is judged all the same: leaving it out made the Issues list name
/// one breaker of three.
#[test]
fn a_breaker_that_states_only_a_setting_range_is_still_judged() {
    let mut b = board(&[20.0], false);
    let q = b.q;
    b.doc
        .transact("Setting range only", |tx| {
            tx.set_property(q, "rated_current_a", None)?;
            tx.set_property(q, "setting_min_a", Some(Value::Float(11.0)))?;
            tx.set_property(q, "setting_max_a", Some(Value::Float(16.0)))
        })
        .unwrap();
    b.info("plant.earthing", Value::Text("IT".into()));
    b.info("plant.earth_electrode_ohm", 1000.0.into());
    b.info("plant.it_first_fault_ma", 70.0.into());
    let c = b.circuit();
    assert_eq!(c.rated_a, 16.0, "the top of the setting range");
    assert_eq!(c.status, Status::Fail, "{}", c.text);
    let found = b.problems(ProblemKind::DisconnectionTime);
    assert_eq!(found.len(), 1, "{found:#?}");
    let detail = found[0].detail.as_deref().unwrap_or_default();
    assert!(detail.contains("top of the setting range"), "{detail}");
}

/// A device with no rating at all cannot be judged, and says so with what to
/// fill in: silence reads as a pass.
#[test]
fn a_breaker_without_any_rating_is_listed_as_not_checked() {
    let mut b = board(&[20.0], false);
    let q = b.q;
    b.doc
        .transact("No rating", |tx| {
            tx.set_property(q, "rated_current_a", None)
        })
        .unwrap();
    let found = b.problems(ProblemKind::NotChecked);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Info);
    assert_eq!(
        found[0].message,
        "1 device not checked for earth fault, cable rating and selectivity: rated current missing"
    );
    let detail = found[0].detail.as_deref().unwrap_or_default();
    assert!(detail.contains("Enter Rated current"), "{detail}");
}

/// A circuit the earth fault study cannot judge is listed with its reason.
#[test]
fn an_unknown_loop_is_listed_as_not_checked() {
    let mut b = board(&[20.0], false);
    assert!(
        b.problems(ProblemKind::NotChecked)
            .iter()
            .all(|p| !p.message.contains("earth fault"))
    );
    b.doc
        .transact("No length", |tx| {
            let ids: Vec<WireId> = tx.project().wires().map(|w| w.id).collect();
            for id in ids {
                tx.set_property(id, "length_m", None)?;
            }
            Ok(())
        })
        .unwrap();
    let found = b.problems(ProblemKind::NotChecked);
    assert!(
        found.iter().any(|p| p.message.contains("earth fault")),
        "{found:#?}"
    );
}
