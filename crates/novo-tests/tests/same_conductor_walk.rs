//! PW-B-318: "Same conductor as" through every operation that renames, copies, merges or removes
//! a supply name. After each one the statement is either still about the same two conductors, or
//! it is not followed: then the two show as a short where they meet and the Issues list says so.
//! Nothing moves a statement to another conductor.

use std::collections::BTreeSet;

use novo_core::{
    AnyId, Document, Endpoint, PageId, Pin, Placement, Point, PotentialId, PotentialKind, Project,
    Result, SymbolId, SymbolRole, Tx,
};
use novo_editor::potential::{
    FEED_SYMBOL, FeedSymbols, PotentialSpec, renumber_feeds, set_feed_potential,
};
use novo_editor::{clash, edit};
use novo_sim::cog::{CogBench, embedded_lookup};
use novo_sim::{Clock, Faults, Live, PoleState};
use novo_workflow::append::append_project;
use novo_workflow::clipboard::{Clip, paste};
use novo_workflow::duplicate::TagMode;

fn at(x: f64, y: f64) -> Placement {
    Placement::at(Point::new(x, y))
}

fn feed(tx: &mut Tx<'_>, page: PageId, x: f64, potential: PotentialId) -> Result<SymbolId> {
    tx.place_symbol(
        page,
        FEED_SYMBOL,
        at(x, 20.0),
        vec![Pin::new("1", 0.0, 8.0)],
        SymbolRole::PotentialFeed { potential },
    )
}

/// `L4` wired to `L5` on one page, with the statement that `L5` is a further name of `L4`.
struct Drawing {
    doc: Document,
    page: PageId,
    /// The feed of the earlier name.
    a: SymbolId,
    /// The feed of the name that states.
    b: SymbolId,
    /// A second feed of the earlier name, on nothing.
    spare: SymbolId,
    /// A feed of an unrelated name.
    other: SymbolId,
}

fn id_of(project: &Project, name: &str) -> Option<PotentialId> {
    project.potentials().find(|p| p.name == name).map(|p| p.id)
}

fn name_of(project: &Project, symbol: SymbolId) -> String {
    let Some(SymbolRole::PotentialFeed { potential }) = project.symbol(symbol).map(|s| &s.role)
    else {
        panic!("not a feed");
    };
    project.potential(*potential).unwrap().name.clone()
}

fn drawing() -> Drawing {
    let mut doc = Document::default();
    let ((page, a, b, spare, other), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let earlier = tx.add_potential("L4", PotentialKind::Line)?;
            let second = tx.add_potential("L5", PotentialKind::Line)?;
            let third = tx.add_potential("L6", PotentialKind::Line)?;
            let a = feed(tx, page, 20.0, earlier)?;
            let b = feed(tx, page, 60.0, second)?;
            let spare = feed(tx, page, 100.0, earlier)?;
            let other = feed(tx, page, 140.0, third)?;
            tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
            novo_sim::same::state(tx, second, Some(earlier))?;
            Ok((page, a, b, spare, other))
        })
        .unwrap();
    Drawing {
        doc,
        page,
        a,
        b,
        spare,
        other,
    }
}

fn shorts(project: &Project) -> bool {
    let netlist = project.netlist();
    let mut bench = CogBench::new();
    bench.sync(project, &embedded_lookup(project));
    let none = BTreeSet::new();
    let settled = bench.run(
        project,
        &netlist,
        &PoleState::default(),
        &none,
        &BTreeSet::new(),
        &mut Clock::new(),
        &Faults::default(),
        0.1,
    );
    netlist.nets().iter().any(|net| {
        net.endpoints
            .first()
            .is_some_and(|&end| matches!(settled.solution.of(&netlist, end), Live::Shorted(_)))
    })
}

