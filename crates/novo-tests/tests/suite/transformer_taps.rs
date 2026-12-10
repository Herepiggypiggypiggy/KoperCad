//! Transformer taps edited per device: each secondary tap is a potential of
//! its own with its voltage, the simulator sees it, and renaming, adding and
//! removing keep the wires on the pins that stay.

use novo_core::{Document, Endpoint, PageId, Placement, Point, PotentialKind, SymbolId, WireId};
use novo_editor::Catalog;
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_editor::sources;
use novo_editor::taps::{self, Tap, Taps};
use novo_sim::PoleState;
use novo_sim::network::analyse;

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

    fn feed(&mut self, name: &str, kind: PotentialKind, volts: Option<f64>) -> SymbolId {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib
            .get(novo_editor::potential::FEED_SYMBOL)
            .unwrap()
            .clone();
        self.x += 200.0;
        let (page, at) = (self.page, Point::new(self.x, 100.0));
        self.doc
            .transact("feed", |tx| {
                let potential = edit::find_or_add_potential(tx, name, kind, volts)?;
                let options = PlaceOptions {
                    potential: Some(potential),
                    ..PlaceOptions::new()
                };
                edit::place(tx, page, &sym, Placement::at(at), &options)
            })
            .unwrap()
            .0
    }

    fn device(&self, sym: SymbolId) -> novo_core::DeviceId {
        match self.doc.project().symbol(sym).unwrap().role {
            novo_core::SymbolRole::Device { device, .. } => device,
            _ => unreachable!(),
        }
    }

    fn taps(&self, t: SymbolId) -> Taps {
        let lib = novo_symbols::Library::builtin().unwrap();
        let key = self.doc.project().symbol(t).unwrap().symbol.0.clone();
        Taps::of_device(self.doc.project(), self.device(t), lib.get(&key).unwrap())
    }

    fn set(&mut self, t: SymbolId, taps: &Taps) -> Result<(), String> {
        let device = self.device(t);
        self.doc
            .transact("taps", |tx| {
                taps::apply(tx, device, taps)?;
                sources::declare_all(tx, &Catalog::builtin())?;
                sources::refresh(tx, &Catalog::builtin())?;
                Ok(())
            })
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn pin_names(&self, t: SymbolId) -> Vec<String> {
        let s = self.doc.project().symbol(t).unwrap();
        s.pins.iter().map(|p| p.name.clone()).collect()
    }

    fn potential_of(&self, w: WireId) -> (String, Option<f64>) {
        let p = self.doc.project();
        let n = p.netlist();
        let wire = p.wire(w).unwrap();
        let net = n.net(n.net_of_wire(wire).unwrap());
        let pot = net.defined.first().and_then(|id| p.potential(*id)).unwrap();
        (pot.name.clone(), pot.voltage)
    }
}

fn typed(b: &mut Bench, t: SymbolId, volts: f64) {
    let device = b.device(t);
    b.doc
        .transact("v", |tx| {
            tx.set_property(device, sources::SECONDARY_VOLTAGE_V, Some(volts.into()))
        })
        .unwrap();
}

#[test]
fn an_added_tap_is_a_potential_with_its_voltage() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.secondary.push(Tap::new("48", Some(48.0)));
    taps.secondary.push(Tap::new("24", Some(24.0)));
    b.set(t, &taps).unwrap();
    assert_eq!(
        b.pin_names(t),
        ["1.1", "1.2", "L+", "48", "24", "L-"],
        "sorted by voltage along the winding"
    );
    let load = b.put("iec/loads/load_1ph");
    let w = b.wire((t, "48"), (load, "L"));
    let rtn = b.wire((t, "L-"), (load, "N"));
    assert_eq!(b.potential_of(w), ("-T1:48".to_owned(), Some(48.0)));
    assert_eq!(b.potential_of(rtn).0, "-T1:L-");
    // The simulator sees 48 V on the tap.
    let p = b.doc.project();
    let netlist = p.netlist();
    let a = analyse(p, &netlist, &PoleState::all_open());
    let net = netlist.net_of(Endpoint::pin(t, 3)).unwrap();
    assert!(
        (a.net(net).magnitude() - 48.0).abs() < 1e-6,
        "{:?}",
        a.net(net)
    );
    assert_eq!(
        p.potentials().find(|q| q.name == "-T1:48").unwrap().kind,
        PotentialKind::Line
    );
}

#[test]
fn renaming_a_tap_keeps_its_wire_and_renames_the_net() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.secondary.push(Tap::new("48", Some(48.0)));
    b.set(t, &taps).unwrap();
    let load = b.put("iec/loads/load_1ph");
    let w = b.wire((t, "48"), (load, "L"));
    let mut taps = b.taps(t);
    let tap = taps.secondary.iter_mut().find(|x| x.name == "48").unwrap();
    tap.name = "50".to_owned();
    tap.voltage = Some(50.0);
    b.set(t, &taps).unwrap();
    assert_eq!(b.potential_of(w), ("-T1:50".to_owned(), Some(50.0)));
    assert!(b.pin_names(t).contains(&"50".to_owned()));
    assert!(!b.pin_names(t).contains(&"48".to_owned()));
}

