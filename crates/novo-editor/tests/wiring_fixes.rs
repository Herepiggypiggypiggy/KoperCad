//! Wiring correctness fixes from the feature tests (SCH-120, SCH-125).

use novo_core::{Document, Endpoint, PageId, Placement, Point, SymbolId, SymbolRole};
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_editor::potential::FEED_SYMBOL;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn setup() -> (Document, PageId) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    (doc, page)
}

fn place(doc: &mut Document, page: PageId, key: &str, at: Point) -> SymbolId {
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(key).unwrap().clone();
    doc.transact("place", |tx| {
        edit::place(tx, page, &sym, Placement::at(at), &PlaceOptions::new())
    })
    .unwrap()
    .0
}

fn pin(doc: &Document, s: SymbolId, name: &str) -> (Endpoint, Point) {
    let sym = doc.project().symbol(s).unwrap();
    let e = Endpoint::pin(s, sym.pin_index(name).unwrap());
    (e, doc.project().endpoint_position(e).unwrap())
}

fn feed_name(doc: &Document, feed: SymbolId) -> String {
    let SymbolRole::PotentialFeed { potential } = doc.project().symbol(feed).unwrap().role else {
        panic!("not a feed")
    };
    doc.project().potential(potential).unwrap().name.clone()
}

#[test]
fn a_wire_open_at_both_ends_is_drawn_on_the_page() {
    let (mut doc, page) = setup();
    let (a, b) = (p(40.0, 40.0), p(40.0, 80.0));
    let wire = doc
        .transact("free wire", |tx| {
            edit::draw_wire(
                tx,
                page,
                Target::Endpoint(Endpoint::Free { at: a }, a),
                &[],
                Target::Endpoint(Endpoint::Free { at: b }, b),
            )
        })
        .expect("a free wire needs no pin")
        .0;
    let w = doc.project().wire(wire).unwrap();
    assert_eq!(w.page, page);
    assert!(matches!(w.from, Endpoint::Free { .. }));
    assert!(matches!(w.to, Endpoint::Free { .. }));
}

#[test]
fn a_feed_wired_onto_another_feeds_net_is_refused_and_nothing_is_renamed() {
    let (mut doc, page) = setup();
    let l1 = place(&mut doc, page, FEED_SYMBOL, p(0.0, 0.0));
    let l2 = place(&mut doc, page, FEED_SYMBOL, p(80.0, 0.0));
    let lamp = place(&mut doc, page, "iec/signalling/lamp", p(40.0, 80.0));
    let (lamp_pin, lamp_at) = pin(&doc, lamp, "X1");
    let (f1, f1_at) = (Endpoint::pin(l1, 0), pin_at(&doc, l1));
    let (f2, f2_at) = (Endpoint::pin(l2, 0), pin_at(&doc, l2));
    assert_eq!(feed_name(&doc, l1), "L1");
    assert_eq!(feed_name(&doc, l2), "L2");
    doc.transact("wire L1", |tx| {
        edit::draw_wire(
            tx,
            page,
            Target::Endpoint(f1, f1_at),
            &[],
            Target::Endpoint(lamp_pin, lamp_at),
        )
    })
    .unwrap();
    let before = doc.undo_depth();
    let err = doc
        .transact("wire L2", |tx| {
            edit::draw_wire(
                tx,
                page,
                Target::Endpoint(f2, f2_at),
                &[],
                Target::Endpoint(lamp_pin, lamp_at),
            )
        })
        .expect_err("L2 onto the L1 net is a short");
    assert!(err.to_string().contains("L1"), "{err}");
    assert!(err.to_string().contains("L2"), "{err}");
    assert_eq!(doc.undo_depth(), before);
    assert_eq!(feed_name(&doc, l1), "L1");
    assert_eq!(feed_name(&doc, l2), "L2");
}

fn pin_at(doc: &Document, feed: SymbolId) -> Point {
    doc.project()
        .endpoint_position(Endpoint::pin(feed, 0))
        .unwrap()
}

mod more {
    use novo_core::{
        DeviceTag, Document, Endpoint, PageId, Pin, Placement, Point, PotentialKind, SymbolRole,
        TerminalKind,
    };
    use novo_editor::Editor;
    use novo_editor::potential;
    use novo_editor::tool::ConnectMode;