fn asked(project: &Project) -> bool {
    novo_checks::check(project)
        .iter()
        .any(|p| p.kind == novo_checks::ProblemKind::SameConductor)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum After {
    /// Still followed: no short, nothing asked.
    Holds,
    /// The two feeds now give one potential: nothing to state.
    OneName,
    /// Still about `L5` and `L4`, which another feed goes on giving: the feed that was given a
    /// new name shorts against `L5`.
    Kept,
    /// Not followed: the short shows and the Issues list asks.
    Dead,
}

fn expect(doc: &Document, a: SymbolId, b: SymbolId, after: After, what: &str) {
    let project = doc.project();
    let (first, second) = (name_of(project, a), name_of(project, b));
    let holding: Vec<(PotentialId, PotentialId)> = novo_sim::same::statements(project)
        .iter()
        .filter(|s| s.holds.is_ok())
        .map(|s| (s.name, s.earlier))
        .collect();
    match after {
        After::Holds => {
            let pair = (
                id_of(project, &second).unwrap(),
                id_of(project, &first).unwrap(),
            );
            assert_eq!(holding, vec![pair], "{what}");
            assert!(!shorts(project), "{what}: a short");
            assert!(!asked(project), "{what}: asked");
        }
        After::OneName => {
            assert_eq!(first, second, "{what}");
            assert!(holding.is_empty(), "{what}: {holding:?}");
            assert!(!shorts(project), "{what}: a short");
        }
        After::Kept => {
            let pair = (id_of(project, "L5").unwrap(), id_of(project, "L4").unwrap());
            assert_eq!(holding, vec![pair], "{what}");
            assert!(shorts(project), "{what}: no short");
        }
        After::Dead => {
            assert!(holding.is_empty(), "{what}: {holding:?}");
            assert!(shorts(project), "{what}: no short");
            assert!(asked(project), "{what}: not asked");
        }
    }
}

type Operation = fn(&mut Tx<'_>, &Feeds) -> Result<()>;

/// What an operation may touch.
#[derive(Clone, Copy)]
struct Feeds {
    page: PageId,
    a: SymbolId,
    b: SymbolId,
    spare: SymbolId,
    other: SymbolId,
}

fn retype(tx: &mut Tx<'_>, symbol: SymbolId, name: &str) -> Result<()> {
    edit::rename_label(tx, symbol, name).map_err(|reason| novo_core::ModelError::Refused {
        what: "rename".into(),
        reason,
    })
}

fn set(tx: &mut Tx<'_>, feeds: &[SymbolId], name: &str) -> Result<()> {
    let spec = PotentialSpec::new(name, PotentialKind::Line, None);
    set_feed_potential(tx, feeds, &spec, &FeedSymbols::default()).map(drop)
}

fn potential(tx: &Tx<'_>, name: &str) -> PotentialId {
    id_of(tx.project(), name).unwrap()
}

#[test]
fn after_every_operation_the_statement_holds_or_the_short_shows() {
    use After::{Dead, Holds, Kept, OneName};
    let operations: [(&str, Operation, After); 14] = [
        ("nothing", |_, _| Ok(()), Holds),
        (
            "rename in place",
            |tx, _| {
                let id = potential(tx, "L4");
                tx.update::<novo_core::Potential>(id, |p| p.name = "L9".into())
            },
            Holds,
        ),
        (
            "retype the stating feed",
            |tx, d| retype(tx, d.b, "L8"),
            Dead,
        ),
        (
            "retype one of two earlier feeds, the wired one",
            |tx, d| retype(tx, d.a, "L8"),
            Kept,
        ),
        (
            "retype the spare earlier feed",
            |tx, d| retype(tx, d.spare, "L8"),
            Holds,
        ),
        (
            "retype both earlier feeds",
            |tx, d| {
                retype(tx, d.a, "L8")?;
                retype(tx, d.spare, "L8")
            },
            Dead,
        ),
        (
            "retype onto an existing name",
            |tx, d| retype(tx, d.b, "L6"),
            Dead,
        ),
        (
            "retype away and back",
            |tx, d| {
                retype(tx, d.b, "L8")?;
                retype(tx, d.b, "L5")
            },
            Holds,
        ),
        (
            "set potential on the earlier feeds",
            |tx, d| set(tx, &[d.a, d.spare], "L8"),
            Dead,
        ),
        (
            "set potential to the stating name",
            |tx, d| set(tx, &[d.a, d.spare], "L5"),
            OneName,
        ),
        // Left to right the feeds become L1, L2, L3, L4: every name moves to another wire.
        (
            "number automatically",
            |tx, _| renumber_feeds(tx, &[]).map(drop),
            Dead,
        ),
        (
            "merge the earlier name away",
            |tx, _| {
                let (from, into) = (potential(tx, "L4"), potential(tx, "L6"));
                clash::merge_potential(tx, from, into)
            },
            Dead,
        ),
        (
            "draw the stating feed again",
            |tx, d| {
                let id = potential(tx, "L5");
                edit::delete(tx, &[AnyId::Symbol(d.b)])?;
                let again = feed(tx, d.page, 60.0, id)?;
                tx.connect(Endpoint::pin(d.a, 0), Endpoint::pin(again, 0))?;
                Ok(())
            },
            Dead,
        ),
        (
            "delete an unrelated feed",
            |tx, d| edit::delete(tx, &[AnyId::Symbol(d.other)]),
            Holds,
        ),
    ];
    for (what, operation, after) in operations {
        let mut d = drawing();
        let ids = Feeds {
            page: d.page,
            a: d.a,
            b: d.b,
            spare: d.spare,
            other: d.other,
        };
        d.doc.transact(what, |tx| operation(tx, &ids)).unwrap();
        // The feed drawn again has a new id.
        let b = if d.doc.project().symbol(d.b).is_some() {
            d.b
        } else {
            d.doc.project().symbols().map(|s| s.id).max().unwrap()
        };
        expect(&d.doc, d.a, b, after, what);
        // Undo brings the statement back, and it is followed again.
        if d.doc.undo_depth() > 1 {
            d.doc.undo().unwrap();
            expect(&d.doc, d.a, d.b, Holds, &format!("{what}, undone"));
        }
    }
}

#[test]
fn saved_and_opened_again_the_statement_holds() {
    let mut d = drawing();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("walk.novo");
    drop(novo_storage::ProjectFile::create(&path, d.doc.project()).unwrap());
    let opened = novo_storage::ProjectFile::open(&path)
        .unwrap()
        .load()
        .unwrap();
    d.doc = Document::new(opened);
    expect(&d.doc, d.a, d.b, After::Holds, "reopened");
}

/// A source's pin goes on giving the earlier name after the arrow is retyped: the statement stays
/// with the pin's name and does not follow the arrow.
#[test]
fn a_name_still_given_by_a_source_pin_or_terminal_keeps_the_statement() {
    for terminal in [false, true] {
        let mut d = drawing();
        let (page, a, spare) = (d.page, d.a, d.spare);
        d.doc
            .transact("Source", |tx| {
                let earlier = potential(tx, "L4");
                if terminal {
                    let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
                    let t = tx.add_terminal(strip, "1")?;
                    tx.update::<novo_core::Terminal>(t, |t| t.feed = Some(earlier))?;
                } else {
                    let source = tx.place_symbol(
                        page,
                        "x",
                        at(180.0, 20.0),
                        vec![Pin::new("L+", 0.0, 8.0)],
                        SymbolRole::Unassigned,
                    )?;
                    tx.set_pin_feed(source, 0, Some(earlier))?;
                }
                let second = potential(tx, "L5");
                novo_sim::same::state(tx, second, Some(earlier))
            })
            .unwrap();
        d.doc
            .transact("Retype", |tx| {
                retype(tx, a, "L8")?;
                retype(tx, spare, "L8")
            })
            .unwrap();
        let project = d.doc.project();
        let holding: Vec<_> = novo_sim::same::statements(project)
            .iter()
            .filter(|s| s.holds.is_ok())
            .map(|s| s.earlier)
            .collect();
        assert_eq!(holding, vec![id_of(project, "L4").unwrap()]);
        assert!(shorts(project), "the retyped arrow L8 meets L5");
    }
}

/// A drawn terminal named like a supply potential gives that name too: a statement can rest on
/// it, and it keeps one standing when the feeds of the name are retyped.
#[test]
fn a_terminal_named_like_the_supply_gives_the_name() {
    let mut d = drawing();
    let (page, a, spare) = (d.page, d.a, d.spare);
    d.doc
        .transact("Terminals", |tx| {
            let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            for (i, name) in ["L4", "L9"].into_iter().enumerate() {
                let t = tx.add_terminal(strip, name)?;
                tx.place_symbol(
                    page,
                    "iec/terminals/terminal",
                    at(180.0 + i as f64 * 20.0, 20.0),
                    vec![Pin::new("1", 0.0, 0.0)],
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
            }
            // Only the terminal gives `L9`.
            let only = tx.add_potential("L9", PotentialKind::Line)?;
            let second = potential(tx, "L5");
            novo_sim::same::state(tx, second, Some(only))
        })
        .unwrap();
    assert!(
        novo_sim::same::statements(d.doc.project())
            .iter()
            .any(|s| s.holds.is_ok() && s.earlier == id_of(d.doc.project(), "L9").unwrap()),
        "a name only a terminal gives can be continued"
    );
    d.doc
        .transact("State L4", |tx| {
            let second = potential(tx, "L5");
            let earlier = potential(tx, "L4");
            novo_sim::same::state(tx, second, Some(earlier))
        })
        .unwrap();
    d.doc
        .transact("Retype", |tx| {
            retype(tx, a, "L8")?;
            retype(tx, spare, "L8")
        })
        .unwrap();
    let project = d.doc.project();
    let holding: Vec<_> = novo_sim::same::statements(project)
        .iter()
        .filter(|s| s.holds.is_ok())
        .map(|s| s.earlier)
        .collect();
    assert_eq!(holding, vec![id_of(project, "L4").unwrap()]);
    assert!(shorts(project), "the retyped arrow L8 meets L5");
}

/// Motor wires `U1 V1 W1` behind a contactor, each stated on its line: the meter reads the
/// lines' volts and amps over the closed contactor, nothing behind the open one, and the design
/// check reports no short.
#[test]
fn the_meter_sees_one_conductor_as_one() {
    let mut doc = Document::default();
    let ((pins, contacts, behind), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let motor_device = tx.add_device(novo_core::DeviceTag::parse("-M1")?, "")?;
            tx.update::<novo_core::Device>(motor_device, |d| {
                d.properties
                    .insert("power_kw".to_owned(), novo_core::Value::Float(4.0));
            })?;
            let motor = tx.place_symbol(
                page,
                "iec/motors/motor_3ph",
                at(100.0, 160.0),
                ["U1", "V1", "W1"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                    .collect(),
                SymbolRole::Device {
                    device: motor_device,
                    main: true,
                },
            )?;
            let (mut pins, mut contacts, mut behind) = (Vec::new(), Vec::new(), Vec::new());
            // A second motor on page 2, fed by the arrows of the stated names.
            let page2 = tx.add_page("2")?;
            let device2 = tx.add_device(novo_core::DeviceTag::parse("-M2")?, "")?;
            tx.update::<novo_core::Device>(device2, |d| {
                d.properties
                    .insert("power_kw".to_owned(), novo_core::Value::Float(4.0));
            })?;
            let motor2 = tx.place_symbol(
                page2,
                "iec/motors/motor_3ph",
                at(100.0, 160.0),
                ["U1", "V1", "W1"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                    .collect(),
                SymbolRole::Device {
                    device: device2,
                    main: true,
                },
            )?;
            for (i, (line, wire)) in [("L1", "U1"), ("L2", "V1"), ("L3", "W1")]
                .into_iter()
                .enumerate()
            {
                let x = 20.0 + i as f64 * 60.0;
                let mut named = |name: &str| {
                    tx.ensure_potential(novo_core::PotentialSpec {
                        name: name.into(),
                        kind: PotentialKind::Line,
                        voltage: Some(400.0),
                    })
                    .map(|p| p.0)
                };
                let (first, second) = (named(line)?, named(wire)?);
                let a = feed(tx, page, x, first)?;
                let b = feed(tx, page, x + 20.0, second)?;
                let contact = tx.place_symbol(
                    page,
                    "iec/contacts/no",
                    at(x, 80.0),
                    vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 16.0)],
                    SymbolRole::Unassigned,
                )?;
                tx.update::<novo_core::SymbolInstance>(contact, |s| {
                    s.pass_through = vec![vec![0, 1]];
                })?;
                tx.connect(Endpoint::pin(a, 0), Endpoint::pin(contact, 0))?;
                tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(b, 0))?;
                tx.connect(Endpoint::pin(b, 0), Endpoint::pin(motor, i as u16))?;
                let c = feed(tx, page2, x, second)?;
                tx.connect(Endpoint::pin(c, 0), Endpoint::pin(motor2, i as u16))?;
                novo_sim::same::state(tx, second, Some(first))?;
                pins.push((Endpoint::pin(a, 0), Endpoint::pin(b, 0)));
                contacts.push(contact);
                behind.push(Endpoint::pin(motor, i as u16));
                behind.push(Endpoint::pin(motor2, i as u16));
            }
            Ok((pins, contacts, behind))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    assert!(
        !novo_checks::check(project)
            .iter()
            .any(|p| p.message.contains("short")),
        "the stated names are no short"
    );
    let read = |closed: bool| {
        let mut poles = PoleState::default();
        for &c in &contacts {
            poles.set(c, 0, closed);
        }
        let analysis = novo_sim::network::analyse(project, &netlist, &poles);
        let volts = |a, b| novo_sim::measure::voltage(&analysis, &netlist, a, b).magnitude();
        let amps = |at| {
            novo_sim::measure::current(
                project,
                &netlist,
                &analysis,
                &poles,
                &Default::default(),
                &Faults::default(),
                at,
            )
            .magnitude()
        };
        (
            [volts(behind[0], behind[2]), volts(pins[1].0, pins[1].1)],
            [amps(pins[0].0), amps(behind[0])],
        )
    };
    let (volts, amps) = read(true);
    assert!(
        (volts[0] - 400.0).abs() < 2.0 && volts[1] < 1.0,
        "{volts:?}"
    );
    // The contact carries both motors, the one on page 2 too.
    assert!(
        amps[1] > 14.0 && (amps[0] - amps[1]).abs() < 0.1,
        "{amps:?}"
    );
    let none = BTreeSet::new();
    let mut shut = PoleState::default();
    for &c in &contacts {
        shut.set(c, 0, true);
    }
    let live = novo_sim::settle(project, &netlist, &shut, &none, &none);
    assert!(
        behind
            .iter()
            .all(|&end| matches!(live.solution.of(&netlist, end), Live::Carries(_))),
        "page 2 is live too"
    );
    let (volts, amps) = read(false);
    assert!(volts[0] < 1.0, "dead behind the open contacts: {volts:?}");
    assert!(amps[0] < 0.01 && amps[1] < 0.01, "{amps:?}");
    let settled = novo_sim::settle(project, &netlist, &PoleState::default(), &none, &none);
    assert!(
        behind
            .iter()
            .all(|&end| !matches!(settled.solution.of(&netlist, end), Live::Carries(_))),
        "Live is dead there too"
    );
}

/// Two contacts feed the same names: the current of a load on a page arrow goes through the one
/// that is closed.
#[test]
fn the_meter_follows_only_the_closed_way_to_an_arrow() {
    let mut doc = Document::default();
    let ((after, contacts), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let page2 = tx.add_page("2")?;
            let device = tx.add_device(novo_core::DeviceTag::parse("-M1")?, "")?;
            tx.update::<novo_core::Device>(device, |d| {
                d.properties
                    .insert("power_kw".to_owned(), novo_core::Value::Float(4.0));
            })?;
            let motor = tx.place_symbol(
                page2,
                "iec/motors/motor_3ph",
                at(100.0, 160.0),
                ["U1", "V1", "W1"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                    .collect(),
                SymbolRole::Device { device, main: true },
            )?;
            let mut after = [Vec::new(), Vec::new()];
            let mut contacts = [Vec::new(), Vec::new()];
            for (i, line) in ["L1", "L2", "L3"].into_iter().enumerate() {
                let x = 20.0 + i as f64 * 60.0;
                let name = tx
                    .ensure_potential(novo_core::PotentialSpec {
                        name: line.into(),
                        kind: PotentialKind::Line,
                        voltage: Some(400.0),
                    })?
                    .0;
                let supply = feed(tx, page, x, name)?;
                for k in 0..2 {
                    let contact = tx.place_symbol(
                        page,
                        "iec/contacts/no",
                        at(x + k as f64 * 20.0, 80.0),
                        vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 16.0)],
                        SymbolRole::Unassigned,
                    )?;
                    tx.update::<novo_core::SymbolInstance>(contact, |s| {
                        s.pass_through = vec![vec![0, 1]];
                    })?;
                    let b = feed(tx, page, x + 10.0 + k as f64 * 20.0, name)?;
                    tx.connect(Endpoint::pin(supply, 0), Endpoint::pin(contact, 0))?;
                    tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(b, 0))?;
                    after[k].push(Endpoint::pin(b, 0));
                    contacts[k].push(contact);
                }
                let c = feed(tx, page2, x, name)?;
                tx.connect(Endpoint::pin(c, 0), Endpoint::pin(motor, i as u16))?;
            }
            Ok((after, contacts))
        })
        .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    for closed in 0..2 {
        let mut poles = PoleState::default();
        for (k, group) in contacts.iter().enumerate() {
            for &c in group {
                poles.set(c, 0, k == closed);
            }
        }
        let analysis = novo_sim::network::analyse(project, &netlist, &poles);
        let amps: Vec<f64> = (0..2)
            .map(|k| {
                novo_sim::measure::current(
                    project,
                    &netlist,
                    &analysis,
                    &poles,
                    &Default::default(),
                    &Faults::default(),
                    after[k][0],
                )
                .magnitude()
            })
            .collect();
        assert!(
            amps[closed] > 7.0 && amps[1 - closed] < 0.01,
            "K{} closed: {amps:?}",
            closed + 1
        );
    }
}

