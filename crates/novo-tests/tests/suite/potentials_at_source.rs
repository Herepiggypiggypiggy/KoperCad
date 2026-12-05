//! Potentials at the source, on known circuits: what a wire carries comes from
//! the model (a feed, a drive output, a supply, a transformer secondary, a
//! contactor's poles), never from the names of the pins it ends on.

use novo_checks::potential_look::{Origin, Phase, WirePotential, wire_potential};
use novo_core::{Document, Endpoint, PageId, Placement, Point, PotentialKind, SymbolId, WireId};
use novo_editor::Catalog;
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_editor::potential::FEED_SYMBOL;
use novo_editor::sources;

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

    /// Places a library symbol in its own spot, far from the others.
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

    fn wire(&mut self, a: (SymbolId, &str), b: (SymbolId, &str)) -> WireId {
        let (page, from, to) = (self.page, self.end(a.0, a.1), self.end(b.0, b.1));
        self.doc
            .transact("wire", |tx| edit::draw_wire(tx, page, from, &[], to))
            .unwrap()
            .0
    }

    fn carries(&self, wire: WireId) -> Option<WirePotential> {
        let p = self.doc.project();
        wire_potential(p, &p.netlist(), wire)
    }

    fn declare_all(&mut self) -> usize {
        self.doc
            .transact("declare", |tx| {
                sources::declare_all(tx, &Catalog::builtin())
            })
            .unwrap()
            .0
    }
}

fn names(w: &Option<WirePotential>) -> Vec<String> {
    w.as_ref().map(|w| w.names.clone()).unwrap_or_default()
}

fn mains(b: &mut Bench) -> [SymbolId; 3] {
    [
        b.feed("L1", PotentialKind::Line),
        b.feed("L2", PotentialKind::Line),
        b.feed("L3", PotentialKind::Line),
    ]
}

#[test]
fn contactor_poles_pass_each_phase_on_by_pole_not_by_pin_name() {
    let mut b = Bench::new();
    let [f1, f2, f3] = mains(&mut b);
    let q = b.put("iec/protection/mcb_3p");
    let k = b.put("iec/contactors/main_3p");
    let m = b.put("iec/motors/motor_3ph");
    let feed = b.wire((f1, "1"), (q, "1"));
    b.wire((f2, "1"), (q, "3"));
    b.wire((f3, "1"), (q, "5"));
    // Crossed on purpose: pole 1 goes to the contactor's third pole. The phase
    // follows the wiring, not the numbers on the pins.
    let a = b.wire((q, "2"), (k, "5"));
    let c = b.wire((q, "4"), (k, "3"));
    let d = b.wire((q, "6"), (k, "1"));
    let to_u = b.wire((k, "6"), (m, "U1"));
    let to_v = b.wire((k, "4"), (m, "V1"));
    let to_w = b.wire((k, "2"), (m, "W1"));

    assert_eq!(names(&b.carries(feed)), ["L1"]);
    assert_eq!(b.carries(feed).unwrap().origin, Origin::Declared);
    assert_eq!(names(&b.carries(a)), ["L1"]);
    assert_eq!(names(&b.carries(c)), ["L2"]);
    assert_eq!(names(&b.carries(d)), ["L3"]);
    // Through the contactor: L1 came in on pole 5-6, so it leaves on pin 6.
    assert_eq!(names(&b.carries(to_u)), ["L1"]);
    assert_eq!(names(&b.carries(to_v)), ["L2"]);
    assert_eq!(names(&b.carries(to_w)), ["L3"]);
    assert_eq!(b.carries(to_u).unwrap().origin, Origin::Carried);
    assert_eq!(b.carries(to_u).unwrap().phase, Some(Phase::L1));
    assert_eq!(b.carries(to_w).unwrap().phase, Some(Phase::L3));
}

