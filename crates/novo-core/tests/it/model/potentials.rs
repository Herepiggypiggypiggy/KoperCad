//! Part of the former single-file `model.rs`; no behaviour change.

use super::*;

#[test]
fn potentials_pass_through_switched_poles() {
    let mut doc = Document::default();
    let ((l1, feed, q1, k1, k1_coil, motor), _) = doc
        .transact("Main circuit", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let feed = tx.place_symbol(
                page,
                "iec/connectivity/potential_feed",
                at(0.0, 0.0),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: l1 },
            )?;
            // Breaker -Q1 and contactor contact -K1: switched poles.
            let mut q1 = None;
            let mut k1 = None;
            for (key, y, slot) in [
                ("iec/protection/mcb", 20.0, &mut q1),
                ("iec/contacts/main", 50.0, &mut k1),
            ] {
                let id =
                    tx.place_symbol(page, key, at(0.0, y), two_pins(), SymbolRole::Unassigned)?;
                tx.update::<SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])?;
                *slot = Some(id);
            }
            let (q1, k1) = (q1.unwrap(), k1.unwrap());
            // A coil ends the potential.
            let k1_coil = tx.place_symbol(
                page,
                "iec/coils/relay",
                at(40.0, 0.0),
                two_pins(),
                SymbolRole::Unassigned,
            )?;
            let motor = tx.place_symbol(
                page,
                "iec/motors/ac3",
                at(0.0, 80.0),
                two_pins(),
                SymbolRole::Unassigned,
            )?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(q1, 0))?;
            tx.connect(Endpoint::pin(q1, 1), Endpoint::pin(k1, 0))?;
            tx.connect(Endpoint::pin(k1, 1), Endpoint::pin(motor, 0))?;
            tx.connect(Endpoint::pin(q1, 1), Endpoint::pin(k1_coil, 0))?;
            Ok((l1, feed, q1, k1, k1_coil, motor))
        })
        .unwrap();
    let net = doc.project().netlist();
    // L1 reaches the motor through the breaker and the open contact...
    assert_eq!(net.potential_of(Endpoint::pin(motor, 0)), Some(l1));
    assert_eq!(net.potential_of(Endpoint::pin(k1_coil, 0)), Some(l1));
    // ...but the poles are not connected, and coils and motors end it.
    assert!(!net.connected(Endpoint::pin(q1, 0), Endpoint::pin(q1, 1)));
    assert!(!net.connected(Endpoint::pin(k1, 0), Endpoint::pin(k1, 1)));
    assert_eq!(net.potential_of(Endpoint::pin(k1_coil, 1)), None);
    assert_eq!(net.potential_of(Endpoint::pin(motor, 1)), None);
    // Only the feed's own net defines L1.
    let motor_net = net.net(net.net_of(Endpoint::pin(motor, 0)).unwrap());
    assert!(motor_net.defined.is_empty());
    let feed_net = net.net(net.net_of(Endpoint::pin(feed, 0)).unwrap());
    assert_eq!(feed_net.defined, vec![l1]);

    // Pass-through groups must name existing pins and survive JSON.
    let err = doc
        .transact("x", |tx| {
            tx.update::<SymbolInstance>(k1, |s| s.pass_through = vec![vec![0, 7]])
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::InvalidPin { pin: 7, .. }));
    let loaded = Project::from_json(&doc.project().to_json()).unwrap();
    assert_eq!(loaded.symbol(k1).unwrap().pass_through, vec![vec![0, 1]]);
}

