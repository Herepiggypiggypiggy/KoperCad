//! Every small drawing of one supply name (one or two pages, with and without a switch, the name
//! before it, behind it or both, an output switched onto it, a transformer or power supply fed
//! from it), each supply lost or not, with and without a short from either end, against a rule of
//! its own: a lost supply is no source, the wiring stays.

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, PinFeed, Placement, Point, PotentialId, PotentialKind,
    SymbolInstance, SymbolRole,
};
use novo_sim::{Defects, Live, PoleState, network, solve_with};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Switch {
    None,
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Converter {
    None,
    Transformer,
    PowerSupply,
}

#[derive(Debug, Clone, Copy)]
struct Drawing {
    switch: Switch,
    /// The name stands in front of the switch.
    front_named: bool,
    /// The name stands again behind the switch.
    behind_named: bool,
    /// A converter fed from the last conductor of the name.
    converter: Converter,
    /// A second page with its own feed of the name.
    second_page: bool,
}

/// One conductor of the drawing: its load pin, and the potential its own feed names, if any.
struct Node {
    pin: Endpoint,
    feed: Option<usize>,
}

fn run(drawing: Drawing) -> usize {
    let mut doc = Document::default();
    let ((nodes, ids, switch, output, converted), _) = doc
        .transact("Draw", |tx| {
            let mut ids = Vec::new();
            for name in ["L1", "L2", "L3"] {
                ids.push(tx.add_potential(name, PotentialKind::Line)?);
            }
            let block = |tx: &mut novo_core::Tx<'_>, page, symbol: &str, y: f64, role| {
                let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
                tx.place_symbol(page, symbol, Placement::at(Point::new(0.0, y)), pins, role)
            };
            let fed = |potential: PotentialId| SymbolRole::PotentialFeed { potential };
            // A feed (if named) wired to a load; returns the load's pin.
            let place = |tx: &mut novo_core::Tx<'_>, page, y: f64, feed: Option<PotentialId>| {
                let load = block(tx, page, "test/block", y + 10.0, SymbolRole::Unassigned)?;
                if let Some(potential) = feed {
                    let name = block(tx, page, "test/block", y, fed(potential))?;
                    tx.connect(Endpoint::pin(name, 1), Endpoint::pin(load, 0))?;
                }
                Ok::<_, novo_core::ModelError>(Endpoint::pin(load, 0))
            };
            let page = tx.add_page("1")?;
            let front = drawing.front_named.then_some(0);
            let mut nodes = vec![Node {
                pin: place(tx, page, 0.0, front.map(|f| ids[f]))?,
                feed: front,
            }];
            let mut switch = None;
            if drawing.switch != Switch::None {
                let kind = "iec/switches/main_switch_1p";
                let id = block(tx, page, kind, 40.0, SymbolRole::Unassigned)?;
                tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])?;
                tx.connect(nodes[0].pin, Endpoint::pin(id, 0))?;
                let feed = drawing.behind_named.then_some(0);
                let pin = place(tx, page, 60.0, feed.map(|f| ids[f]))?;
                tx.connect(Endpoint::pin(id, 1), pin)?;
                nodes.push(Node { pin, feed });
                switch = Some(id);
            }
            if drawing.second_page {
                let next = tx.add_page("2")?;
                nodes.push(Node {
                    pin: place(tx, next, 0.0, Some(ids[0]))?,
                    feed: Some(0),
                });
            }
            let next = tx.add_page("3")?;
            for (i, &id) in ids.iter().enumerate().skip(1) {
                nodes.push(Node {
                    pin: place(tx, next, 40.0 * i as f64, Some(id))?,
                    feed: Some(i),
                });
            }
            // An output that hands the name on to a load of its own.
            let output = place(tx, next, 200.0, None)?;
            // A converter behind the name, its second input on N, its output named.
            let mut converted = None;
            if drawing.converter != Converter::None {
                let (kind, names): (&str, [&str; 4]) = match drawing.converter {
                    Converter::Transformer => (
                        "iec/transformers/transformer_1ph",
                        ["1.1", "1.2", "L+", "L-"],
                    ),
                    _ => ("iec/supplies/power_supply_dc", ["L", "N", "L+", "L-"]),
                };
                let pins = names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, 8.0 * (i % 2) as f64, 24.0 * (i / 2) as f64))
                    .collect();
                // On the first page: a wire does not cross pages.
                let id = tx.place_symbol(
                    page,
                    kind,
                    Placement::at(Point::new(0.0, 100.0)),
                    pins,
                    SymbolRole::Unassigned,
                )?;
                let last = if drawing.switch != Switch::None { 1 } else { 0 };
                tx.connect(nodes[last].pin, Endpoint::pin(id, 0))?;
                let n = tx.add_potential("N", PotentialKind::Neutral)?;
                let neutral = place(tx, page, 300.0, Some(n))?;
                tx.connect(neutral, Endpoint::pin(id, 1))?;
                let kind = match drawing.converter {
                    Converter::Transformer => PotentialKind::Line,
                    _ => PotentialKind::DcPositive,
                };
                let out = tx.add_potential("24V", kind)?;
                tx.update::<novo_core::Potential>(out, |p| p.voltage = Some(24.0))?;
                let load = place(tx, page, 400.0, Some(out))?;
                tx.connect(Endpoint::pin(id, 2), load)?;
                converted = Some((load, last));
            }
            Ok((nodes, ids, switch, output, converted))
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let mut state = PoleState::all_open();
    if let Some(id) = switch {
        state.set(id, 0, drawing.switch == Switch::Closed);
    }

    // The rule. Which nodes are one conductor: the same name joins them, except across a
    // switch. With the name in front and behind, the one behind hands the supply on to the
    // other pages and is no source of its own; without it they hang together with the front.
    let count = nodes.len();
    let switched = drawing.switch != Switch::None;
    let through = switched && drawing.behind_named;
    let mut wires: Vec<(usize, usize)> = Vec::new();
    if drawing.second_page {
        wires.push((usize::from(through), count - 3));
    }
    if drawing.switch == Switch::Closed {
        wires.push((0, 1));
    }
    // Where a short or an output reaches the name: in front of the switch if it stands there.
    let anchor = usize::from(!drawing.front_named && switched);
    let expected = |lost: Option<usize>, short: Option<(usize, usize)>| {
        let mut wires = wires.clone();
        wires.extend(short);
        let source = |i: usize| {
            nodes[i].feed.filter(|&f| {
                // With the name behind a switch, that switch feeds it: nothing further on is a
                // supply of its own, and with nothing in front the switch is the supply.
                let fed_through = f == 0 && through && i > usize::from(!drawing.front_named);
                let open =
                    f == 0 && !drawing.front_named && drawing.switch == Switch::Open && i == 1;
                Some(f) != lost && !fed_through && !open
            })
        };
        (0..count)
            .map(|start| {
                let mut seen = BTreeSet::from([start]);
                let mut queue = vec![start];
                while let Some(at) = queue.pop() {
                    for &(a, b) in &wires {
                        for (from, to) in [(a, b), (b, a)] {
                            if from == at && seen.insert(to) {
                                queue.push(to);
                            }
                        }
                    }
                }
                seen.into_iter()
                    .filter_map(source)
                    .collect::<BTreeSet<usize>>()
            })
            .collect::<Vec<_>>()
    };
    // The output: its own supply while that is there, else whatever the conductor carries.
    let at_output = |lost: Option<usize>, nodes: &[BTreeSet<usize>]| {
        if lost == Some(0) {
            nodes[anchor].clone()
        } else {
            BTreeSet::from([0])
        }
    };
    let drives = [(output, ids[0])];
    let index = |p: PotentialId| ids.iter().position(|&i| i == p);
    let colour = |defects: &Defects| {
        let solution = solve_with(doc.project(), &netlist, &state, &drives, defects);
        let at = |pin: Endpoint| match solution.net(netlist.net_of(pin).unwrap()) {
            Live::Dead => BTreeSet::new(),
            Live::Carries(p) => index(*p).into_iter().collect(),
            Live::Shorted(all) => all.iter().filter_map(|&p| index(p)).collect(),
        };
        let behind = converted
            .map(|(pin, _)| !matches!(solution.net(netlist.net_of(pin).unwrap()), Live::Dead));
        let nodes: Vec<BTreeSet<usize>> = nodes.iter().map(|n| at(n.pin)).collect();
        (nodes, at(output), behind)
    };
    // The voltmeter.
    let measured = |defects: &Defects| {
        let extra = network::Extra {
            lost: defects.lost.clone(),
            leaks: defects.leaks.clone(),
            drives: drives.to_vec(),
            ..Default::default()
        };
        let analysis = network::analyse_with(doc.project(), &netlist, &state, &extra);
        let volts = |pin: Endpoint| analysis.net(netlist.net_of(pin).unwrap()).magnitude();
        let nodes: Vec<bool> = nodes.iter().map(|n| volts(n.pin) > 100.0).collect();
        (
            nodes,
            volts(output) > 100.0,
            converted.map(|(pin, _)| volts(pin) > 5.0),
        )
    };
    let mut cases = 0;
    let mut check = |lost: Option<usize>, short: Option<(usize, usize, usize)>| {
        let mut defects = Defects::default();
        if let Some(l) = lost {
            defects.lost.insert(ids[l]);
        }
        if let Some((node, potential, _)) = short {
            defects.leaks.push((nodes[node].pin, ids[potential]));
        }
        // Not asserted: a short to a healthy name that stands only behind an open switch. The
        // live view takes a short to a healthy supply as that supply arriving, wherever it
        // stands; it errs on the live side.
        if !drawing.front_named
            && drawing.switch == Switch::Open
            && lost != Some(0)
            && short.is_some_and(|(_, potential, _)| potential == 0)
        {
            return;
        }
        let want = expected(lost, short.map(|(node, _, to)| (node, to)));
        let want_output = at_output(lost, &want);
        let want_converted = converted.map(|(_, input)| !want[input].is_empty());
        let what = format!("{drawing:?}: lost {lost:?}, short (node, potential) {short:?}");
        assert_eq!(
            colour(&defects),
            (want.clone(), want_output.clone(), want_converted),
            "{what}"
        );
        let live: Vec<bool> = want.iter().map(|s| !s.is_empty()).collect();
        let (volts, output_volts, converted_volts) = measured(&defects);
        assert_eq!(
            (volts, converted_volts),
            (live, want_converted),
            "{what}, voltage"
        );
        // Not asserted: with its supply only behind an open switch, a healthy output is a
        // source of its own to the live view and a closed contact to the voltmeter.
        let healthy_dead_name =
            lost != Some(0) && !drawing.front_named && drawing.switch == Switch::Open;
        if !healthy_dead_name {
            assert_eq!(
                output_volts,
                !want_output.is_empty(),
                "{what}, output voltage"
            );
        }
        cases += 1;
    };
    check(None, None);
    // The conductor a supply is found on: the anchor of the name, the first feed of another.
    let feed_of = |p: usize| {
        if p == 0 {
            anchor
        } else {
            (0..count).find(|&i| nodes[i].feed == Some(p)).unwrap()
        }
    };
    // Every node that carries the drawing's own name, or only the feed of another.
    let at = |p: usize| -> Vec<usize> {
        if p == 0 {
            (0..count - 2).collect()
        } else {
            vec![feed_of(p)]
        }
    };
    for lost in 0..3 {
        check(Some(lost), None);
        for other in (0..3).filter(|&o| o != lost) {
            for node in at(lost) {
                check(Some(lost), Some((node, other, feed_of(other))));
            }
            for node in at(other) {
                check(Some(lost), Some((node, lost, feed_of(lost))));
            }
        }
    }
    cases
}

