//! Potentials, conductors, windings and displayed tags read from the netlist.

use novo_checks::crane::adapter::{Extras, from_project_with};
use novo_checks::crane::{Finding, Phase, Settings, run};
use novo_core::*;

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn at(x: f64, y: f64) -> Placement {
    Placement::at(Point::new(x, y))
}

fn only<'a>(f: &'a [Finding], id: &str) -> Vec<&'a Finding> {
    f.iter().filter(|x| x.check == id).collect()
}

struct B<'a, 'b> {
    tx: &'a mut Tx<'b>,
    page: PageId,
    x: f64,
}

impl B<'_, '_> {
    fn sym(&mut self, key: &str, names: &[&str], role: SymbolRole) -> SymbolId {
        self.x += 20.0;
        let pins = names
            .iter()
            .enumerate()
            .map(|(i, p)| Pin::new(*p, i as f64 * 8.0, 0.0))
            .collect();
        self.tx
            .place_symbol(self.page, key, at(self.x, 10.0), pins, role)
            .unwrap()
    }

    fn pot(
        &mut self,
        name: &str,
        kind: PotentialKind,
        volts: f64,
        class: Option<&str>,
    ) -> PotentialId {
        let id = self.tx.add_potential(name, kind).unwrap();
        self.tx
            .update::<Potential>(id, |p| p.voltage = Some(volts))
            .unwrap();
        if let Some(c) = class {
            self.tx
                .set_property(id, "crane.class", Some(Value::Text(c.into())))
                .unwrap();
        }
        id
    }

    fn feed(&mut self, potential: PotentialId) -> SymbolId {
        self.sym(
            "iec/connectivity/potential_feed",
            &["1"],
            SymbolRole::PotentialFeed { potential },
        )
    }

    fn dev(&mut self, t: &str, props: &[(&str, Value)]) -> DeviceId {
        let d = self.tx.add_device(tag(t), "").unwrap();
        for (k, v) in props {
            self.tx.set_property(d, *k, Some(v.clone())).unwrap();
        }
        d
    }

    fn pole(&mut self, device: DeviceId) -> SymbolId {
        let s = self.sym(
            "iec/contacts/no",
            &["13", "14"],
            SymbolRole::Device {
                device,
                main: false,
            },
        );
        self.tx
            .update::<SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])
            .unwrap();
        s
    }

    fn wire(&mut self, a: SymbolId, i: u16, b: SymbolId, j: u16) {
        self.tx
            .connect(Endpoint::pin(a, i), Endpoint::pin(b, j))
            .unwrap();
    }
}

fn kind(k: &str) -> Value {
    Value::Text(k.into())
}

fn build(f: impl FnOnce(&mut B<'_, '_>)) -> Project {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let mut b = B { tx, page, x: 0.0 };
        f(&mut b);
        Ok(())
    })
    .unwrap();
    p
}

fn model(p: &Project) -> novo_checks::crane::Model {
    from_project_with(p, &Extras::default())
}

#[test]
fn motor_windings_get_three_phases_also_through_a_reversing_pair() {
    let p = build(|b| {
        let (l1, l2, l3) = (
            b.pot("L1", PotentialKind::Line, 400.0, None),
            b.pot("L2", PotentialKind::Line, 400.0, None),
            b.pot("L3", PotentialKind::Line, 400.0, None),
        );
        let (f1, f2, f3) = (b.feed(l1), b.feed(l2), b.feed(l3));
        let m = b.dev("-M1", &[("crane.kind", kind("motor"))]);
        let ku = b.dev("-KU", &[]);
        let kd = b.dev("-KD", &[]);
        let motor = b.sym(
            "iec/motors/motor_3ph",
            &["1U", "1V", "1W"],
            SymbolRole::Device {
                device: m,
                main: true,
            },
        );
        // U straight; V and W each from both an up pole and a down pole with L2 and L3 swapped.
        let (u_up, v_up, w_up) = (b.pole(ku), b.pole(ku), b.pole(ku));
        let (v_dn, w_dn) = (b.pole(kd), b.pole(kd));
        b.wire(f1, 0, u_up, 0);
        b.wire(u_up, 1, motor, 0);
        b.wire(f2, 0, v_up, 0);
        b.wire(f3, 0, v_dn, 0);
        b.wire(v_up, 1, motor, 1);
        b.wire(v_dn, 1, motor, 1);
        b.wire(f3, 0, w_up, 0);
        b.wire(f2, 0, w_dn, 0);
        b.wire(w_up, 1, motor, 2);
        b.wire(w_dn, 1, motor, 2);
    });
    let m = model(&p);
    assert_eq!(m.windings.len(), 1);
    let ph = m.windings[0].phases;
    assert!(ph.iter().all(Option::is_some));
    assert_ne!(ph[1], ph[2]);
    assert!(only(&run(&m, &Settings::default()), "C14").is_empty());
}