#[test]
fn changeover_keeps_break_and_make_potentials_apart() {
    // Pins: 0 common, 1 break (NC), 2 make (NO), one group per contact path.
    let groups = vec![vec![0, 1], vec![0, 2]];
    {
        let mut doc = Document::default();
        let ((l1, l2, n, contact, second), _) = doc
            .transact("Changeover", |tx| {
                let page = tx.add_page("1")?;
                let feed = |tx: &mut Tx<'_>, name: &str, x: f64| {
                    let potential = tx.add_potential(name, PotentialKind::Line)?;
                    let symbol = tx.place_symbol(
                        page,
                        "iec/connectivity/potential_feed",
                        at(x, 0.0),
                        vec![Pin::new("1", 0.0, 0.0)],
                        SymbolRole::PotentialFeed { potential },
                    )?;
                    Ok::<_, ModelError>((potential, symbol))
                };
                let (l1, l1_feed) = feed(tx, "L1", 0.0)?;
                let (l2, l2_feed) = feed(tx, "L2", 20.0)?;
                let (n, n_feed) = feed(tx, "N", 40.0)?;
                let changeover_pins = || {
                    vec![
                        Pin::new("11", 0.0, 0.0),
                        Pin::new("12", -5.0, 10.0),
                        Pin::new("14", 5.0, 10.0),
                    ]
                };
                let contact = tx.place_symbol(
                    page,
                    "iec/contacts/changeover",
                    at(10.0, 30.0),
                    changeover_pins(),
                    SymbolRole::Unassigned,
                )?;
                // A second changeover fed from its common.
                let second = tx.place_symbol(
                    page,
                    "iec/contacts/changeover",
                    at(40.0, 30.0),
                    changeover_pins(),
                    SymbolRole::Unassigned,
                )?;
                for symbol in [contact, second] {
                    tx.update::<SymbolInstance>(symbol, |s| s.pass_through = groups.clone())?;
                }
                tx.connect(Endpoint::pin(l1_feed, 0), Endpoint::pin(contact, 1))?;
                tx.connect(Endpoint::pin(l2_feed, 0), Endpoint::pin(contact, 2))?;
                tx.connect(Endpoint::pin(n_feed, 0), Endpoint::pin(second, 0))?;
                Ok((l1, l2, n, contact, second))
            })
            .unwrap();
        let net = doc.project().netlist();
        let potentials = |symbol, pin| {
            net.net(net.net_of(Endpoint::pin(symbol, pin)).unwrap())
                .potentials
                .clone()
        };
        assert_eq!(potentials(contact, 1), vec![l1]);
        assert_eq!(potentials(contact, 2), vec![l2]);
        // The common is switched between both sides: information, not a short,
        // and the feeds keep their own potential.
        assert_eq!(potentials(contact, 0), vec![l1, l2]);
        assert_eq!(net.potential_of(Endpoint::pin(contact, 0)), None);
        assert_eq!(net.potential_of(Endpoint::pin(contact, 1)), Some(l1));
        assert_eq!(net.potential_of(Endpoint::pin(contact, 2)), Some(l2));
        assert_eq!(net.potential_conflicts().count(), 0);
        // Fed from the common, the potential reaches both sides.
        assert_eq!(potentials(second, 1), vec![n]);
        assert_eq!(potentials(second, 2), vec![n]);
    }
}

#[test]
fn potentials_pass_through_poles_in_series() {
    let mut doc = Document::default();
    let ((l1, q1), _) = doc
        .transact("Series poles", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let feed = tx.place_symbol(
                page,
                "iec/connectivity/potential_feed",
                at(0.0, 0.0),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: l1 },
            )?;
            // A two-pole switch with its poles wired in series.
            let q1 = tx.place_symbol(
                page,
                "iec/switches/two_pole",
                at(0.0, 20.0),
                vec![
                    Pin::new("1", 0.0, 0.0),
                    Pin::new("2", 0.0, 10.0),
                    Pin::new("3", 10.0, 0.0),
                    Pin::new("4", 10.0, 10.0),
                ],
                SymbolRole::Unassigned,
            )?;
            tx.update::<SymbolInstance>(q1, |s| s.pass_through = vec![vec![0, 1], vec![2, 3]])?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(q1, 0))?;
            tx.connect(Endpoint::pin(q1, 1), Endpoint::pin(q1, 2))?;
            Ok((l1, q1))
        })
        .unwrap();
    let net = doc.project().netlist();
    assert_eq!(net.potential_of(Endpoint::pin(q1, 3)), Some(l1));
}

#[test]
fn reversing_starter_switches_phases_without_a_short() {
    // K1 takes L1 to U, K2 takes L3 to U: U is switched between them.
    let mut doc = Document::default();
    let ((l1, l3, k1, k2, motor), _) = doc
        .transact("Reversing starter", |tx| {
            let page = tx.add_page("1")?;
            let mut feeds = Vec::new();
            for (name, x) in [("L1", 0.0), ("L3", 20.0)] {
                let potential = tx.add_potential(name, PotentialKind::Line)?;
                let feed = tx.place_symbol(
                    page,
                    "iec/connectivity/potential_feed",
                    at(x, 0.0),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::PotentialFeed { potential },
                )?;
                let contact = tx.place_symbol(
                    page,
                    "iec/contacts/main",
                    at(x, 20.0),
                    two_pins(),
                    SymbolRole::Unassigned,
                )?;
                tx.update::<SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(contact, 0))?;
                feeds.push((potential, contact));
            }
            let motor = tx.place_symbol(
                page,
                "iec/motors/ac3",
                at(10.0, 50.0),
                two_pins(),
                SymbolRole::Unassigned,
            )?;
            let [(l1, k1), (l3, k2)] = feeds[..] else {
                unreachable!()
            };
            tx.connect(Endpoint::pin(k1, 1), Endpoint::pin(motor, 0))?;
            tx.connect(Endpoint::pin(k2, 1), Endpoint::pin(motor, 0))?;
            Ok((l1, l3, k1, k2, motor))
        })
        .unwrap();
    let net = doc.project().netlist();
    assert_eq!(net.potential_conflicts().count(), 0);
    assert_eq!(net.potential_of(Endpoint::pin(k1, 0)), Some(l1));
    assert_eq!(net.potential_of(Endpoint::pin(k2, 0)), Some(l3));
    let u = net.net(net.net_of(Endpoint::pin(motor, 0)).unwrap());
    assert_eq!(u.carried, vec![l1, l3]);
    assert!(u.defined.is_empty());
    assert_eq!(net.potential_of(Endpoint::pin(motor, 0)), None);
    // Feed nets keep exactly their own potential, nothing carried in.
    let l1_net = net.net(net.net_of(Endpoint::pin(k1, 0)).unwrap());
    assert_eq!(l1_net.potentials, vec![l1]);
    assert!(l1_net.carried.is_empty());
}