    const TOL: f64 = 1.5;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn setup(mode: ConnectMode) -> (Document, PageId, Editor) {
        let mut doc = Document::default();
        let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
        let mut editor = Editor::default();
        editor.set_connect_mode(mode);
        (doc, page, editor)
    }

    fn strip_names(doc: &Document) -> Vec<(i64, String)> {
        let strip = novo_terminals::strips(doc.project())[0];
        doc.project()
            .terminals_of_strip(strip)
            .iter()
            .map(|t| (t.order, t.name.clone()))
            .collect()
    }

    #[test]
    fn a_terminal_drawn_before_the_first_takes_number_1_and_the_rest_shift() {
        let (mut doc, page, mut editor) = setup(ConnectMode::Never);
        editor.auto_connect = false;
        editor.begin_place("iec/terminals/terminal", None);
        for y in [48.0, 64.0, 80.0] {
            editor.click(&mut doc, page, p(40.0, y), TOL);
        }
        let before: Vec<String> = strip_names(&doc).into_iter().map(|(_, n)| n).collect();
        assert_eq!(before, ["1", "2", "3"]);
        // One pitch above the first.
        editor.click(&mut doc, page, p(40.0, 32.0), TOL);
        let after: Vec<String> = strip_names(&doc).into_iter().map(|(_, n)| n).collect();
        assert_eq!(after, ["1", "2", "3", "4"], "{after:?}");
        // The new one is the first in strip order and the drawn-first symbol
        // keeps its place: the symbol at y 32 is terminal 1, the one at 48 is 2.
        let at = |y: f64| {
            let s = doc
                .project()
                .symbols()
                .find(|s| (s.placement.origin.y - y).abs() < 1e-9)
                .unwrap();
            let SymbolRole::Terminal { terminals } = &s.role else {
                panic!("not a terminal")
            };
            doc.project().terminal(terminals[0]).unwrap().name.clone()
        };
        assert_eq!(at(32.0), "1");
        assert_eq!(at(48.0), "2");
        assert_eq!(at(80.0), "4");
    }

    #[test]
    fn a_pe_wire_turns_its_terminal_into_pe_when_the_potential_changes_after_wiring() {
        let mut doc = Document::default();
        let (feed, terminal) = doc
            .transact("circuit", |tx| {
                let page = tx.add_page("1")?;
                let l1 = tx.add_potential("L1", PotentialKind::Line)?;
                let feed = tx.place_symbol(
                    page,
                    potential::FEED_SYMBOL,
                    Placement::at(p(40.0, 0.0)),
                    vec![Pin::new("1", 0.0, 8.0)],
                    SymbolRole::PotentialFeed { potential: l1 },
                )?;
                let strip = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
                let t = tx.add_terminal(strip, "1")?;
                let symbol = tx.place_symbol(
                    page,
                    "iec/terminals/terminal",
                    Placement::at(p(40.0, 24.0)),
                    novo_terminals::terminal_pins(8.0),
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(symbol, 0))?;
                Ok((feed, t))
            })
            .unwrap()
            .0;
        let spec = potential::PotentialSpec::new("PE", PotentialKind::ProtectiveEarth, None);
        doc.transact("PE", |tx| {
            potential::set_feed_potential(tx, &[feed], &spec, &potential::FeedSymbols::default())
        })
        .unwrap();
        assert_eq!(
            doc.project().terminal(terminal).unwrap().kind,
            TerminalKind::ProtectiveEarth
        );
    }

    #[test]
    fn accept_all_draws_every_proposed_connection_in_one_undo_step() {
        let (mut doc, page, mut editor) = setup(ConnectMode::Ask);
        editor.begin_place("iec/protection/fuse_3p", None);
        editor.click(&mut doc, page, p(40.0, 40.0), TOL);
        editor.begin_place("iec/contactors/main_3p", None);
        editor.click(&mut doc, page, p(40.0, 120.0), TOL);
        assert_eq!(editor.proposals().len(), 3);
        let depth = doc.undo_depth();
        assert_eq!(editor.accept_all_proposals(&mut doc), 3);
        assert_eq!(doc.project().wires().count(), 3);
        assert_eq!(doc.undo_depth(), depth + 1);
        assert!(editor.proposals().is_empty());
    }