/// Stated again where the Issues line points, the dead statement goes.
#[test]
fn stating_again_or_emptying_clears_the_line() {
    for again in [true, false] {
        let mut d = drawing();
        let b = d.b;
        d.doc.transact("Retype", |tx| retype(tx, b, "L8")).unwrap();
        assert!(asked(d.doc.project()));
        let id = id_of(d.doc.project(), "L8").unwrap();
        let said = novo_sim::same::shown(d.doc.project(), id).expect("shown at the new name");
        assert!(said.holds.is_err());
        d.doc
            .transact("Answer", |tx| {
                novo_sim::same::state(tx, id, again.then_some(said.earlier))
            })
            .unwrap();
        assert!(!asked(d.doc.project()), "again: {again}");
        assert_eq!(shorts(d.doc.project()), !again);
    }
}

/// The other places the Issues line has to be answerable where it points.
#[test]
fn the_line_is_answerable_where_it_points() {
    // The earlier name is merged away: emptying the field clears the line.
    let mut d = drawing();
    d.doc
        .transact("Merge", |tx| {
            let (from, into) = (potential(tx, "L4"), potential(tx, "L6"));
            clash::merge_potential(tx, from, into)
        })
        .unwrap();
    let stating = id_of(d.doc.project(), "L5").unwrap();
    d.doc
        .transact("Empty", |tx| novo_sim::same::state(tx, stating, None))
        .unwrap();
    assert!(!asked(d.doc.project()));

    // The names swap places: the line points at the feed that now has the stating name.
    let mut d = drawing();
    let (a, b) = (d.a, d.b);
    d.doc
        .transact("Swap", |tx| {
            retype(tx, b, "L8")?;
            retype(tx, a, "L5")
        })
        .unwrap();
    let said = novo_sim::same::statements(d.doc.project()).remove(0);
    assert_eq!(
        novo_sim::same::marks(d.doc.project(), &said),
        vec![a.into()]
    );

    // Moved to a name that states something of its own: nothing left to ask.
    let mut d = drawing();
    let (b, other) = (d.b, d.other);
    d.doc
        .transact("State", |tx| {
            let (third, earlier) = (potential(tx, "L6"), potential(tx, "L4"));
            novo_sim::same::state(tx, third, Some(earlier))
        })
        .unwrap();
    d.doc
        .transact("Retype", |tx| retype(tx, b, &name_of(tx.project(), other)))
        .unwrap();
    assert!(!asked(d.doc.project()));
}