#[test]
fn star_delta_keeps_each_winding_on_its_nearest_phase() {
    // KM: L1-U1, L2-V1, L3-W1. KD (delta): U1-W2, V1-U2, W1-V2.
    // KY (star): W2, U2, V2 to the star point. One contact symbol per pole.
    let mut doc = Document::default();
    let ((phases, l1_feed, nets), _) = doc
        .transact("Star-delta", |tx| {
            let page = tx.add_page("1")?;
            let mut phases = Vec::new();
            let mut feeds = Vec::new();
            for (i, name) in ["L1", "L2", "L3"].into_iter().enumerate() {
                let potential = tx.add_potential(name, PotentialKind::Line)?;
                let feed = tx.place_symbol(
                    page,
                    "iec/connectivity/potential_feed",
                    at(10.0 * i as f64, 0.0),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::PotentialFeed { potential },
                )?;
                phases.push(potential);
                feeds.push(feed);
            }
            // Winding ends U1 V1 W1 U2 V2 W2 and the star point, as junctions.
            let node = |tx: &mut Tx<'_>, x: f64| tx.add_junction(page, Point::new(x, 100.0));
            let mut ends = Vec::new();
            for i in 0..7 {
                ends.push(node(tx, 10.0 * f64::from(i))?);
            }
            let [u1, v1, w1, u2, v2, w2, star] = ends[..] else {
                unreachable!()
            };
            let pole = |tx: &mut Tx<'_>, from: Endpoint, to: Endpoint, y: f64| {
                let contact = tx.place_symbol(
                    page,
                    "iec/contacts/main",
                    at(0.0, y),
                    two_pins(),
                    SymbolRole::Unassigned,
                )?;
                tx.update::<SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
                tx.connect(from, Endpoint::pin(contact, 0))?;
                tx.connect(Endpoint::pin(contact, 1), to)?;
                Ok::<_, ModelError>(())
            };
            let j = Endpoint::junction;
            for (feed, end) in feeds.iter().zip([u1, v1, w1]) {
                pole(tx, Endpoint::pin(*feed, 0), j(end), 20.0)?;
            }
            for (from, to) in [(u1, w2), (v1, u2), (w1, v2)] {
                pole(tx, j(from), j(to), 40.0)?;
            }
            for from in [w2, u2, v2] {
                pole(tx, j(from), j(star), 60.0)?;
            }
            Ok((phases, feeds[0], [u1, w2, u2, v2, star]))
        })
        .unwrap();
    let [l1, l2, l3] = phases[..] else {
        unreachable!()
    };
    let [u1, w2, u2, v2, star] = nets;
    let net = doc.project().netlist();
    let carried = |end: Endpoint| net.net(net.net_of(end).unwrap()).carried.clone();
    assert_eq!(net.potential_conflicts().count(), 0);
    assert_eq!(net.potential_of(Endpoint::pin(l1_feed, 0)), Some(l1));
    assert_eq!(net.potential_of(Endpoint::junction(u1)), Some(l1));
    assert_eq!(net.potential_of(Endpoint::junction(w2)), Some(l1));
    assert_eq!(net.potential_of(Endpoint::junction(u2)), Some(l2));
    assert_eq!(net.potential_of(Endpoint::junction(v2)), Some(l3));
    assert_eq!(carried(Endpoint::junction(star)), vec![l1, l2, l3]);
    // U1 shows L1, but every phase can reach it through the loop.
    let u1_net = net.net(net.net_of(Endpoint::junction(u1)).unwrap());
    assert_eq!(u1_net.reachable, vec![l1, l2, l3]);
}