    #[test]
    fn escape_on_a_free_wire_started_by_a_double_click_goes_back_to_selecting() {
        let (mut doc, page, mut editor) = setup(ConnectMode::Never);
        editor.begin_implicit_wire();
        editor.hover(&doc, page, p(40.0, 40.0), TOL);
        assert!(editor.key(&mut doc, novo_editor::EditorKey::StartFree, &[]));
        assert!(editor.cancel_step());
        assert!(!editor.tool_active(), "back to Select after one Esc");
        // A wire the person chose Connect for stays in Connect.
        editor.begin_wire();
        editor.hover(&doc, page, p(40.0, 40.0), TOL);
        assert!(editor.key(&mut doc, novo_editor::EditorKey::StartFree, &[]));
        assert!(editor.cancel_step());
        assert!(editor.tool_active());
    }

    #[test]
    fn number_automatically_names_the_feeds_l1_l2_l3_left_to_right() {
        let mut doc = Document::default();
        let feeds = doc
            .transact("feeds", |tx| {
                let page = tx.add_page("1")?;
                let mut ids = Vec::new();
                for (x, name) in [(80.0, "L1"), (0.0, "L3"), (40.0, "L2")] {
                    let pot = tx.add_potential(name, PotentialKind::Line)?;
                    ids.push(tx.place_symbol(
                        page,
                        potential::FEED_SYMBOL,
                        Placement::at(p(x, 0.0)),
                        vec![Pin::new("1", 0.0, 8.0)],
                        SymbolRole::PotentialFeed { potential: pot },
                    )?);
                }
                Ok(ids)
            })
            .unwrap()
            .0;
        let changed = doc
            .transact("Number feeds", |tx| potential::renumber_feeds(tx, &feeds))
            .unwrap()
            .0;
        assert_eq!(changed, 2, "the middle one was already L2");
        let name = |s| {
            let SymbolRole::PotentialFeed { potential } = doc.project().symbol(s).unwrap().role
            else {
                panic!()
            };
            doc.project().potential(potential).unwrap().name.clone()
        };
        // Left to right: x 0, 40, 80 are L1, L2, L3.
        assert_eq!(name(feeds[1]), "L1");
        assert_eq!(name(feeds[2]), "L2");
        assert_eq!(name(feeds[0]), "L3");
    }
}

#[test]
fn a_wire_that_ties_two_phases_of_one_motor_together_is_refused() {
    let (mut doc, page) = setup();
    let motor = place(&mut doc, page, "iec/motors/motor_3ph", p(100.0, 100.0));
    let (u, u_at) = pin(&doc, motor, "U1");
    let (v, v_at) = pin(&doc, motor, "V1");
    let free = |doc: &mut Document, from: (Endpoint, Point), to: Point| {
        doc.transact("feeder", |tx| {
            edit::draw_wire(
                tx,
                page,
                Target::Endpoint(from.0, from.1),
                &[],
                Target::Endpoint(Endpoint::Free { at: to }, to),
            )
        })
        .unwrap()
    };
    free(&mut doc, (u, u_at), p(u_at.x, u_at.y - 40.0));
    free(&mut doc, (v, v_at), p(v_at.x, v_at.y - 60.0));
    let wires = doc.project().wires().count();
    let err = doc
        .transact("short", |tx| {
            edit::draw_wire(
                tx,
                page,
                Target::Endpoint(u, u_at),
                &[],
                Target::Endpoint(v, v_at),
            )
        })
        .expect_err("two phases of one motor on one net");
    assert!(err.to_string().contains("two phases of one motor"), "{err}");
    assert_eq!(doc.project().wires().count(), wires);
}

fn coil_key() -> &'static str {
    "iec/coils/relay"
}