#[test]
fn removing_a_tap_moves_the_wires_of_the_pins_behind_it() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.secondary.push(Tap::new("48", Some(48.0)));
    taps.secondary.push(Tap::new("24", Some(24.0)));
    b.set(t, &taps).unwrap();
    let load = b.put("iec/loads/load_1ph");
    let on_24 = b.wire((t, "24"), (load, "L"));
    // 48 has no wire: it can go, and 24 and L- move up one pin.
    let mut taps = b.taps(t);
    taps.secondary.retain(|x| x.name != "48");
    b.set(t, &taps).unwrap();
    assert_eq!(b.pin_names(t), ["1.1", "1.2", "L+", "24", "L-"]);
    assert_eq!(b.potential_of(on_24), ("-T1:24".to_owned(), Some(24.0)));
    // 24 has a wire now: it stays.
    let mut taps = b.taps(t);
    taps.secondary.clear();
    let err = b.set(t, &taps).unwrap_err();
    assert!(err.contains("24"), "{err}");
    assert!(b.pin_names(t).contains(&"24".to_owned()), "nothing changed");
}

#[test]
fn a_bad_tap_is_refused_with_its_name() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    for (name, volts) in [
        ("L+", Some(5.0)),
        ("x1", Some(5.0)),
        ("1.1", None),
        ("12", Some(-1.0)),
    ] {
        let mut taps = b.taps(t);
        taps.secondary.push(Tap::new(name, volts));
        assert!(b.set(t, &taps).is_err(), "{name}");
    }
    let mut taps = b.taps(t);
    taps.secondary.push(Tap::new("12", None));
    taps.secondary.push(Tap::new("12", None));
    assert!(b.set(t, &taps).unwrap_err().contains("12"));
}

#[test]
fn centre_tap_and_screen_are_options_of_the_same_editor() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.centre = true;
    taps.pe = true;
    b.set(t, &taps).unwrap();
    assert_eq!(b.pin_names(t), ["1.1", "1.2", "L+", "M", "L-", "PE"]);
    let load = b.put("iec/loads/load_1ph");
    let m = b.wire((t, "M"), (load, "N"));
    let up = b.wire((t, "L+"), (load, "L"));
    assert_eq!(b.potential_of(m).0, "-T1:M");
    assert_eq!(b.potential_of(up), ("-T1:L+".to_owned(), Some(115.0)));
}

#[test]
fn many_taps_do_not_turn_a_single_phase_system_into_three_phase() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    let u = b.put("iec/transformers/transformer_1ph_coil");
    for s in [t, u] {
        typed(&mut b, s, 230.0);
        let mut taps = b.taps(s);
        taps.secondary.push(Tap::new("115", Some(115.0)));
        b.set(s, &taps).unwrap();
    }
    let p = b.doc.project();
    let netlist = p.netlist();
    let a = analyse(p, &netlist, &PoleState::all_open());
    let net = netlist.net_of(Endpoint::pin(t, 3)).unwrap();
    assert!(
        (a.net(net).magnitude() - 115.0).abs() < 1e-6,
        "{:?}",
        a.net(net)
    );
}

/// A transformer rated 380 or 400 V on the primary, 230 V with a 48 V tap on
/// the secondary, supplied `volts` on its `380` tap.
fn supplied(volts: f64, tap: &str) -> (f64, Vec<String>) {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.primary.retain(|x| x.name == "1.2");
    taps.primary.push(Tap::new("380", Some(380.0)));
    taps.primary
        .iter_mut()
        .find(|x| x.name == "1.2")
        .unwrap()
        .voltage = Some(400.0);
    taps.secondary.push(Tap::new("48", Some(48.0)));
    b.set(t, &taps).unwrap();
    let live = b.feed("L", PotentialKind::Line, Some(volts));
    let neutral = b.feed("N", PotentialKind::Neutral, None);
    b.wire((live, "1"), (t, tap));
    b.wire((neutral, "1"), (t, "1.1"));
    let load = b.put("iec/loads/load_1ph");
    b.wire((t, "48"), (load, "L"));
    b.wire((t, "L-"), (load, "N"));
    let p = b.doc.project();
    let netlist = p.netlist();
    let a = analyse(p, &netlist, &PoleState::all_open());
    let i = p.symbol(t).unwrap().pin_index("48").unwrap();
    let net = netlist.net_of(Endpoint::pin(t, i)).unwrap();
    (
        a.net(net).magnitude(),
        a.notes.iter().map(|n| n.text.clone()).collect(),
    )
}

#[test]
fn the_secondary_follows_the_winding_ratio_of_the_tap_the_supply_is_on() {
    // 380 V on the 380 V tap: the stated voltages.
    let (v, _) = supplied(380.0, "380");
    assert!((v - 48.0).abs() < 1e-6, "{v}");
    // 400 V on the 380 V tap: 5.3 % high on every secondary tap.
    let (v, notes) = supplied(400.0, "380");
    assert!((v - 48.0 * 400.0 / 380.0).abs() < 1e-6, "{v}");
    assert!(
        notes.iter().any(|n| n.contains("ideal winding ratio")),
        "{notes:?}"
    );
    // 400 V on the 400 V end (1.2): the stated voltages again.
    let (v, _) = supplied(400.0, "1.2");
    assert!((v - 48.0).abs() < 1e-6, "{v}");
    // 380 V on 1.2: 5 % low.
    let (v, _) = supplied(380.0, "1.2");
    assert!((v - 48.0 * 380.0 / 400.0).abs() < 1e-6, "{v}");
}