#[test]
fn a_drive_makes_its_own_three_phase_output() {
    let mut b = Bench::new();
    let [f1, f2, f3] = mains(&mut b);
    let vfd = b.put("iec/drives/frequency_converter");
    let m = b.put("iec/motors/motor_3ph");
    let in1 = b.wire((f1, "1"), (vfd, "L1"));
    b.wire((f2, "1"), (vfd, "L2"));
    b.wire((f3, "1"), (vfd, "L3"));
    let u = b.wire((vfd, "U"), (m, "U1"));
    let v = b.wire((vfd, "V"), (m, "V1"));
    let w = b.wire((vfd, "W"), (m, "W1"));
    // The mains stay L1, the output is the drive's own U, V, W: not L1, L2, L3.
    assert_eq!(names(&b.carries(in1)), ["L1"]);
    assert_eq!(names(&b.carries(u)), ["U"]);
    assert_eq!(names(&b.carries(v)), ["V"]);
    assert_eq!(names(&b.carries(w)), ["W"]);
    for (wire, phase) in [(u, Phase::L1), (v, Phase::L2), (w, Phase::L3)] {
        let c = b.carries(wire).unwrap();
        assert_eq!(c.origin, Origin::Declared);
        assert_eq!(c.phase, Some(phase));
        assert_eq!(c.label, Some(phase.name()));
    }
}

#[test]
fn a_power_supply_makes_24_volts_and_zero_volts() {
    let mut b = Bench::new();
    let l = b.feed("L1", PotentialKind::Line);
    let n = b.feed("N", PotentialKind::Neutral);
    let g = b.put("iec/supplies/power_supply_dc");
    let load = b.put("iec/loads/load_dc");
    b.wire((l, "1"), (g, "L"));
    b.wire((n, "1"), (g, "N"));
    let plus = b.wire((g, "L+"), (load, "+"));
    let zero = b.wire((g, "M"), (load, "-"));
    let p = b.carries(plus).unwrap();
    assert_eq!(p.names, ["+24V"]);
    assert_eq!(p.origin, Origin::Declared);
    assert_eq!(p.voltage, None, "no output voltage stated, so none claimed");
    assert!(p.estimate, "+24V is the usual voltage, not a stated one");
    assert!(!b.carries(zero).unwrap().estimate, "0 V is 0 V");
    // The wire list says so where it names the potential.
    let list = novo_reports::Report::generate(&novo_reports::WireList, b.doc.project());
    let text = format!("{list:?}");
    assert!(text.contains("+24V (estimate)"), "{text}");
    assert!(!text.contains("0V (estimate)"));
    let z = b.carries(zero).unwrap();
    assert_eq!(z.names, ["0V"]);
    assert_eq!(z.label, Some("0 V"));
    assert_eq!(p.label, Some("DC +"));
}

#[test]
fn a_stated_output_voltage_names_the_supply_potential() {
    let mut b = Bench::new();
    let g = b.put("iec/supplies/power_supply_dc");
    let load = b.put("iec/loads/load_dc");
    let w = b.wire((g, "L+"), (load, "+"));
    assert_eq!(
        names(&b.carries(w)),
        ["+24V"],
        "the default, with no voltage claimed"
    );
    let device = match b.doc.project().symbol(g).unwrap().role {
        novo_core::SymbolRole::Device { device, .. } => device,
        _ => unreachable!(),
    };
    // A 12 V part is chosen later: clear the default and declare again.
    b.doc
        .transact("state", |tx| {
            tx.set_property(device, sources::OUTPUT_VOLTAGE_V, Some(12.0.into()))?;
            for pin in 0..5 {
                tx.set_pin_feed(g, pin, None)?;
            }
            Ok(())
        })
        .unwrap();
    assert!(b.carries(w).is_none());
    assert_eq!(b.declare_all(), 2);
    let c = b.carries(w).unwrap();
    assert_eq!(c.names, ["+12V"]);
    assert_eq!(c.voltage, Some(12.0));
    assert!(!c.estimate, "a stated voltage is not an estimate");
}

