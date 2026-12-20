//! Group E facts traced through the netlist, and the documentation facts, on small projects.

use novo_checks::crane::adapter::{Extras, from_project_with};
use novo_checks::crane::{Finding, Settings, Severity, run};
use novo_core::*;

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn at(x: f64, y: f64) -> Placement {
    Placement::at(Point::new(x, y))
}

fn pins(n: &[&str]) -> Vec<Pin> {
    n.iter()
        .enumerate()
        .map(|(i, p)| Pin::new(*p, i as f64 * 8.0, 0.0))
        .collect()
}

struct B<'a, 'b> {
    tx: &'a mut Tx<'b>,
    page: PageId,
    x: f64,
}

impl B<'_, '_> {
    fn dev(&mut self, t: &str, kind: &str, props: &[(&str, &str)]) -> DeviceId {
        let d = self.tx.add_device(tag(t), "").unwrap();
        self.tx
            .set_property(d, "crane.kind", Some(Value::Text(kind.into())))
            .unwrap();
        for (k, v) in props {
            self.tx
                .set_property(d, *k, Some(Value::Text((*v).into())))
                .unwrap();
        }
        d
    }

    fn sym(&mut self, key: &str, names: &[&str], role: SymbolRole) -> SymbolId {
        self.x += 20.0;
        self.tx
            .place_symbol(self.page, key, at(self.x, 10.0), pins(names), role)
            .unwrap()
    }

    fn feed(&mut self, name: &str, kind: PotentialKind) -> SymbolId {
        let potential = self.tx.add_potential(name, kind).unwrap();
        self.sym(
            "iec/connectivity/potential_feed",
            &["1"],
            SymbolRole::PotentialFeed { potential },
        )
    }

    /// A switched pole: pins 0 and 1 pass the potential.
    fn contact(&mut self, device: DeviceId) -> SymbolId {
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

    fn coil(&mut self, device: DeviceId) -> SymbolId {
        self.sym(
            "iec/coils/relay",
            &["A1", "A2"],
            SymbolRole::Device { device, main: true },
        )
    }

    fn wire(&mut self, a: SymbolId, i: u16, b: SymbolId, j: u16) {
        self.tx
            .connect(Endpoint::pin(a, i), Endpoint::pin(b, j))
            .unwrap();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    Bypass,
}

/// A motor fed through K1, whose coil is fed through the safety relay contact.
fn estop_project(fault: Fault) -> Project {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let mut b = B { tx, page, x: 0.0 };
        let (m, k1, ks) = (
            b.dev("-M1", "motor", &[]),
            b.dev("-K1", "contactor", &[]),
            b.dev("-KS", "safety_relay", &[]),
        );
        let l1 = b.feed("L1", PotentialKind::Line);
        let k1_pole = b.contact(k1);
        let motor = b.sym(
            "iec/motors/motor_3ph",
            &["U1", "PE"],
            SymbolRole::Device {
                device: m,
                main: true,
            },
        );
        b.wire(l1, 0, k1_pole, 0);
        b.wire(k1_pole, 1, motor, 0);
        let ctl = b.feed("C", PotentialKind::Line);
        let zero = b.feed("Z", PotentialKind::Line);
        let coil = b.coil(k1);
        let safe = b.contact(ks);
        b.wire(ctl, 0, safe, 0);
        b.wire(safe, 1, coil, 0);
        b.wire(zero, 0, coil, 1);
        if fault == Fault::Bypass {
            let by = b.dev("-S9", "switch", &[]);
            let bypass = b.contact(by);
            b.wire(ctl, 0, bypass, 0);
            b.wire(bypass, 1, coil, 0);
        }
        Ok(())
    })
    .unwrap();
    p
}

fn only<'a>(f: &'a [Finding], id: &str) -> Vec<&'a Finding> {
    f.iter().filter(|x| x.check == id).collect()
}

#[test]
fn estop_path_is_traced_to_the_safety_relay() {
    let p = estop_project(Fault::None);
    let m = from_project_with(&p, &Extras::default());
    assert_eq!(m.safety_relays, ["-KS"]);
    assert_eq!(m.motor_supplies.len(), 1);
    let c = &m.motor_supplies[0].contactors;
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].tag, "-K1");
    assert_eq!(c[0].enable_paths, vec![vec!["-KS".to_owned()]]);
    assert!(only(&run(&m, &Settings::default()), "E01").is_empty());
}

#[test]
fn a_bypass_of_the_safety_relay_is_found() {
    let m = from_project_with(&estop_project(Fault::Bypass), &Extras::default());
    assert_eq!(m.motor_supplies[0].contactors[0].enable_paths.len(), 2);
    let f = run(&m, &Settings::default());
    let e = only(&f, "E01");
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].severity, Severity::Error);
    assert_eq!(e[0].subject, "-M1");
}

#[test]
fn a_motor_without_any_contactor_in_its_supply_is_reported() {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let mut b = B { tx, page, x: 0.0 };
        let m = b.dev("-M1", "motor", &[]);
        let l1 = b.feed("L1", PotentialKind::Line);
        let motor = b.sym(
            "iec/motors/motor_3ph",
            &["U1"],
            SymbolRole::Device {
                device: m,
                main: true,
            },
        );
        b.wire(l1, 0, motor, 0);
        Ok(())
    })
    .unwrap();
    let f = run(
        &from_project_with(&p, &Extras::default()),
        &Settings::default(),
    );
    assert!(only(&f, "E01")[0].message.contains("no contactor"));
}