#[test]
fn a_wire_between_two_coils_goes_round_a_third_coil_between_them() {
    let (mut doc, page) = setup();
    let k1 = place(&mut doc, page, coil_key(), p(80.0, 40.0));
    let k3 = place(&mut doc, page, coil_key(), p(80.0, 100.0));
    let k2 = place(&mut doc, page, coil_key(), p(80.0, 160.0));
    let ((e1, a), (e2, b)) = (pin(&doc, k1, "A2"), pin(&doc, k2, "A1"));
    assert!(
        a.y < doc.project().symbol(k3).unwrap().pin_position(0).unwrap().y
            && b.y > doc.project().symbol(k3).unwrap().pin_position(1).unwrap().y,
        "the third coil lies between the two pins"
    );
    let wire = doc
        .transact("wire", |tx| {
            edit::draw_wire(
                tx,
                page,
                Target::Endpoint(e1, a),
                &[],
                Target::Endpoint(e2, b),
            )
        })
        .unwrap()
        .0;
    let through = |doc: &Document| {
        let pts = novo_editor::geometry::wire_points(doc.project(), wire).unwrap();
        let k = doc.project().symbol(k3).unwrap();
        let ys: Vec<f64> = (0..k.pins.len())
            .map(|i| k.pin_position(i as u16).unwrap().y)
            .collect();
        let (top, bottom) = (ys[0].min(ys[1]), ys[0].max(ys[1]));
        let x = k.pin_position(0).unwrap().x;
        pts.windows(2).any(|s| {
            (s[0].x - s[1].x).abs() < 1e-6
                && (s[0].x - x).abs() < 3.0
                && s[0].y.min(s[1].y) < bottom
                && s[0].y.max(s[1].y) > top
        })
    };
    assert!(!through(&doc), "the wire runs through the third coil");
    // Re-route keeps it clear too.
    doc.transact("reroute", |tx| edit::reroute(tx, wire))
        .unwrap();
    assert!(!through(&doc), "Re-route puts it back through the coil");
}

#[test]
fn a_second_wire_that_only_repeats_the_first_wires_first_leg_is_refused() {
    let (mut doc, page) = setup();
    let k1 = place(&mut doc, page, coil_key(), p(80.0, 80.0));
    let (pin_e, at) = pin(&doc, k1, "A1");
    let corner = p(at.x, at.y - 20.0);
    let far = p(at.x - 30.0, at.y - 20.0);
    // First wire: pin up to a corner and on to the left.
    doc.transact("first", |tx| {
        edit::draw_wire(
            tx,
            page,
            Target::Endpoint(pin_e, at),
            &[corner],
            Target::Endpoint(Endpoint::Free { at: far }, far),
        )
    })
    .unwrap();
    // Second wire from the same pin to the first wire's corner.
    let first_wire = doc.project().wires().next().unwrap().id;
    let second = doc.transact("second", |tx| {
        edit::draw_wire(
            tx,
            page,
            Target::Endpoint(pin_e, at),
            &[],
            Target::Wire(first_wire, corner),
        )
    });
    assert!(
        second.is_err(),
        "a coincident copy of the first leg is drawn"
    );
}

#[test]
fn a_plug_and_a_socket_from_the_palette_are_connectors() {
    let (mut doc, page) = setup();
    for (i, key) in [
        "iec/terminals/plug",
        "iec/terminals/socket",
        "iec/terminals/plug_3p_pe",
    ]
    .into_iter()
    .enumerate()
    {
        let s = place(&mut doc, page, key, p(40.0 + 40.0 * i as f64, 60.0));
        let device = doc.project().symbol(s).unwrap().device().unwrap();
        assert_eq!(
            doc.project().device(device).unwrap().kind,
            novo_core::DeviceKind::Connector,
            "{key}"
        );
    }
}

#[test]
fn an_earth_symbol_wired_to_a_pin_gives_that_net_the_pe_potential() {
    let (mut doc, page) = setup();
    let earth = place(&mut doc, page, "iec/earth/earth", p(40.0, 120.0));
    let motor = place(&mut doc, page, "iec/coils/relay", p(100.0, 40.0));
    let (pe_pin, at) = pin(&doc, motor, "A2");
    let earth_pin = (Endpoint::pin(earth, 0), pin_at(&doc, earth));
    doc.transact("wire", |tx| {
        edit::draw_wire(
            tx,
            page,
            Target::Endpoint(earth_pin.0, earth_pin.1),
            &[],
            Target::Endpoint(pe_pin, at),
        )
    })
    .unwrap();
    let potential = doc
        .project()
        .netlist()
        .potential_of(pe_pin)
        .expect("the motor's PE pin is on the earth net");
    assert_eq!(doc.project().potential(potential).unwrap().name, "PE");
}

