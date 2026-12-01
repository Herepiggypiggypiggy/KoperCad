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
