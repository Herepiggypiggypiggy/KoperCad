//! A converter or transformer gives its output only while its wired input carries something:
//! a power supply behind an open breaker, a drive behind an open contactor, a rectifier with no
//! AC are dead on the output side, and the live view shows it. A device whose input is not wired
//! at all stays a plain source (a drawing that shows only the output side).

use novo_core::{Document, Endpoint, PageId, Placement, Point, PotentialKind, SymbolId};
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_editor::potential::FEED_SYMBOL;
use novo_editor::{Catalog, sources};
use novo_sim::{Live, PoleState, solve};

struct Bench {
    doc: Document,
    page: PageId,
    x: f64,
}

impl Bench {
    fn new() -> Self {
        let mut doc = Document::default();
        let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
        Bench { doc, page, x: 0.0 }
    }

    fn put(&mut self, key: &str) -> SymbolId {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib.get(key).unwrap_or_else(|| panic!("{key}")).clone();
        self.x += 200.0;
        let (page, at) = (self.page, Point::new(self.x, 100.0));
        self.doc
            .transact("place", |tx| {
                edit::place(tx, page, &sym, Placement::at(at), &PlaceOptions::new())
            })
            .unwrap()
            .0
    }

    fn feed(&mut self, name: &str, kind: PotentialKind) -> SymbolId {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib.get(FEED_SYMBOL).unwrap().clone();
        self.x += 200.0;
        let (page, at) = (self.page, Point::new(self.x, 100.0));
        self.doc
            .transact("feed", |tx| {
                let potential = edit::find_or_add_potential(tx, name, kind, None)?;
                let options = PlaceOptions {
                    potential: Some(potential),
                    ..PlaceOptions::new()
                };
                edit::place(tx, page, &sym, Placement::at(at), &options)
            })
            .unwrap()
            .0
    }

    fn end(&self, sym: SymbolId, pin: &str) -> Target {
        let s = self.doc.project().symbol(sym).unwrap();
        let i = s.pin_index(pin).unwrap_or_else(|| panic!("no pin {pin}"));
        let e = Endpoint::pin(sym, i);
        Target::Endpoint(e, self.doc.project().endpoint_position(e).unwrap())
    }

    fn wire(&mut self, a: (SymbolId, &str), b: (SymbolId, &str)) {
        let (page, from, to) = (self.page, self.end(a.0, a.1), self.end(b.0, b.1));
        self.doc
            .transact("wire", |tx| edit::draw_wire(tx, page, from, &[], to))
            .unwrap();
    }

    fn declare(&mut self) {
        self.doc
            .transact("declare", |tx| {
                sources::declare_all(tx, &Catalog::builtin())
            })
            .unwrap();
    }

    /// What the net of `pin` carries with the poles of `closed` symbols closed.
    fn live(&self, sym: SymbolId, pin: &str, closed: &[SymbolId]) -> Live {
        let p = self.doc.project();
        let mut state = PoleState::all_open();
        for &c in closed {
            state.set_all(p, c, true);
        }
        let netlist = p.netlist();
        let i = p.symbol(sym).unwrap().pin_index(pin).unwrap();
        solve(p, &netlist, &state)
            .of(&netlist, Endpoint::pin(sym, i))
            .clone()
    }
}

fn is_dc_positive(b: &Bench, live: &Live) -> bool {
    match live {
        Live::Carries(id) => b
            .doc
            .project()
            .potential(*id)
            .is_some_and(|p| p.kind == PotentialKind::DcPositive),
        _ => false,
    }
}

/// L1 and N through a breaker into a 24 V supply.
fn supply_behind_breaker() -> (Bench, SymbolId, SymbolId) {
    let mut b = Bench::new();
    let l1 = b.feed("L1", PotentialKind::Line);
    let n = b.feed("N", PotentialKind::Neutral);
    let q = b.put("iec/protection/mcb_3p");
    let g = b.put("iec/supplies/power_supply_dc");
    b.wire((l1, "1"), (q, "1"));
    b.wire((q, "2"), (g, "L"));
    b.wire((n, "1"), (g, "N"));
    b.declare();
    (b, q, g)
}

#[test]
fn a_power_supply_behind_an_open_breaker_has_no_output() {
    let (b, q, g) = supply_behind_breaker();
    assert_eq!(b.live(g, "L+", &[]), Live::Dead, "breaker open");
    assert_eq!(b.live(g, "L-", &[]), Live::Dead);
    let on = b.live(g, "L+", &[q]);
    assert!(is_dc_positive(&b, &on), "breaker closed: {on:?}");
}

#[test]
fn a_supply_whose_input_is_not_wired_stays_a_source() {
    let mut b = Bench::new();
    let g = b.put("iec/supplies/power_supply_dc");
    b.declare();
    let live = b.live(g, "L+", &[]);
    assert!(is_dc_positive(&b, &live), "{live:?}");
}

#[test]
fn a_second_converter_follows_the_first() {
    let (mut b, q, g) = supply_behind_breaker();
    let d = b.put("iec/supplies/dc_dc_converter");
    b.wire((g, "L+"), (d, "+IN"));
    b.wire((g, "L-"), (d, "-IN"));
    b.declare();
    assert_eq!(b.live(d, "+OUT", &[]), Live::Dead, "supply off");
    let on = b.live(d, "+OUT", &[q]);
    assert!(is_dc_positive(&b, &on), "supply on: {on:?}");
}

#[test]
fn a_rectifier_has_dc_only_while_its_ac_side_is_fed() {
    let mut b = Bench::new();
    let l1 = b.feed("L1", PotentialKind::Line);
    let l2 = b.feed("L2", PotentialKind::Line);
    let q = b.put("iec/protection/mcb_3p");
    let g = b.put("iec/passive/bridge_rectifier");
    b.wire((l1, "1"), (q, "1"));
    b.wire((l2, "1"), (q, "3"));
    b.wire((q, "2"), (g, "~1"));
    b.wire((q, "4"), (g, "~2"));
    b.declare();
    assert_eq!(b.live(g, "+", &[]), Live::Dead);
    assert_eq!(b.live(g, "-", &[]), Live::Dead);
    let on = b.live(g, "+", &[q]);
    assert!(is_dc_positive(&b, &on), "{on:?}");
}

#[test]
fn a_drive_behind_an_open_contactor_has_no_output_phases() {
    let mut b = Bench::new();
    let f = [
        b.feed("L1", PotentialKind::Line),
        b.feed("L2", PotentialKind::Line),
        b.feed("L3", PotentialKind::Line),
    ];
    let k = b.put("iec/contactors/main_3p");
    let d = b.put("iec/drives/frequency_converter");
    for (i, feed) in f.iter().enumerate() {
        let (top, bottom) = (format!("{}", 1 + 2 * i), format!("{}", 2 + 2 * i));
        b.wire((*feed, "1"), (k, &top));
        b.wire((k, &bottom), (d, ["L1", "L2", "L3"][i]));
    }
    b.declare();
    for pin in ["U", "V", "W"] {
        assert_eq!(b.live(d, pin, &[]), Live::Dead, "contactor open, {pin}");
        assert!(
            matches!(b.live(d, pin, &[k]), Live::Carries(_)),
            "contactor closed, {pin}"
        );
    }
}