fn copied(d: &Drawing) -> Clip {
    let items = [AnyId::Symbol(d.a), AnyId::Symbol(d.b)];
    let wires = d.doc.project().wires().map(|w| AnyId::from(w.id));
    let items: Vec<AnyId> = items.into_iter().chain(wires).collect();
    Clip::capture(d.doc.project(), &items, "drawing", false).unwrap()
}

/// The feeds the paste added, the earlier name first as they stand left to right.
fn pasted(doc: &Document, before: &BTreeSet<SymbolId>) -> (SymbolId, SymbolId) {
    let mut new: Vec<_> = doc
        .project()
        .symbols()
        .filter(|s| !before.contains(&s.id))
        .collect();
    new.sort_by(|a, b| a.placement.origin.x.total_cmp(&b.placement.origin.x));
    (new[0].id, new[1].id)
}

#[test]
fn pasted_and_appended_copies_hold_only_between_two_new_names() {
    for existing in [false, true] {
        for appended in [false, true] {
            let source = drawing();
            let mut target = Document::default();
            let (page, _) = target
                .transact("Page", |tx| {
                    for name in ["L1", "L2", "L3"] {
                        tx.add_potential(name, PotentialKind::Line)?;
                    }
                    if existing {
                        tx.add_potential("L4", PotentialKind::Line)?;
                    }
                    tx.add_page("1")
                })
                .unwrap();
            let before = BTreeSet::new();
            target
                .transact("Bring", |tx| {
                    if appended {
                        let structure = novo_core::DeviceTag::parse("=A2")?;
                        append_project(tx, source.doc.project(), &structure).map(drop)
                    } else {
                        let clip = copied(&source);
                        paste(
                            tx,
                            &clip,
                            page,
                            Point::new(0.0, 0.0),
                            TagMode::NextFree,
                            "t",
                        )
                        .map(drop)
                    }
                })
                .unwrap();
            let (a, b) = pasted(&target, &before);
            let what = format!("existing {existing}, appended {appended}");
            let after = if existing { After::Dead } else { After::Holds };
            expect(&target, a, b, after, &what);
        }
    }
}