#[test]
fn an_unwired_or_unrated_primary_leaves_the_stated_voltages() {
    // No voltage stated on the tap the supply is on: nothing to scale by.
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.secondary.push(Tap::new("48", Some(48.0)));
    b.set(t, &taps).unwrap();
    let live = b.feed("L", PotentialKind::Line, Some(400.0));
    let neutral = b.feed("N", PotentialKind::Neutral, None);
    b.wire((live, "1"), (t, "1.2"));
    b.wire((neutral, "1"), (t, "1.1"));
    let p = b.doc.project();
    let netlist = p.netlist();
    let a = analyse(p, &netlist, &PoleState::all_open());
    let i = p.symbol(t).unwrap().pin_index("48").unwrap();
    let net = netlist.net_of(Endpoint::pin(t, i)).unwrap();
    assert!((a.net(net).magnitude() - 48.0).abs() < 1e-6);
}

#[test]
fn a_tap_added_on_the_primary_keeps_the_secondary_potentials_following_their_device() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    // The outputs were declared when the symbol was placed; L+ moves from pin
    // 2 to pin 3 when a primary tap comes in, and still takes the voltage.
    let mut taps = b.taps(t);
    taps.primary.push(Tap::new("380", Some(380.0)));
    b.set(t, &taps).unwrap();
    typed(&mut b, t, 230.0);
    b.doc
        .transact("refresh", |tx| sources::refresh(tx, &Catalog::builtin()))
        .unwrap();
    let load = b.put("iec/loads/load_1ph");
    let w = b.wire((t, "L+"), (load, "L"));
    assert_eq!(b.potential_of(w), ("-T1:L+".to_owned(), Some(230.0)));
}

fn tap_findings(volts: f64, tap: &str) -> Vec<novo_checks::Problem> {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    typed(&mut b, t, 230.0);
    let mut taps = b.taps(t);
    taps.primary
        .iter_mut()
        .find(|x| x.name == "1.2")
        .unwrap()
        .voltage = Some(400.0);
    taps.primary.push(Tap::new("380", Some(380.0)));
    taps.primary.push(Tap::new("415", Some(415.0)));
    b.set(t, &taps).unwrap();
    let live = b.feed("L", PotentialKind::Line, Some(volts));
    let neutral = b.feed("N", PotentialKind::Neutral, None);
    b.wire((live, "1"), (t, tap));
    b.wire((neutral, "1"), (t, "1.1"));
    novo_checks::check(b.doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::TransformerTap)
        .collect()
}

#[test]
fn a_supply_on_the_wrong_primary_tap_is_reported_with_the_tap_that_fits() {
    // 400 V on the 380 V tap is 5.3 % high; the 400 V end (1.2) fits.
    let f = tap_findings(400.0, "380");
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].severity, novo_checks::Severity::Warning);
    assert!(
        f[0].message.contains("400 V on tap 380 (380 V)")
            && f[0].message.contains("+5.3 %")
            && f[0].message.contains("tap 1.2 (400 V) fits"),
        "{}",
        f[0].message
    );
    // 400 V is 3.6 % under the 415 V tap: inside the tolerance.
    assert!(tap_findings(400.0, "415").is_empty());
    assert!(tap_findings(400.0, "1.2").is_empty());
    // 380 V on 415: 8.4 % low, and 380 fits.
    let f = tap_findings(380.0, "415");
    assert!(
        f[0].message.contains("tap 380 (380 V) fits"),
        "{}",
        f[0].message
    );
}

#[test]
fn a_supply_on_two_primary_taps_and_an_unrated_tap_are_judged_as_they_are() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    let mut taps = b.taps(t);
    taps.primary.push(Tap::new("380", Some(380.0)));
    b.set(t, &taps).unwrap();
    let live = b.feed("L", PotentialKind::Line, Some(400.0));
    let neutral = b.feed("N", PotentialKind::Neutral, None);
    b.wire((live, "1"), (t, "380"));
    b.wire((neutral, "1"), (t, "1.1"));
    let kind = novo_checks::ProblemKind::TransformerTap;
    let on = |b: &Bench| -> Vec<novo_checks::Problem> {
        novo_checks::check(b.doc.project())
            .into_iter()
            .filter(|p| p.kind == kind)
            .collect()
    };
    assert_eq!(on(&b).len(), 1);
    // 1.2 has no stated voltage here, and it is wired too: two taps.
    let live2 = b.feed("L", PotentialKind::Line, Some(400.0));
    b.wire((live2, "1"), (t, "1.2"));
    let f = on(&b);
    assert_eq!(f.len(), 1);
    assert!(
        f[0].message.contains("more than one primary tap"),
        "{}",
        f[0].message
    );
}