#[test]
fn two_connections_on_one_phase_are_reported() {
    let p = build(|b| {
        let l1 = b.pot("L1", PotentialKind::Line, 400.0, None);
        let l2 = b.pot("L2", PotentialKind::Line, 400.0, None);
        let (f1, f2) = (b.feed(l1), b.feed(l2));
        let m = b.dev("-M1", &[("crane.kind", kind("motor"))]);
        let motor = b.sym(
            "iec/motors/motor_3ph",
            &["U1", "V1", "W1"],
            SymbolRole::Device {
                device: m,
                main: true,
            },
        );
        b.wire(f1, 0, motor, 0);
        b.wire(f2, 0, motor, 1);
        b.wire(f2, 0, motor, 2);
    });
    let m = model(&p);
    assert_eq!(m.windings[0].winding, "1");
    assert_eq!(only(&run(&m, &Settings::default()), "C14").len(), 1);
    let _ = Phase::L1;
}

#[test]
fn a_short_between_two_potentials_is_two_sources() {
    let p = build(|b| {
        let a = b.pot("L1", PotentialKind::Line, 400.0, None);
        let c = b.pot("C", PotentialKind::Line, 48.0, None);
        let (fa, fc) = (b.feed(a), b.feed(c));
        b.wire(fa, 0, fc, 0);
    });
    let f = run(&model(&p), &Settings::default());
    let c09 = only(&f, "C09");
    assert_eq!(c09.len(), 2, "{c09:#?}");
    assert!(c09.iter().any(|x| x.message.contains("sources")));
    assert!(c09.iter().any(|x| x.message.contains("voltages")));
}

#[test]
fn voltage_class_must_sit_on_its_function_code() {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let supply = tx.add_page("1")?;
        let ctl = tx.add_page("2")?;
        tx.update::<Page>(supply, |pg| pg.structure = tag("=SUP"))?;
        tx.update::<Page>(ctl, |pg| pg.structure = tag("=CTL"))?;
        let mut b = B {
            tx,
            page: supply,
            x: 0.0,
        };
        let l1 = b.pot("L1", PotentialKind::Line, 400.0, None);
        b.feed(l1);
        // Control voltage fed on the supply page, supply voltage fed on the control page.
        let c = b.pot("C", PotentialKind::Line, 48.0, Some("control"));
        b.feed(c);
        b.page = ctl;
        let l2 = b.pot("L2", PotentialKind::Line, 400.0, None);
        b.feed(l2);
        Ok(())
    })
    .unwrap();
    let extras = Extras {
        codes: Some(("=SUP".into(), "=CTL".into())),
        ..Extras::default()
    };
    let m = from_project_with(&p, &extras);
    let f = run(&m, &Settings::default());
    assert_eq!(only(&f, "C10").len(), 2, "{f:#?}");
    // Without the profile codes the check has nothing to compare with.
    assert!(only(&run(&model(&p), &Settings::default()), "C10").is_empty());
}

fn pe_project(neutral_switch: Option<bool>, pe_switch: bool) -> Project {
    build(|b| {
        let pe = b.pot("PE", PotentialKind::ProtectiveEarth, 0.0, None);
        let n = b.pot("N", PotentialKind::Neutral, 230.0, None);
        let (fpe, fn_) = (b.feed(pe), b.feed(n));
        let load = b.dev("-X9", &[("crane.neutral", Value::Text("external".into()))]);
        let load_sym = b.sym(
            "iec/loads/load",
            &["N", "PE"],
            SymbolRole::Device {
                device: load,
                main: true,
            },
        );
        if let Some(allowed) = neutral_switch {
            let q = b.dev("-Q0", &[("crane.switches_neutral", Value::Bool(allowed))]);
            let pole = b.pole(q);
            b.wire(fn_, 0, pole, 0);
            b.wire(pole, 1, load_sym, 0);
        } else {
            b.wire(fn_, 0, load_sym, 0);
        }
        if pe_switch {
            let q = b.dev("-Q1", &[]);
            let pole = b.pole(q);
            b.wire(fpe, 0, pole, 0);
            b.wire(pole, 1, load_sym, 1);
        } else {
            b.wire(fpe, 0, load_sym, 1);
        }
    })
}