/// Inside one project both names are there already: nothing is touched, also after the person
/// emptied the field.
#[test]
fn a_paste_never_states_anything_between_names_the_project_has() {
    let mut d = drawing();
    let clip = copied(&d);
    let id = id_of(d.doc.project(), "L5").unwrap();
    d.doc
        .transact("Empty", |tx| novo_sim::same::state(tx, id, None))
        .unwrap();
    let page = d.page;
    d.doc
        .transact("Paste", |tx| {
            paste(
                tx,
                &clip,
                page,
                Point::new(0.0, 60.0),
                TagMode::NextFree,
                "drawing",
            )
            .map(drop)
        })
        .unwrap();
    assert!(novo_sim::same::statements(d.doc.project()).is_empty());
    assert!(shorts(d.doc.project()));
}

#[test]
fn a_cut_and_pasted_feed_has_to_be_stated_again() {
    let mut d = drawing();
    let (page, a, b) = (d.page, d.a, d.b);
    let clip = Clip::capture(d.doc.project(), &[AnyId::Symbol(b)], "drawing", true).unwrap();
    d.doc
        .transact("Cut", |tx| edit::delete(tx, &[AnyId::Symbol(b)]))
        .unwrap();
    let before: BTreeSet<SymbolId> = d.doc.project().symbols().map(|s| s.id).collect();
    d.doc
        .transact("Paste", |tx| {
            paste(
                tx,
                &clip,
                page,
                Point::new(0.0, 0.0),
                TagMode::Keep,
                "drawing",
            )?;
            let new = tx
                .project()
                .symbols()
                .map(|s| s.id)
                .find(|s| !before.contains(s))
                .unwrap();
            tx.connect(Endpoint::pin(a, 0), Endpoint::pin(new, 0))
                .map(drop)
        })
        .unwrap();
    let new = d.doc.project().symbols().map(|s| s.id).max().unwrap();
    expect(&d.doc, a, new, After::Dead, "cut and paste");
}

#[test]
fn the_default_crane_as_built_has_no_statement_that_is_not_followed() {
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let example =
        novo_examples::external::load_one("crane-kit", "default-crane/example.toml", &read)
            .unwrap();
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &example.spec).unwrap();
    let project = doc.project().clone();
    let all = novo_sim::same::statements(&project);
    assert!(all.len() >= 10, "{}", all.len());
    let dead: Vec<_> = all.iter().filter(|s| s.holds.is_err()).collect();
    assert!(dead.is_empty(), "{dead:?}");
}