/// Up and down contactors of hoist `h`; the fault contact sits in the up circuit, and also in
/// the down circuit when `in_down`.
fn hoist_project(in_down: bool) -> Project {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let mut b = B { tx, page, x: 0.0 };
        let fault = b.dev(
            "-F1",
            "fault_contact",
            &[("crane.unit", "h"), ("crane.fault", "overload")],
        );
        let up = b.dev(
            "-KU",
            "contactor",
            &[("crane.unit", "h"), ("crane.direction", "up")],
        );
        let down = b.dev(
            "-KD",
            "contactor",
            &[("crane.unit", "h"), ("crane.direction", "down")],
        );
        let ctl = b.feed("C", PotentialKind::Line);
        let zero = b.feed("Z", PotentialKind::Line);
        let f_up = b.contact(fault);
        let f_dn = b.contact(fault);
        let (cu, cd) = (b.coil(up), b.coil(down));
        b.wire(ctl, 0, f_up, 0);
        b.wire(f_up, 1, cu, 0);
        b.wire(zero, 0, cu, 1);
        if in_down {
            b.wire(ctl, 0, f_dn, 0);
            b.wire(f_dn, 1, cd, 0);
        } else {
            b.wire(ctl, 0, cd, 0);
        }
        b.wire(zero, 0, cd, 1);
        Ok(())
    })
    .unwrap();
    p
}

#[test]
fn a_fault_that_blocks_hoisting_only_is_clean() {
    let m = from_project_with(&hoist_project(false), &Extras::default());
    assert_eq!(m.hoist_faults.len(), 1);
    assert!(m.hoist_faults[0].blocks_hoisting && !m.hoist_faults[0].blocks_lowering);
    assert!(only(&run(&m, &Settings::default()), "E02").is_empty());
}

#[test]
fn a_fault_that_also_blocks_lowering_is_reported() {
    let m = from_project_with(&hoist_project(true), &Extras::default());
    assert!(m.hoist_faults[0].blocks_lowering);
    let f = run(&m, &Settings::default());
    assert_eq!(only(&f, "E02").len(), 1);
}

#[test]
fn property_driven_safety_devices_are_read() {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        let mut b = B { tx, page, x: 0.0 };
        b.dev(
            "-KT",
            "ptc_relay",
            &[("crane.monitors", "-M1, -M2"), ("crane.supplied", "after")],
        );
        b.dev(
            "-H1",
            "lamp",
            &[
                ("crane.required_states", "rest,estop"),
                ("crane.states", "rest"),
            ],
        );
        b.dev("-S5", "limit", &[("crane.cuts", "hoist up")]);
        b.dev(
            "-B1",
            "safety_contact",
            &[
                ("crane.channel", "A"),
                ("crane.function", "estop"),
                ("crane.cable", "-W1"),
            ],
        );
        b.dev(
            "-B2",
            "safety_contact",
            &[
                ("crane.channel", "B"),
                ("crane.function", "estop"),
                ("crane.cable", "-W1"),
            ],
        );
        Ok(())
    })
    .unwrap();
    let m = from_project_with(&p, &Extras::default());
    assert_eq!(
        m.monitored_motors,
        Some(vec!["-M1".to_owned(), "-M2".to_owned()])
    );
    assert_eq!(m.safety_channels.len(), 2);
    let f = run(&m, &Settings::default());
    for id in ["E04", "E05", "E06", "E07"] {
        assert_eq!(only(&f, id).len(), 1, "{id}: {f:#?}");
    }
    // No thermal relay at all means the data is unknown, not "unmonitored".
    let none = from_project_with(&estop_project(Fault::None), &Extras::default());
    assert_eq!(none.monitored_motors, None);
    assert!(only(&run(&none, &Settings::default()), "E03").is_empty());
}

#[test]
fn documentation_and_structure_facts_need_extras() {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let a = tx.add_page("1")?;
        tx.update::<Page>(a, |pg| pg.title = "Open points".into())?;
        let r = tx.add_page("2")?;
        tx.update::<Page>(r, |pg| {
            pg.title = "Terminal diagram".into();
            pg.kind = PageKind::Generated {
                generator: "terminals".into(),
            };
        })?;
        tx.add_text(
            a,
            TextContent::Literal {
                text: "NOTE: AUTOMATICALLY GENERATED".into(),
            },
            TextPlacement::default(),
            None,
        )?;
        tx.add_device(tag("=SUP+C1-K1"), "")?;
        Ok(())
    })
    .unwrap();
    assert!(
        from_project_with(&p, &Extras::default())
            .documentation
            .is_none()
    );
    assert!(
        from_project_with(&p, &Extras::default())
            .structure
            .is_none()
    );
    let extras = Extras {
        documentation: Some((true, false)),
        standard_codes: Some(vec!["=SUP".into(), "+C1".into()]),
        structure_table: vec!["=SUP".into()],
        ..Extras::default()
    };
    let m = from_project_with(&p, &extras);
    let d = m.documentation.as_ref().unwrap();
    assert!(
        d.open_points_page && d.generated_stamp_left && d.design_report_present && !d.lists_present
    );
    assert_eq!(d.report_pages, ["Terminal diagram"]);
    let s = m.structure.as_ref().unwrap();
    assert_eq!(s.used, ["+C1", "=SUP"]);
    let f = run(&m, &Settings::default());
    // +C1 is missing from the table; H05 stamp, H06 reports (contents etc.), H07 lists.
    assert_eq!(only(&f, "H01").len(), 1);
    assert_eq!(only(&f, "H05").len(), 1);
    assert_eq!(only(&f, "H07").len(), 1);
    assert_eq!(only(&f, "H04").len(), 0);
    // "Terminal diagram" is matched by the required report of that name.
    assert!(
        only(&f, "H06")
            .iter()
            .all(|x| !x.message.contains("terminal diagram"))
    );
}