#[test]
fn switched_pe_or_neutral_is_a_break_unless_the_switch_is_marked() {
    let f = |p| run(&model(&p), &Settings::default());
    assert!(only(&f(pe_project(None, false)), "C11").is_empty());
    let pe_broken = f(pe_project(None, true));
    assert_eq!(only(&pe_broken, "C11").len(), 1);
    assert!(only(&pe_broken, "C11")[0].message.contains("-Q1"));
    assert_eq!(only(&f(pe_project(Some(false), false)), "C11").len(), 1);
    assert!(only(&f(pe_project(Some(true), false)), "C11").is_empty());
}

#[test]
fn neutral_use_follows_the_device_marking() {
    let ok = run(&model(&pe_project(None, false)), &Settings::default());
    assert!(only(&ok, "C16").is_empty());
    let p = build(|b| {
        let n = b.pot("N", PotentialKind::Neutral, 230.0, None);
        let fn_ = b.feed(n);
        let d = b.dev("-K1", &[]);
        let s = b.sym(
            "iec/coils/relay",
            &["A1", "A2"],
            SymbolRole::Device {
                device: d,
                main: true,
            },
        );
        b.wire(fn_, 0, s, 1);
    });
    let f = run(&model(&p), &Settings::default());
    assert_eq!(only(&f, "C16").len(), 1);
}

#[test]
fn transformers_and_carriers_do_not_count_as_other_neutral_users() {
    let one = |key: &str, props: &[(&str, Value)]| {
        let p = build(|b| {
            let n = b.pot("N", PotentialKind::Neutral, 230.0, None);
            let fn_ = b.feed(n);
            let d = b.dev("-K1", props);
            let s = b.sym(
                key,
                &["A1", "A2"],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            );
            b.wire(fn_, 0, s, 1);
        });
        only(&run(&model(&p), &Settings::default()), "C16").len()
    };
    assert_eq!(one("iec/coils/relay", &[]), 1);
    assert_eq!(
        one(
            "iec/transformers/transformer_1ph",
            &[("crane.kind", Value::Text("transformer".into()))]
        ),
        0
    );
    assert_eq!(one("iec/modules/pe_link", &[]), 0);
    assert_eq!(one("iec/modules/converter_ac_dc", &[]), 0);
    assert_eq!(
        one(
            "iec/modules/module_box_6",
            &[("crane.neutral", Value::Text("carrier".into()))]
        ),
        0
    );
    assert_eq!(one("iec/terminals/terminal", &[]), 0);
}

#[test]
fn coil_sides_follow_potential_classes() {
    let build_coil = |second: &str| {
        build(|b| {
            let c = b.pot("C", PotentialKind::Line, 48.0, Some("control"));
            let z = b.pot("Z", PotentialKind::Line, 0.0, Some("zero"));
            let (fc, fz) = (b.feed(c), b.feed(z));
            let d = b.dev("-K1", &[]);
            let s = b.sym(
                "iec/coils/relay",
                &["A1", "A2"],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            );
            b.wire(fc, 0, s, 0);
            b.wire(if second == "zero" { fz } else { fc }, 0, s, 1);
        })
    };
    assert!(
        only(
            &run(&model(&build_coil("zero")), &Settings::default()),
            "C15"
        )
        .is_empty()
    );
    assert_eq!(
        only(
            &run(&model(&build_coil("control")), &Settings::default()),
            "C15"
        )
        .len(),
        1
    );
    // No potential carries a class: the data is missing, the check stays silent.
    let none = build(|b| {
        let d = b.dev("-K1", &[]);
        b.sym(
            "iec/coils/relay",
            &["A1", "A2"],
            SymbolRole::Device {
                device: d,
                main: true,
            },
        );
    });
    assert!(model(&none).coil_supplies.is_empty());
}

