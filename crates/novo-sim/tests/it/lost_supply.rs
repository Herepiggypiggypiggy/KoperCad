//! Every small drawing of one supply name (one or two pages, with and without a switch, the name
//! repeated or not), each supply lost in turn with each other one shorted to it from either end,
//! against a rule of its own: what is joined by closed conductors carries what feeds it.

use novo_core::{
    Document, Endpoint, Pin, Placement, Point, PotentialId, PotentialKind, SymbolRole,
};
use novo_sim::{Defects, Live, PoleState, network, solve_with};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Switch {
    None,
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy)]
struct Drawing {
    switch: Switch,
    /// The name stands again behind the switch.
    behind_named: bool,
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
    let ((nodes, ids, switch), _) = doc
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
            let mut nodes = vec![Node {
                pin: place(tx, page, 0.0, Some(ids[0]))?,
                feed: Some(0),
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
            Ok((nodes, ids, switch))
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let mut state = PoleState::all_open();
    if let Some(id) = switch {
        state.set(id, 0, drawing.switch == Switch::Closed);
    }

    // The rule. Which nodes are one conductor: the same name joins them, except across a
    // switch. A name repeated behind the switch hands the supply on to the other pages;
    // without it they hang together with the feed in front.
    let count = nodes.len();
    let mut wires: Vec<(usize, usize)> = Vec::new();
    if drawing.second_page {
        let second = count - 3;
        let from = usize::from(drawing.switch != Switch::None && drawing.behind_named);
        wires.push((from, second));
    }
    if drawing.switch == Switch::Closed {
        wires.push((0, 1));
    }
    let expected = |lost: Option<usize>, short: Option<(usize, usize)>| {
        let mut wires = wires.clone();
        wires.extend(short);
        // The name behind a switch is fed through it, not a supply of its own.
        let source = |i: usize| {
            nodes[i]
                .feed
                .filter(|&f| Some(f) != lost && !(drawing.behind_named && f == 0 && i > 0))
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
    let shown = |defects: &Defects| {
        let solution = solve_with(doc.project(), &netlist, &state, &[], defects);
        nodes
            .iter()
            .map(|node| {
                let index = |p: PotentialId| ids.iter().position(|&i| i == p).unwrap();
                match solution.net(netlist.net_of(node.pin).unwrap()) {
                    Live::Dead => BTreeSet::new(),
                    Live::Carries(p) => BTreeSet::from([index(*p)]),
                    Live::Shorted(all) => all.iter().map(|&p| index(p)).collect(),
                }
            })
            .collect::<Vec<_>>()
    };
    // The voltmeter agrees with the colour on every conductor.
    let measured = |defects: &Defects| {
        let extra = network::Extra {
            lost: defects.lost.clone(),
            leaks: defects.leaks.clone(),
            ..Default::default()
        };
        let analysis = network::analyse_with(doc.project(), &netlist, &state, &extra);
        nodes
            .iter()
            .map(|node| analysis.net(netlist.net_of(node.pin).unwrap()).magnitude() > 100.0)
            .collect::<Vec<_>>()
    };
    let live = |shown: &[BTreeSet<usize>]| shown.iter().map(|s| !s.is_empty()).collect::<Vec<_>>();
    assert_eq!(
        shown(&Defects::default()),
        expected(None, None),
        "{drawing:?} healthy"
    );
    assert_eq!(
        measured(&Defects::default()),
        live(&expected(None, None)),
        "{drawing:?} healthy voltage"
    );

    let mut cases = 0;
    let feed_of = |p: usize| (0..count).find(|&i| nodes[i].feed == Some(p)).unwrap();
    for lost in 0..3 {
        for other in (0..3).filter(|&o| o != lost) {
            // From the lost supply's side: any conductor of its name, brought to the other one.
            let mine: Vec<usize> = if lost == 0 {
                (0..count - 2).collect()
            } else {
                vec![feed_of(lost)]
            };
            // From the other side: a conductor of the other name, brought to the lost one,
            // which is the conductor at its first feed.
            let theirs: Vec<usize> = if other == 0 {
                (0..count - 2).collect()
            } else {
                vec![feed_of(other)]
            };
            let written = mine
                .iter()
                .map(|&n| (n, other, (n, feed_of(other))))
                .chain(theirs.iter().map(|&n| (n, lost, (n, feed_of(lost)))));
            for (node, potential, short) in written {
                let mut defects = Defects::default();
                defects.lost.insert(ids[lost]);
                defects.leaks.push((nodes[node].pin, ids[potential]));
                assert_eq!(
                    shown(&defects),
                    expected(Some(lost), Some(short)),
                    "{drawing:?}: L{} lost, node {node} shorted to L{}",
                    lost + 1,
                    potential + 1
                );
                assert_eq!(
                    measured(&defects),
                    live(&expected(Some(lost), Some(short))),
                    "{drawing:?}: L{} lost, node {node} shorted to L{}, voltage",
                    lost + 1,
                    potential + 1
                );
                cases += 1;
            }
        }
    }
    cases
}

#[test]
fn a_lost_supply_with_a_short_follows_the_closed_conductors_in_every_drawing() {
    let mut cases = 0;
    for switch in [Switch::None, Switch::Open, Switch::Closed] {
        for behind_named in [false, true] {
            for second_page in [false, true] {
                if switch == Switch::None && behind_named {
                    continue;
                }
                cases += run(Drawing {
                    switch,
                    behind_named,
                    second_page,
                });
            }
        }
    }
    assert!(cases > 100, "only {cases} cases");
}