mod number_feeds {
    use super::*;
    use novo_core::PotentialKind;
    use novo_editor::potential::{self, FeedSymbols};

    fn row(
        count: usize,
        kind: PotentialKind,
        name: &str,
        column: bool,
    ) -> (Document, Vec<SymbolId>) {
        let mut doc = Document::default();
        let feeds = doc
            .transact("feeds", |tx| {
                let page = tx.add_page("1")?;
                let mut ids = Vec::new();
                // Placed right to left (or bottom to top) so drawing order is not creation order.
                for i in (0..count).rev() {
                    let at = if column {
                        p(0.0, 40.0 * i as f64)
                    } else {
                        p(40.0 * i as f64, 0.0)
                    };
                    let pot = tx.add_potential(format!("{name}{i}"), kind)?;
                    ids.push(tx.place_symbol(
                        page,
                        potential::FEED_SYMBOL,
                        Placement::at(at),
                        vec![novo_core::Pin::new("1", 0.0, 8.0)],
                        SymbolRole::PotentialFeed { potential: pot },
                    )?);
                }
                Ok(ids)
            })
            .unwrap()
            .0;
        (doc, feeds)
    }

    fn names(doc: &Document, feeds: &[SymbolId]) -> Vec<String> {
        let mut at: Vec<(f64, f64, String)> = feeds
            .iter()
            .map(|&f| {
                let s = doc.project().symbol(f).unwrap();
                (
                    s.placement.origin.x,
                    s.placement.origin.y,
                    feed_name(doc, f),
                )
            })
            .collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        at.into_iter().map(|a| a.2).collect()
    }

    fn run(doc: &mut Document, feeds: &[SymbolId]) -> usize {
        doc.transact("Number feeds", |tx| {
            potential::number_feeds(tx, feeds, &FeedSymbols::default())
        })
        .unwrap()
        .0
        .unwrap()
    }

    #[test]
    fn one_to_five_feeds_get_l1_l2_l3_then_pe_then_n_only_at_five() {
        let want: [&[&str]; 5] = [
            &["L1"],
            &["L1", "L2"],
            &["L1", "L2", "L3"],
            &["L1", "L2", "L3", "PE"],
            &["L1", "L2", "L3", "N", "PE"],
        ];
        for (i, want) in want.iter().enumerate() {
            let (mut doc, feeds) = row(i + 1, PotentialKind::Line, "X", false);
            run(&mut doc, &feeds);
            assert_eq!(names(&doc, &feeds), *want, "{} feeds", i + 1);
        }
    }

    #[test]
    fn a_column_reads_top_to_bottom_and_the_whole_run_is_one_undo_step() {
        let (mut doc, feeds) = row(4, PotentialKind::Line, "X", true);
        let before = doc.undo_depth();
        run(&mut doc, &feeds);
        let mut at: Vec<(f64, String)> = feeds
            .iter()
            .map(|&f| {
                (
                    doc.project().symbol(f).unwrap().placement.origin.y,
                    feed_name(&doc, f),
                )
            })
            .collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        let got: Vec<String> = at.into_iter().map(|a| a.1).collect();
        assert_eq!(got, ["L1", "L2", "L3", "PE"]);
        assert_eq!(doc.undo_depth(), before + 1);
        doc.undo().unwrap();
        assert!(feed_name(&doc, feeds[0]).starts_with('X'));
    }

    #[test]
    fn dc_feeds_get_l_plus_and_m() {
        let (mut doc, feeds) = row(2, PotentialKind::DcPositive, "D", false);
        run(&mut doc, &feeds);
        assert_eq!(names(&doc, &feeds), ["L+", "M"]);
        let (mut doc, feeds) = row(5, PotentialKind::DcPositive, "D", false);
        let r = doc
            .transact("n", |tx| {
                potential::number_feeds(tx, &feeds, &FeedSymbols::default())
            })
            .unwrap()
            .0;
        assert!(r.is_err());
    }
}