#[test]
fn displayed_tags_are_compared_with_the_device() {
    let p = build(|b| {
        let d = b.dev("=F2-K1", &[]);
        let s = b.sym(
            "iec/coils/relay",
            &["A1", "A2"],
            SymbolRole::Device {
                device: d,
                main: true,
            },
        );
        b.tx.update::<Page>(b.page, |pg| pg.structure = tag("=F1"))
            .unwrap();
        // The literal text shows the product tag only; the device sits under another function.
        b.tx.add_text(
            b.page,
            TextContent::Literal { text: "-K1".into() },
            TextPlacement::default(),
            Some(AnyId::from(s)),
        )
        .unwrap();
    });
    let m = model(&p);
    assert_eq!(m.displayed_tags.len(), 1);
    assert_eq!(m.displayed_tags[0].device_function, "=F2");
    let f = run(&m, &Settings::default());
    assert_eq!(only(&f, "B05").len(), 1);
    // The automatic tag text includes the function: no finding.
    let auto = build(|b| {
        let d = b.dev("=F2-K1", &[]);
        let s = b.sym(
            "iec/coils/relay",
            &["A1", "A2"],
            SymbolRole::Device {
                device: d,
                main: true,
            },
        );
        b.tx.update::<Page>(b.page, |pg| pg.structure = tag("=F1"))
            .unwrap();
        b.tx.add_text(
            b.page,
            TextContent::DeviceTag,
            TextPlacement::default(),
            Some(AnyId::from(s)),
        )
        .unwrap();
    });
    assert!(only(&run(&model(&auto), &Settings::default()), "B05").is_empty());
}

#[test]
fn a_source_declared_on_a_pin_gives_way_to_a_feed_drawn_on_the_same_net() {
    let mut p = build(|b| {
        let c0 = b.pot("C0", PotentialKind::Neutral, 24.0, None);
        let f = b.feed(c0);
        let t = b.dev("-T1", &[]);
        let tr = b.sym(
            "iec/transformers/transformer_1ph",
            &["L+", "L-"],
            SymbolRole::Device {
                device: t,
                main: true,
            },
        );
        b.wire(f, 0, tr, 1);
        // The pin also declares a source of its own.
        let own = b.pot("-T1:L-", PotentialKind::Neutral, 24.0, None);
        b.tx.set_property(own, "source.pin", Some(Value::Text("1:1".into())))
            .unwrap();
        b.tx.set_pin_feed(tr, 1, Some(own)).unwrap();
    });
    let m = model(&p);
    assert!(m.nets.iter().all(|n| n.sources.len() < 2), "{:?}", m.nets);
    // Two drawn feeds on one net are still two sources.
    p.transact("second", |tx| {
        let pg = tx.add_page("2")?;
        let mut b = B {
            tx,
            page: pg,
            x: 0.0,
        };
        let a = b.pot("A", PotentialKind::Line, 400.0, None);
        let c = b.pot("B", PotentialKind::Line, 400.0, None);
        let (fa, fb) = (b.feed(a), b.feed(c));
        b.wire(fa, 0, fb, 0);
        Ok(())
    })
    .unwrap();
    assert!(model(&p).nets.iter().any(|n| n.sources.len() == 2));
}

#[test]
fn a_residual_current_device_carries_the_neutral_but_not_the_earth() {
    let with = |on_neutral: bool| {
        build(|b| {
            let pe = b.pot("PE", PotentialKind::ProtectiveEarth, 0.0, None);
            let n = b.pot("N", PotentialKind::Neutral, 230.0, None);
            let (fpe, fn_) = (b.feed(pe), b.feed(n));
            let load = b.dev("-X9", &[("crane.neutral", Value::Text("external".into()))]);
            let load_sym = b.sym(
                "iec/loads/load",
                &["N", "PE"],
                SymbolRole::Device {
                    device: load,
                    main: true,
                },
            );
            let q = b.dev("-F1", &[("crane.kind", kind("rcbo"))]);
            let pole = b.pole(q);
            let (src, dst) = if on_neutral { (fn_, 0) } else { (fpe, 1) };
            b.wire(src, 0, pole, 0);
            b.wire(pole, 1, load_sym, dst);
            if on_neutral {
                b.wire(fpe, 0, load_sym, 1);
            } else {
                b.wire(fn_, 0, load_sym, 0);
            }
        })
    };
    let f = |p| run(&model(&p), &Settings::default());
    assert!(only(&f(with(true)), "C11").is_empty());
    assert_eq!(only(&f(with(false)), "C11").len(), 1);
}