#[test]
fn a_transformer_secondary_is_its_own_potential() {
    let mut b = Bench::new();
    let l = b.feed("L1", PotentialKind::Line);
    let n = b.feed("N", PotentialKind::Neutral);
    let t = b.put("iec/transformers/transformer_1ph");
    let load = b.put("iec/loads/load_1ph");
    b.wire((l, "1"), (t, "1.1"));
    b.wire((n, "1"), (t, "1.2"));
    let a = b.wire((t, "2.1"), (load, "L"));
    let c = b.carries(a).unwrap();
    assert_eq!(c.origin, Origin::Declared);
    assert_eq!(c.names.len(), 1);
    assert!(c.names[0].ends_with("-2.1"), "{:?}", c.names);
    assert_ne!(c.names[0], "L1", "the secondary is not the primary L1");
}

#[test]
fn a_three_phase_secondary_keeps_its_phases() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_3ph");
    let m = b.put("iec/motors/motor_3ph");
    let u = b.wire((t, "2U"), (m, "U1"));
    let v = b.wire((t, "2V"), (m, "V1"));
    let w = b.wire((t, "2W"), (m, "W1"));
    assert_eq!(b.carries(u).unwrap().phase, Some(Phase::L1));
    assert_eq!(b.carries(v).unwrap().phase, Some(Phase::L2));
    assert_eq!(b.carries(w).unwrap().phase, Some(Phase::L3));
}

#[test]
fn a_soft_starter_hands_the_phases_through_unchanged() {
    let mut b = Bench::new();
    let [f1, f2, f3] = mains(&mut b);
    let s = b.put("iec/drives/soft_starter");
    let m = b.put("iec/motors/motor_3ph");
    b.wire((f1, "1"), (s, "1L1"));
    b.wire((f2, "1"), (s, "3L2"));
    b.wire((f3, "1"), (s, "5L3"));
    let t1 = b.wire((s, "2T1"), (m, "U1"));
    let t2 = b.wire((s, "4T2"), (m, "V1"));
    let t3 = b.wire((s, "6T3"), (m, "W1"));
    assert_eq!(names(&b.carries(t1)), ["L1"]);
    assert_eq!(names(&b.carries(t2)), ["L2"]);
    assert_eq!(names(&b.carries(t3)), ["L3"]);
    assert_eq!(b.carries(t2).unwrap().origin, Origin::Carried);
}

#[test]
fn declare_all_repairs_an_old_drive_and_leaves_hand_drawn_feeds_alone() {
    let mut b = Bench::new();
    let vfd = b.put("iec/drives/frequency_converter");
    let m = b.put("iec/motors/motor_3ph");
    let u = b.wire((vfd, "U"), (m, "U1"));
    let v = b.wire((vfd, "V"), (m, "V1"));
    // A project from before sources: no output feeds on the drive.
    b.doc
        .transact("old", |tx| {
            for pin in 0..8 {
                tx.set_pin_feed(vfd, pin, None)?;
            }
            Ok(())
        })
        .unwrap();
    assert!(b.carries(u).is_none());
    // And a hand-drawn feed on V, the way it used to be done.
    let hand = b.feed("V", PotentialKind::Line);
    b.wire((hand, "1"), (m, "V1"));
    assert_eq!(b.declare_all(), 2, "U and W; V already has its source");
    assert_eq!(names(&b.carries(u)), ["U"]);
    assert_eq!(names(&b.carries(v)), ["V"]);
    assert_eq!(b.declare_all(), 0, "nothing more to declare");
}

#[test]
fn a_wire_with_no_source_has_no_potential_and_no_guess() {
    let mut b = Bench::new();
    let k = b.put("iec/contactors/main_3p");
    let m = b.put("iec/motors/motor_3ph");
    let w = b.wire((k, "2"), (m, "U1"));
    // The pins are called U1 and 2, which a pin-name rule would turn into a
    // phase. With nothing feeding the net, the model says nothing.
    assert!(b.carries(w).is_none());
}
