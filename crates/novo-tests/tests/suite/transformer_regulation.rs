//! Transformer regulation under load: the secondary voltage the simulator
//! gives for a transformer with a rated power, checked against the textbook
//! worked case (1 kVA, 230 V, uk 6 %, ukr 3 %), and the control transformer
//! that sags while its contactors pull in.

use novo_core::{Document, Endpoint, PageId, Placement, Point, SymbolId, WireId};
use novo_editor::Catalog;
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;
use novo_editor::sources;
use novo_sim::PoleState;
use novo_sim::network::{Analysis, analyse};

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

    fn device(&self, sym: SymbolId) -> novo_core::DeviceId {
        match self.doc.project().symbol(sym).unwrap().role {
            novo_core::SymbolRole::Device { device, .. } => device,
            _ => unreachable!(),
        }
    }

    fn set(&mut self, sym: SymbolId, key: &str, v: f64) {
        let device = self.device(sym);
        self.doc
            .transact("prop", |tx| tx.set_property(device, key, Some(v.into())))
            .unwrap();
    }

    fn refresh(&mut self) {
        self.doc
            .transact("sources", |tx| {
                sources::declare_all(tx, &Catalog::builtin())?;
                sources::refresh(tx, &Catalog::builtin())?;
                Ok(())
            })
            .unwrap();
    }

    fn analyse(&self) -> Analysis {
        let p = self.doc.project();
        analyse(p, &p.netlist(), &PoleState::all_open())
    }

    fn voltage(&self, sym: SymbolId, pin: &str) -> f64 {
        let p = self.doc.project();
        let netlist = p.netlist();
        let i = p.symbol(sym).unwrap().pin_index(pin).unwrap();
        let net = netlist.net_of(Endpoint::pin(sym, i)).unwrap();
        analyse(p, &netlist, &PoleState::all_open())
            .net(net)
            .magnitude()
    }
}

/// A transformer with a rating; `uk` and `ukr` are left out when `None`.
fn transformer(b: &mut Bench, va: f64, volts: f64, uk: Option<(f64, f64)>) -> SymbolId {
    let t = b.put("iec/transformers/transformer_1ph_coil");
    b.set(t, sources::SECONDARY_VOLTAGE_V, volts);
    b.set(t, "rated_power_va", va);
    if let Some((uk, ukr)) = uk {
        b.set(t, "uk_percent", uk);
        b.set(t, "ukr_percent", ukr);
    }
    b.refresh();
    t
}

fn lamp(b: &mut Bench, t: SymbolId, watts: f64, volts: f64) -> SymbolId {
    let l = b.put("iec/signalling/lamp");
    b.set(l, "power_w", watts);
    b.set(l, "voltage_v", volts);
    b.wire((t, "L+"), (l, "X1"));
    b.wire((t, "L-"), (l, "X2"));
    l
}

#[test]
fn a_resistive_load_pulls_the_secondary_down_by_the_textbook_amount() {
    let mut b = Bench::new();
    let t = transformer(&mut b, 1000.0, 230.0, Some((6.0, 3.0)));
    // No load: the stated voltage.
    assert!((b.voltage(t, "L+") - 230.0).abs() < 1e-6);
    // A load of 800 W at 230 V: R = 66.125 ohm, Z = 1.587 + j2.749 ohm.
    lamp(&mut b, t, 800.0, 230.0);
    let (r, zr, zx) = (66.125f64, 1.5870, 2.7488);
    let want = 230.0 * r / ((r + zr).powi(2) + zx * zx).sqrt();
    let got = b.voltage(t, "L+");
    assert!((got - want).abs() < 0.05, "{got} vs {want}");
    // The closed form of the textbook, at beta = current / rated current:
    // within a tenth of a percent of the exact solution.
    let a = b.analyse();
    let flow = &a.transformers[0];
    assert!((flow.current - got / r).abs() < 0.01);
    let beta = flow.current / flow.rating.i2();
    let textbook = 230.0 * (1.0 - flow.rating.regulation_pct(beta, 1.0, true) / 100.0);
    assert!((got - textbook).abs() < 0.3, "{got} vs {textbook}");
    assert!((flow.no_load_v - 230.0).abs() < 1e-9);
    assert!((flow.loaded_v - got).abs() < 1e-9);
    assert!(
        flow.load_pct > 70.0 && flow.load_pct < 80.0,
        "{}",
        flow.load_pct
    );
    assert!(flow.inrush_pct.is_none(), "no coil on it");
    // Stated data: nothing is assumed about the transformer.
    assert!(
        !a.notes.iter().any(|n| n.text.contains("regulation:")),
        "{:?}",
        a.notes
    );
}