#[test]
fn a_lost_supply_is_no_source_and_the_wiring_stays_in_every_drawing() {
    let mut cases = 0;
    let switches = [Switch::None, Switch::Open, Switch::Closed];
    let converters = [
        Converter::None,
        Converter::Transformer,
        Converter::PowerSupply,
    ];
    for switch in switches {
        for (front_named, behind_named) in [(true, false), (true, true), (false, true)] {
            for second_page in [false, true] {
                for converter in converters {
                    // Without a switch there is nothing for a name to stand behind.
                    if switch == Switch::None && !(front_named && !behind_named) {
                        continue;
                    }
                    cases += run(Drawing {
                        switch,
                        front_named,
                        behind_named,
                        second_page,
                        converter,
                    });
                }
            }
        }
    }
    assert!(cases > 800, "only {cases} cases");
}

/// A frequency drive whose run input is drawn under its own signal name: the name is no
/// supply, so with the 24 V lost the drive stands, whatever else is shorted to the input.
#[test]
fn a_drive_takes_no_run_command_from_a_lost_supply() {
    let mut doc = Document::default();
    let ((input, output, p24, others), _) = doc
        .transact("d", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let p24 = tx.add_potential("24V", PotentialKind::DcPositive)?;
            let second = tx.add_potential("24V2", PotentialKind::DcPositive)?;
            let zero = tx.add_potential("0V", PotentialKind::DcNegative)?;
            let di = tx.add_potential("U1:DI1", PotentialKind::Signal)?;
            let out = tx.add_potential("OUT", PotentialKind::Line)?;
            let mut x = 0.0;
            let mut feeds = Vec::new();
            for potential in [l1, l2, p24, second, zero, di] {
                x += 20.0;
                feeds.push(tx.place_symbol(
                    page,
                    "potential",
                    Placement::at(Point::new(x, 0.0)),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::PotentialFeed { potential },
                )?);
            }
            let load = tx.place_symbol(
                page,
                "test/block",
                Placement::at(Point::new(160.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            let device = tx.add_device(DeviceTag::parse("=A1+C-U1")?, "")?;
            let pins = ["L1", "L2", "L3", "PE", "U", "V", "W"]
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, 8.0 * i as f64, if i < 4 { 0.0 } else { 24.0 }))
                .collect();
            let drive = tx.place_symbol(
                page,
                "iec/drives/frequency_converter",
                Placement::at(Point::new(0.0, 60.0)),
                pins,
                SymbolRole::Unassigned,
            )?;
            tx.update::<SymbolInstance>(drive, |s| {
                s.role = SymbolRole::Device { device, main: true };
                s.feeds.push(PinFeed {
                    pin: 4,
                    potential: out,
                });
            })?;
            tx.connect(Endpoint::pin(feeds[0], 0), Endpoint::pin(drive, 0))?;
            tx.connect(Endpoint::pin(drive, 4), Endpoint::pin(load, 0))?;
            Ok((
                Endpoint::pin(feeds[5], 0),
                Endpoint::pin(load, 0),
                p24,
                [zero, l2, second],
            ))
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let [zero, l2, second] = others;
    let runs = |lost: bool, short: Option<PotentialId>, on: bool| {
        let mut defects = Defects::default();
        if lost {
            defects.lost.insert(p24);
        }
        if let Some(p) = short {
            defects.leaks.push((input, p));
        }
        let drives = if on { vec![(input, p24)] } else { vec![] };
        let solution = solve_with(
            doc.project(),
            &netlist,
            &PoleState::all_open(),
            &drives,
            &defects,
        );
        *solution.net(netlist.net_of(output).unwrap()) != Live::Dead
    };
    assert!(runs(false, None, true));
    assert!(!runs(false, None, false));
    for on in [false, true] {
        assert!(!runs(true, None, on));
        assert!(!runs(true, Some(zero), on));
        assert!(!runs(true, Some(l2), on));
        // A second, healthy 24 V brought to the input does start it.
        assert!(runs(true, Some(second), on));
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Touch {
    /// The two names on one wire.
    Wire,
    Contact,
    /// Two contacts with a wire of no name between them.
    Chain,
    /// An output switched on from the other name's wire.
    Output,
    SecondPage,
}

/// Every kind of name against every way it can touch a wire of a lost 24 V: a real supply
/// feeds that wire and holds a relay coil on it, a signal name (a PLC channel's too) does not.
#[test]
fn only_a_real_supply_feeds_a_lost_conductor() {
    use PotentialKind::{
        DcNegative, DcPositive, Line, Neutral, Pen, ProtectiveEarth, Signal as Sig,
    };
    let names = [
        ("24V2", DcPositive, "test/block"),
        ("0V2", DcNegative, "test/block"),
        ("L1", Line, "test/block"),
        ("N", Neutral, "test/block"),
        ("PE", ProtectiveEarth, "test/block"),
        ("PEN", Pen, "test/block"),
        ("U1:DI1", Sig, "test/block"),
        ("%IX0.0", Sig, "iec/plc/digital_input"),
        ("%QX0.0", Sig, "iec/plc/digital_output"),
    ];
    let ways = [
        Touch::Wire,
        Touch::Contact,
        Touch::Chain,
        Touch::Output,
        Touch::SecondPage,
    ];
    for (name, kind, symbol) in names {
        // A signal name is tried on both sides of the contact. A second supply stands in front of
        // it: a name behind a contact is that contact's output, not a supply of its own.
        let sides: &[bool] = if kind == Sig { &[false, true] } else { &[true] };
        for (way, &in_front) in ways
            .iter()
            .flat_map(|&way| sides.iter().map(move |side| (way, side)))
        {
            let mut doc = Document::default();
            let ((wires, coil, p24, other, drive), _) = doc
                .transact("d", |tx| {
                    let p24 = tx.add_potential("24V", DcPositive)?;
                    let zero = tx.add_potential("0V", DcNegative)?;
                    let other = tx.add_potential(name, kind)?;
                    let page = tx.add_page("1")?;
                    let two = tx.add_page("2")?;
                    let y = std::cell::Cell::new(0.0);
                    let block = |tx: &mut novo_core::Tx<'_>, page, symbol: &str, role| {
                        y.set(y.get() + 20.0);
                        let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
                        tx.place_symbol(
                            page,
                            symbol,
                            Placement::at(Point::new(0.0, y.get())),
                            pins,
                            role,
                        )
                    };
                    let feed = |potential| SymbolRole::PotentialFeed { potential };
                    let supply = block(tx, page, "test/block", feed(p24))?;
                    let load = block(tx, page, "test/block", SymbolRole::Unassigned)?;
                    tx.connect(Endpoint::pin(supply, 1), Endpoint::pin(load, 0))?;
                    let device = tx.add_device(DeviceTag::parse("=A1+C-K1")?, "")?;
                    let coil = block(
                        tx,
                        page,
                        "iec/relays/coil",
                        SymbolRole::Device { device, main: true },
                    )?;
                    let back = block(tx, page, "test/block", feed(zero))?;
                    tx.connect(Endpoint::pin(load, 0), Endpoint::pin(coil, 0))?;
                    tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(back, 0))?;
                    let touch_page = if way == Touch::SecondPage { two } else { page };
                    // The wire of the lost supply that is touched: on page 2, its name again.
                    let mut from = Endpoint::pin(load, 0);
                    let mut wires = vec![from];
                    if way == Touch::SecondPage {
                        let again = block(tx, two, "test/block", feed(p24))?;
                        let end = block(tx, two, "test/block", SymbolRole::Unassigned)?;
                        from = Endpoint::pin(end, 0);
                        tx.connect(Endpoint::pin(again, 1), from)?;
                        wires.push(from);
                    }
                    let named = block(tx, touch_page, symbol, feed(other))?;
                    let named = Endpoint::pin(named, 1);
                    let tail = block(tx, touch_page, "test/block", SymbolRole::Unassigned)?;
                    tx.connect(named, Endpoint::pin(tail, 0))?;
                    let contact = |tx: &mut novo_core::Tx<'_>, a, b| {
                        let (a, b) = if in_front { (b, a) } else { (a, b) };
                        let id = block(
                            tx,
                            touch_page,
                            "iec/switches/main_switch_1p",
                            SymbolRole::Unassigned,
                        )?;
                        tx.update::<novo_core::SymbolInstance>(id, |s| {
                            s.pass_through = vec![vec![0, 1]]
                        })?;
                        tx.connect(a, Endpoint::pin(id, 0))?;
                        tx.connect(Endpoint::pin(id, 1), b)?;
                        Ok::<_, novo_core::ModelError>(id)
                    };
                    let mut drive = None;
                    match way {
                        Touch::Wire => {
                            tx.connect(from, Endpoint::pin(tail, 0))?;
                        }
                        Touch::Contact | Touch::SecondPage => {
                            contact(tx, from, Endpoint::pin(tail, 0))?;
                        }
                        Touch::Chain => {
                            let mid = block(tx, page, "test/block", SymbolRole::Unassigned)?;
                            contact(tx, from, Endpoint::pin(mid, 0))?;
                            contact(tx, Endpoint::pin(mid, 0), Endpoint::pin(tail, 0))?;
                            wires.push(Endpoint::pin(mid, 0));
                        }
                        Touch::Output => drive = Some((Endpoint::pin(tail, 0), p24)),
                    }
                    Ok((wires, coil, p24, other, drive))
                })
                .unwrap();
            let project = doc.project();
            let netlist = project.netlist();
            let mut manual = PoleState::all_open();
            for s in project.symbols() {
                for g in 0..s.pass_through.len() {
                    manual.set(s.id, g, true);
                }
            }
            for lost in [false, true] {
                let what = format!("{name} {way:?}, in front: {in_front}, 24V lost: {lost}");
                let mut faults = novo_sim::Faults::default();
                if lost {
                    faults.defects.lost.insert(p24);
                }
                faults.drives.extend(drive);
                let settled = novo_sim::settle_faulted(
                    project,
                    &netlist,
                    &manual,
                    &Default::default(),
                    &Default::default(),
                    &mut Default::default(),
                    &faults,
                );
                for &wire in &wires {
                    let carries = match settled.solution.of(&netlist, wire) {
                        Live::Dead => vec![],
                        Live::Carries(p) => vec![*p],
                        Live::Shorted(all) => all.clone(),
                    };
                    if lost {
                        let want = if kind == Sig { vec![] } else { vec![other] };
                        assert_eq!(carries, want, "{what}");
                    } else {
                        assert!(carries.contains(&p24), "{what}");
                    }
                }
                // A supply that is positive against 0V holds the coil; a signal name never.
                if lost && (kind == Sig || kind == DcPositive || kind == Line) {
                    assert_eq!(
                        settled.energized.contains(&coil),
                        kind != Sig,
                        "{what}, coil"
                    );
                }
            }
        }
    }
}

/// Another supply, a contact, a signal name, a contact, a wire of the lost 24 V: the supply
/// still feeds that wire through the name, and the wire carries the supply, not the name.
#[test]
fn a_supply_behind_a_signal_name_still_feeds_the_lost_wire() {
    use PotentialKind::{DcNegative, DcPositive, Signal as Sig};
    let cases = [
        ("24V2", DcPositive, "test/block"),
        ("24V2", DcPositive, "iec/plc/digital_output"),
        ("0V2", DcNegative, "test/block"),
    ];
    for (name, kind, symbol) in cases {
        // The lost 24 V's own name on the wire, or behind a contact; one signal name or two.
        for (behind, two) in [(false, false), (true, false), (false, true)] {
            let what = format!("{name} {symbol}, 24V behind a contact: {behind}, two: {two}");
            let mut doc = Document::default();
            let ((mid, wire, coil, p24, other, sig), _) = doc
                .transact("d", |tx| {
                    let p24 = tx.add_potential("24V", DcPositive)?;
                    let other = tx.add_potential(name, kind)?;
                    let zero = tx.add_potential("0V", DcNegative)?;
                    let sig = tx.add_potential("U1:DI1", Sig)?;
                    let next = tx.add_potential("U1:DI2", Sig)?;
                    let page = tx.add_page("1")?;
                    let y = std::cell::Cell::new(0.0);
                    let block = |tx: &mut novo_core::Tx<'_>, symbol: &str, role| {
                        y.set(y.get() + 20.0);
                        let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
                        let at = Placement::at(Point::new(0.0, y.get()));
                        tx.place_symbol(page, symbol, at, pins, role)
                    };
                    let feed = |potential| SymbolRole::PotentialFeed { potential };
                    let contact = |tx: &mut novo_core::Tx<'_>, a, b| {
                        let main = "iec/switches/main_switch_1p";
                        let id = block(tx, main, SymbolRole::Unassigned)?;
                        tx.update::<novo_core::SymbolInstance>(id, |s| {
                            s.pass_through = vec![vec![0, 1]]
                        })?;
                        tx.connect(a, Endpoint::pin(id, 0))?;
                        tx.connect(Endpoint::pin(id, 1), b)?;
                        Ok::<_, novo_core::ModelError>(())
                    };
                    let second = block(tx, "test/block", feed(other))?;
                    let supply = block(tx, "test/block", feed(p24))?;
                    let back = block(tx, "test/block", feed(zero))?;
                    let mid = block(tx, "test/block", SymbolRole::Unassigned)?;
                    let wire = block(tx, "test/block", SymbolRole::Unassigned)?;
                    let named = block(tx, symbol, feed(sig))?;
                    let (mid, wire) = (Endpoint::pin(mid, 0), Endpoint::pin(wire, 0));
                    tx.connect(Endpoint::pin(named, 1), mid)?;
                    let device = tx.add_device(DeviceTag::parse("=A1+C-K1")?, "")?;
                    let main = SymbolRole::Device { device, main: true };
                    let coil = block(tx, "iec/relays/coil", main)?;
                    tx.connect(wire, Endpoint::pin(coil, 0))?;
                    tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(back, 1))?;
                    contact(tx, Endpoint::pin(second, 1), mid)?;
                    if two {
                        let more = block(tx, "test/block", SymbolRole::Unassigned)?;
                        let named = block(tx, symbol, feed(next))?;
                        tx.connect(Endpoint::pin(named, 1), Endpoint::pin(more, 0))?;
                        contact(tx, mid, Endpoint::pin(more, 0))?;
                        contact(tx, Endpoint::pin(more, 0), wire)?;
                    } else {
                        contact(tx, mid, wire)?;
                    }
                    if behind {
                        contact(tx, Endpoint::pin(supply, 1), wire)?;
                    } else {
                        tx.connect(Endpoint::pin(supply, 1), wire)?;
                    }
                    Ok((mid, wire, coil, p24, other, sig))
                })
                .unwrap();
            let project = doc.project();
            let netlist = project.netlist();
            let mut manual = PoleState::all_open();
            for s in project.symbols() {
                for g in 0..s.pass_through.len() {
                    manual.set(s.id, g, true);
                }
            }
            let mut faults = novo_sim::Faults::default();
            faults.defects.lost.insert(p24);
            let settled = novo_sim::settle_faulted(
                project,
                &netlist,
                &manual,
                &Default::default(),
                &Default::default(),
                &mut Default::default(),
                &faults,
            );
            assert_eq!(
                settled.solution.of(&netlist, mid),
                &Live::Carries(sig),
                "{what}"
            );
            let carries = settled.solution.of(&netlist, wire);
            assert_eq!(carries, &Live::Carries(other), "{what}");
            // The coil returns to 0V, so only the positive supply is asked about it.
            if kind == DcPositive {
                assert!(settled.energized.contains(&coil), "{what}, coil");
            }
        }
    }
}

