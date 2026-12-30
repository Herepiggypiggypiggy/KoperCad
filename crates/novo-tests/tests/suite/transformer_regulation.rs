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
    y: f64,
}

impl Bench {
    fn new() -> Self {
        let mut doc = Document::default();
        let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
        Bench {
            doc,
            page,
            x: 0.0,
            y: 100.0,
        }
    }

    fn put(&mut self, key: &str) -> SymbolId {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib.get(key).unwrap_or_else(|| panic!("{key}")).clone();
        self.x += 200.0;
        let (page, at) = (self.page, Point::new(self.x, self.y));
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

    fn feed(
        &mut self,
        name: &str,
        kind: novo_core::PotentialKind,
        volts: Option<f64>,
        ik_ka: Option<f64>,
    ) -> SymbolId {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib
            .get(novo_editor::potential::FEED_SYMBOL)
            .unwrap()
            .clone();
        self.x += 200.0;
        let (page, at) = (self.page, Point::new(self.x, self.y));
        self.doc
            .transact("feed", |tx| {
                let potential = edit::find_or_add_potential(tx, name, kind, volts)?;
                if let Some(ik) = ik_ka {
                    tx.set_property(potential, "short_circuit_ka", Some(ik.into()))?;
                }
                let options = PlaceOptions {
                    potential: Some(potential),
                    ..PlaceOptions::new()
                };
                edit::place(tx, page, &sym, Placement::at(at), &options)
            })
            .unwrap()
            .0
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
    assert!(
        found[0].message.contains("pulling in"),
        "{}",
        found[0].message
    );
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

#[test]
fn the_supply_behind_the_primary_adds_to_the_drop() {
    use novo_core::PotentialKind;
    let mut b = Bench::new();
    let t = transformer(&mut b, 1000.0, 230.0, Some((6.0, 3.0)));
    let live = b.feed("L", PotentialKind::Line, Some(230.0), Some(1.0));
    let neutral = b.feed("N", PotentialKind::Neutral, None, None);
    b.wire((live, "1"), (t, "1.2"));
    b.wire((neutral, "1"), (t, "1.1"));
    lamp(&mut b, t, 800.0, 230.0);
    // The supply: 230 V / 1 kA = 0.23 ohm, X/R 10, same voltage on both
    // sides, so the factor is 1.
    let z = 0.23f64;
    let rs = z / (1.0f64 + 100.0).sqrt();
    let (r, zr, zx) = (66.125f64, 1.5870 + rs, 2.7488 + 10.0 * rs);
    let want = 230.0 * r / ((r + zr).powi(2) + zx * zx).sqrt();
    let got = b.voltage(t, "L+");
    assert!((got - want).abs() < 0.06, "{got} vs {want}");
    let a = b.analyse();
    let flow = &a.transformers[0];
    assert_eq!(flow.upstream_ik_ka, Some(1.0));
    assert!((flow.secondary_ik_ka - 230.0 / (zr.hypot(zx)) / 1000.0).abs() < 1e-4);
    assert!(
        a.notes
            .iter()
            .any(|n| n.text.contains("supply behind the primary"))
    );
}

fn three_phase(b: &mut Bench, group: Option<&str>) -> SymbolId {
    let t = b.put("iec/transformers/transformer_3ph_coil");
    b.set(t, sources::SECONDARY_VOLTAGE_V, 400.0);
    b.set(t, "rated_power_va", 400_000.0);
    b.set(t, "uk_percent", 4.0);
    b.set(t, "ukr_percent", 1.0);
    if let Some(g) = group {
        let device = b.device(t);
        b.doc
            .transact("group", |tx| {
                tx.set_property(device, "vector_group", Some(g.into()))
            })
            .unwrap();
    }
    b.refresh();
    t
}

#[test]
fn the_vector_group_shifts_the_secondary_and_sets_the_earth_fault_current() {
    let mut b = Bench::new();
    let t = three_phase(&mut b, Some("Dyn11"));
    let p = b.doc.project();
    let netlist = p.netlist();
    let a = analyse(p, &netlist, &PoleState::all_open());
    let arg = |pin: &str| {
        let i = p.symbol(t).unwrap().pin_index(pin).unwrap();
        let net = netlist.net_of(Endpoint::pin(t, i)).unwrap();
        a.net(net).ac.arg().to_degrees()
    };
    // Clock 11: the secondary lags 330 degrees, which is 30 ahead.
    let wrap = |d: f64| (d + 540.0).rem_euclid(360.0) - 180.0;
    assert!((wrap(arg("2U") - 30.0)).abs() < 0.5, "{}", arg("2U"));
    assert!(
        (wrap(arg("2V") - (30.0 - 120.0))).abs() < 0.5,
        "{}",
        arg("2V")
    );
    assert!(
        (wrap(arg("2W") - (30.0 + 120.0))).abs() < 0.5,
        "{}",
        arg("2W")
    );
    // Ik3 at 400 V, uk 4 %: 14.43 kA; Dyn11 gives the same to earth.
    let flow = &a.transformers[0];
    assert!(
        (flow.secondary_ik_ka - 14.434).abs() < 0.02,
        "{}",
        flow.secondary_ik_ka
    );
    assert!((flow.ik1_ka.unwrap() - 14.434).abs() < 0.03);
    assert_eq!(flow.group.unwrap().clock, 11);
    // A star-star group limits it: Z0 is ten times Z1.
    let mut b = Bench::new();
    three_phase(&mut b, Some("Yyn0"));
    let a = b.analyse();
    assert!(a.transformers[0].ik1_ka.unwrap() < 5.0);
    // No group: said, and no shift.
    let mut b = Bench::new();
    three_phase(&mut b, None);
    let a = b.analyse();
    assert!(a.transformers[0].ik1_ka.is_none());
    assert!(a.notes.iter().any(|n| n.text.contains("no vector group")));
}

/// A 1 kVA 230 V transformer behind a one-pole breaker of `amps` and curve
/// `curve`, supplied 230 V.
fn behind_breaker(amps: f64, curve: &str) -> Vec<String> {
    use novo_checks::{ProblemKind, check};
    use novo_core::PotentialKind;
    let mut b = Bench::new();
    let t = transformer(&mut b, 1000.0, 230.0, Some((6.0, 3.0)));
    let q = b.put("iec/protection/mcb_1p");
    b.set(q, "rated_current_a", amps);
    let device = b.device(q);
    b.doc
        .transact("curve", |tx| {
            tx.set_property(device, "trip_curve", Some(curve.into()))
        })
        .unwrap();
    let live = b.feed("L", PotentialKind::Line, Some(230.0), None);
    let neutral = b.feed("N", PotentialKind::Neutral, None, None);
    b.wire((live, "1"), (q, "1"));
    b.wire((q, "2"), (t, "1.2"));
    b.wire((neutral, "1"), (t, "1.1"));
    lamp(&mut b, t, 100.0, 230.0);
    check(b.doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::TransformerRegulation)
        .map(|p| p.message)
        .collect()
}

#[test]
fn magnetising_inrush_is_judged_against_the_breaker_ahead() {
    // 1 kVA at 230 V: 4.35 A rated, inrush 13 x = 56 A at first, decaying
    // in 0.1 s. A 6 A B breaker (magnetic 18 to 30 A) trips on it; a 6 A D
    // breaker (60 A or more) does not.
    let b6 = behind_breaker(6.0, "B");
    assert!(
        b6.iter()
            .any(|m| m.contains("magnetising inrush") && m.contains("will trip")),
        "{b6:?}"
    );
    let d6 = behind_breaker(6.0, "D");
    assert!(
        !d6.iter().any(|m| m.contains("magnetising inrush")),
        "{d6:?}"
    );
}

#[test]
fn contactors_on_their_own_wires_pull_in_one_at_a_time() {
    let sag = |coils: usize| {
        let mut b = Bench::new();
        let t = transformer(&mut b, 100.0, 24.0, Some((12.0, 9.0)));
        // Each behind its own contact, so each has its own wire to pull in on.
        let mut last: Option<(SymbolId, SymbolId)> = None;
        for i in 0..coils {
            // A row each, chained from the row above, so no wires run along each other.
            b.y = 100.0 + 120.0 * (i + 1) as f64;
            b.x = 37.0 * i as f64;
            let k = b.put("iec/contacts/no");
            let c = b.put("iec/coils/contactor");
            b.set(c, "coil_power_w", 6.0);
            b.set(c, "coil_voltage_v", 24.0);
            match last {
                None => {
                    b.wire((t, "L+"), (k, "13"));
                    b.wire((t, "L-"), (c, "A2"));
                }
                Some((k0, c0)) => {
                    b.wire((k0, "13"), (k, "13"));
                    b.wire((c0, "A2"), (c, "A2"));
                }
            }
            b.wire((k, "14"), (c, "A1"));
            last = Some((k, c));
        }
        let p = b.doc.project();
        let mut closed = PoleState::all_open();
        for symbol in p.symbols() {
            closed.set_all(p, symbol.id, true);
        }
        let a = analyse(p, &p.netlist(), &closed);
        a.transformers[0].inrush_pct.expect("coils on the net")
    };
    // Five more coils only add their sealed draw, not five more inrushes.
    let (one, six) = (sag(1), sag(6));
    assert!(one - six < 8.0, "one {one}, six {six}");
}

/// Buttons on their own rows, each switching `per_button` 6 VA coils.
fn buttons(va: f64, buttons: usize, per_button: usize) -> (Bench, SymbolId) {
    commanded(va, buttons, per_button, "iec/operators/pushbutton_no")
}

/// The same with any hand-operated contact as the command.
fn commanded(va: f64, buttons: usize, per_button: usize, command: &str) -> (Bench, SymbolId) {
    let mut b = Bench::new();
    let t = transformer(&mut b, va, 24.0, Some((12.0, 9.0)));
    let mut rail: Option<(SymbolId, SymbolId)> = None;
    for i in 0..buttons {
        let mut last = None;
        for j in 0..per_button {
            b.y = 100.0 + 120.0 * (i * per_button + j + 1) as f64;
            b.x = 37.0 * (i * per_button + j) as f64;
            let c = b.put("iec/coils/contactor");
            b.set(c, "coil_power_w", 6.0);
            b.set(c, "coil_voltage_v", 24.0);
            match rail {
                None => {
                    b.wire((t, "L-"), (c, "A2"));
                }
                Some((_, c0)) => {
                    b.wire((c0, "A2"), (c, "A2"));
                }
            }
            match last {
                // The first coil of a button hangs behind it, the next ones behind an
                // auxiliary contact of the one before.
                None => {
                    let k = b.put(command);
                    match rail {
                        None => b.wire((t, "L+"), (k, "13")),
                        Some((k0, _)) => b.wire((k0, "13"), (k, "13")),
                    };
                    b.wire((k, "14"), (c, "A1"));
                    rail = Some((k, c));
                    last = Some(k);
                }
                Some(k) => {
                    b.wire((k, "14"), (c, "A1"));
                    rail = rail.map(|(k0, _)| (k0, c));
                }
            }
        }
    }
    (b, t)
}

fn closed_analysis(b: &Bench) -> Analysis {
    let p = b.doc.project();
    let mut state = PoleState::all_open();
    for symbol in p.symbols() {
        state.set_all(p, symbol.id, true);
    }
    analyse(p, &p.netlist(), &state)
}

#[test]
fn coils_one_button_switches_pull_in_together() {
    let flow = |per_button| {
        let (b, _) = buttons(100.0, 6 / per_button, per_button);
        closed_analysis(&b).transformers[0].clone()
    };
    let (alone, three) = (flow(1), flow(3));
    assert_eq!(alone.pull_in.unwrap().together, 1);
    assert_eq!(three.pull_in.unwrap().together, 3);
    assert_eq!(three.pull_in.unwrap().untraced, 0);
    assert!(three.inrush_pct.unwrap() < alone.inrush_pct.unwrap() - 5.0);
}

#[test]
fn a_transformer_too_small_for_one_command_still_warns() {
    use novo_checks::{ProblemKind, check};
    let found = |va: f64| {
        let (b, _) = buttons(va, 2, 3);
        check(b.doc.project())
            .into_iter()
            .filter(|p| p.kind == ProblemKind::TransformerRegulation)
            .map(|p| p.message)
            .collect::<Vec<_>>()
    };
    assert!(found(630.0).is_empty(), "{:?}", found(630.0));
    let small = found(63.0);
    assert!(
        small
            .iter()
            .any(|m| m.contains("3 coils pulling in together")),
        "{small:?}"
    );
}

/// Selectors left on all close their coils in the same instant when power comes back.
#[test]
fn selectors_left_on_pull_in_together_at_power_up() {
    let (b, _) = commanded(100.0, 2, 2, "iec/operators/selector_no");
    let pull_in = closed_analysis(&b).transformers[0].pull_in.unwrap();
    assert_eq!(pull_in.together, 4);
}