#[test]
fn missing_data_is_estimated_and_said() {
    let mut b = Bench::new();
    let t = transformer(&mut b, 63.0, 24.0, None);
    lamp(&mut b, t, 40.0, 24.0);
    let a = b.analyse();
    let flow = &a.transformers[0];
    assert!(flow.rating.basis.is_estimate());
    // A small control transformer sags by tens of percent at 40 W of 63 VA.
    assert!(
        flow.loaded_pct() < 92.0 && flow.loaded_pct() > 60.0,
        "{}",
        flow.loaded_pct()
    );
    assert!(
        a.notes.iter().any(|n| n.text.contains("regulation: uk")),
        "{:?}",
        a.notes
    );
}

#[test]
fn a_transformer_without_a_rated_power_stays_ideal_and_says_so() {
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    b.set(t, sources::SECONDARY_VOLTAGE_V, 230.0);
    b.refresh();
    lamp(&mut b, t, 800.0, 230.0);
    let a = b.analyse();
    assert!(a.transformers.is_empty());
    assert!((b.voltage(t, "L+") - 230.0).abs() < 1e-6);
    assert!(a.notes.iter().any(|n| n.text.contains("no rated power")));
}

#[test]
fn closing_a_contactor_coil_sags_a_control_transformer_more() {
    let mut b = Bench::new();
    let t = transformer(&mut b, 100.0, 24.0, Some((12.0, 9.0)));
    // Three contactor coils of 6 VA sealed, as one load of 18 VA.
    let c = b.put("iec/coils/contactor");
    b.set(c, "coil_power_w", 18.0);
    b.set(c, "coil_voltage_v", 24.0);
    b.wire((t, "L+"), (c, "A1"));
    b.wire((t, "L-"), (c, "A2"));
    let a = b.analyse();
    let flow = &a.transformers[0];
    let inrush = flow.inrush_pct.expect("coils on the net");
    assert!(
        inrush < flow.loaded_pct() - 3.0,
        "{inrush} vs {}",
        flow.loaded_pct()
    );
    assert!(inrush > 50.0, "{inrush}");
}

#[test]
fn issues_name_the_sagging_and_the_overloaded_transformer() {
    use novo_checks::{ProblemKind, check};
    let mut b = Bench::new();
    let t = transformer(&mut b, 100.0, 24.0, Some((12.0, 9.0)));
    let c = b.put("iec/coils/contactor");
    b.set(c, "coil_power_w", 30.0);
    b.set(c, "coil_voltage_v", 24.0);
    b.wire((t, "L+"), (c, "A1"));
    b.wire((t, "L-"), (c, "A2"));
    let found: Vec<_> = check(b.doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::TransformerRegulation)
        .collect();
    // 30 VA sealed on 100 VA: the run voltage holds, the pull-in does not.
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("pull in"), "{}", found[0].message);
    // An overloaded and sagging one says both.
    let mut b = Bench::new();
    let t = transformer(&mut b, 10.0, 24.0, Some((12.0, 9.0)));
    lamp(&mut b, t, 40.0, 24.0);
    let found: Vec<_> = check(b.doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::TransformerRegulation)
        .collect();
    assert!(
        found.iter().any(|p| p.message.contains("carries")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|p| p.message.contains("falls to")),
        "{found:?}"
    );
    // A transformer with no rated power is not judged.
    let mut b = Bench::new();
    let t = b.put("iec/transformers/transformer_1ph_coil");
    b.set(t, sources::SECONDARY_VOLTAGE_V, 24.0);
    b.refresh();
    lamp(&mut b, t, 40.0, 24.0);
    assert!(
        check(b.doc.project())
            .iter()
            .all(|p| p.kind != ProblemKind::TransformerRegulation)
    );
}