/// Where a signal name stands on the lost wire itself, or where an output on from another
/// supply has its own signal name, that supply still reaches the lost wire.
#[test]
fn a_supply_reaches_a_lost_wire_past_a_signal_name_on_it() {
    use PotentialKind::{DcNegative, DcPositive, Signal as Sig};
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Way {
        /// 24V2 through a contact to the lost wire, which has a signal name too.
        Contact,
        /// The same by a short.
        Short,
        /// An output on from 24V2, its signal name, a contact, the lost wire.
        Output,
        /// An output on from 24V2 whose wire is the lost wire, with its signal name.
        OutputOnWire,
    }
    for way in [Way::Contact, Way::Short, Way::Output, Way::OutputOnWire] {
        let mut doc = Document::default();
        let ((wire, coil, p24, second, output, other, far), _) = doc
            .transact("d", |tx| {
                let p24 = tx.add_potential("24V", DcPositive)?;
                let second = tx.add_potential("24V2", DcPositive)?;
                let zero = tx.add_potential("0V", DcNegative)?;
                let sig = tx.add_potential("%QX0.0", Sig)?;
                let page = tx.add_page("1")?;
                let y = std::cell::Cell::new(0.0);
                let block = |tx: &mut novo_core::Tx<'_>, symbol: &str, role| {
                    y.set(y.get() + 20.0);
                    let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
                    let at = Placement::at(Point::new(0.0, y.get()));
                    tx.place_symbol(page, symbol, at, pins, role)
                };
                let feed = |potential| SymbolRole::PotentialFeed { potential };
                let other = block(tx, "test/block", feed(second))?;
                let supply = block(tx, "test/block", feed(p24))?;
                let back = block(tx, "test/block", feed(zero))?;
                let named = block(tx, "test/block", feed(sig))?;
                let channel = tx.add_device(DeviceTag::parse("=A1+C-A1")?, "")?;
                let channel = SymbolRole::Device {
                    device: channel,
                    main: true,
                };
                let output = block(tx, "iec/plc/digital_output", channel)?;
                let relay = tx.add_device(DeviceTag::parse("=A1+C-K1")?, "")?;
                let relay = SymbolRole::Device {
                    device: relay,
                    main: true,
                };
                let coil = block(tx, "iec/relays/coil", relay)?;
                let wire = block(tx, "test/block", SymbolRole::Unassigned)?;
                let mid = block(tx, "test/block", SymbolRole::Unassigned)?;
                let (wire, mid) = (Endpoint::pin(wire, 0), Endpoint::pin(mid, 0));
                tx.connect(Endpoint::pin(supply, 1), wire)?;
                tx.connect(wire, Endpoint::pin(coil, 0))?;
                tx.connect(Endpoint::pin(coil, 1), Endpoint::pin(back, 1))?;
                let own = if way == Way::Output { mid } else { wire };
                tx.connect(Endpoint::pin(named, 1), own)?;
                if matches!(way, Way::Output | Way::OutputOnWire) {
                    tx.connect(Endpoint::pin(output, 0), own)?;
                }
                let from = match way {
                    Way::Contact => Some(Endpoint::pin(other, 1)),
                    Way::Output => Some(mid),
                    Way::Short | Way::OutputOnWire => None,
                };
                if let Some(from) = from {
                    let main = "iec/switches/main_switch_1p";
                    let id = block(tx, main, SymbolRole::Unassigned)?;
                    tx.update::<novo_core::SymbolInstance>(id, |s| {
                        s.pass_through = vec![vec![0, 1]]
                    })?;
                    tx.connect(from, Endpoint::pin(id, 0))?;
                    tx.connect(Endpoint::pin(id, 1), wire)?;
                }
                // The signal name's second place, with a coil of its own.
                let far = block(tx, "test/block", feed(sig))?;
                let relay = tx.add_device(DeviceTag::parse("=A1+C-K2")?, "")?;
                let relay = SymbolRole::Device {
                    device: relay,
                    main: true,
                };
                let far_coil = block(tx, "iec/relays/coil", relay)?;
                tx.connect(Endpoint::pin(far, 1), Endpoint::pin(far_coil, 0))?;
                tx.connect(Endpoint::pin(far_coil, 1), Endpoint::pin(back, 1))?;
                Ok((wire, coil, p24, second, output, other, far_coil))
            })
            .unwrap();
        let project = doc.project();
        let netlist = project.netlist();
        let mut manual = PoleState::all_open();
        for s in project.symbols() {
            for g in 0..s.pass_through.len() {
                manual.set(s.id, g, true);
            }
        }
        let mut faults = novo_sim::Faults::default();
        faults.defects.lost.insert(p24);
        if matches!(way, Way::Output | Way::OutputOnWire) {
            faults.drives.push((Endpoint::pin(output, 0), second));
        }
        if way == Way::Short {
            faults.defects.links.push((Endpoint::pin(other, 1), wire));
        }
        let settled = novo_sim::settle_faulted(
            project,
            &netlist,
            &manual,
            &Default::default(),
            &Default::default(),
            &mut Default::default(),
            &faults,
        );
        let carries = settled.solution.of(&netlist, wire);
        assert_eq!(carries, &Live::Carries(second), "{way:?}");
        assert!(settled.energized.contains(&coil), "{way:?}, coil");
        assert!(
            settled.energized.contains(&far),
            "{way:?}, the second place"
        );
    }
}
