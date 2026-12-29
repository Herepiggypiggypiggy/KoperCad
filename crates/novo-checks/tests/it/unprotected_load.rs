//! A load or socket fed with no protective device upstream.

use novo_checks::{Problem, ProblemKind, check};
use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, Result, SymbolId,
    SymbolInstance, SymbolRole, Tx, Value,
};

fn place(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    key: &str,
    y: f64,
    names: &[&str],
    role: SymbolRole,
) -> Result<SymbolId> {
    let pins = names
        .iter()
        .enumerate()
        .map(|(i, n)| Pin {
            name: (*n).into(),
            offset: Point::new(8.0 * i as f64, 0.0),
            direction: None,
            optional: false,
        })
        .collect();
    tx.place_symbol(page, key, Placement::at(Point::new(40.0, y)), pins, role)
}

/// A supply of `kind`, a breaker when `breaker`, a power supply when `psu`
/// (stated current limited when `limited`), and a lamp behind them.
fn circuit(kind: PotentialKind, breaker: bool, psu: bool, limited: bool) -> Document {
    let mut doc = Document::default();
    doc.transact("Circuit", |tx| {
        let page = tx.add_page("1")?;
        let mut tail = None;
        if psu {
            let g = tx.add_device(DeviceTag::product("G1"), "24 V supply")?;
            if limited {
                tx.set_property(g, "current_limited", Some(Value::Bool(true)))?;
            }
            let g = place(
                tx,
                page,
                "iec/supplies/power_supply_dc",
                40.0,
                &["L+", "L-"],
                SymbolRole::Device {
                    device: g,
                    main: true,
                },
            )?;
            tail = Some(Endpoint::pin(g, 0));
        } else {
            let p = tx.add_potential("L1", kind)?;
            let feed = place(
                tx,
                page,
                "iec/connectivity/potential_feed",
                20.0,
                &["1"],
                SymbolRole::PotentialFeed { potential: p },
            )?;
            tail = tail.or(Some(Endpoint::pin(feed, 0)));
        }
        let mut tail = tail.expect("a source");
        if breaker {
            let f = tx.add_device(DeviceTag::product("F1"), "Breaker")?;
            let f = place(
                tx,
                page,
                "iec/protection/mcb_1p",
                60.0,
                &["1", "2"],
                SymbolRole::Device {
                    device: f,
                    main: true,
                },
            )?;
            tx.update::<SymbolInstance>(f, |s| s.pass_through = vec![vec![0, 1]])?;
            tx.connect(tail, Endpoint::pin(f, 0))?;
            tail = Endpoint::pin(f, 1);
        }
        let h = tx.add_device(DeviceTag::product("H1"), "Lamp")?;
        let h = place(
            tx,
            page,
            "iec/signalling/lamp_green",
            100.0,
            &["X1", "X2"],
            SymbolRole::Device {
                device: h,
                main: true,
            },
        )?;
        tx.connect(tail, Endpoint::pin(h, 0))?;
        Ok(())
    })
    .expect("the circuit builds");
    doc
}

fn found(doc: &Document) -> Vec<Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::UnprotectedLoad)
        .collect()
}

#[test]
fn a_lamp_straight_on_the_line_warns_and_behind_a_breaker_does_not() {
    let bare = found(&circuit(PotentialKind::Line, false, false, false));
    assert_eq!(bare.len(), 1, "{bare:?}");
    assert!(
        bare[0]
            .message
            .starts_with("-H1 is fed from L1 with no fuse"),
        "{bare:?}"
    );
    assert!(found(&circuit(PotentialKind::Line, true, false, false)).is_empty());
}

#[test]
fn a_supply_that_does_not_say_it_limits_its_current_is_named_in_the_warning() {
    let got = found(&circuit(PotentialKind::DcPositive, false, true, false));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].message.contains("does not say whether -G1 limits"),
        "{got:?}"
    );
    assert!(found(&circuit(PotentialKind::DcPositive, false, true, true)).is_empty());
}

#[test]
fn a_name_given_behind_a_breaker_and_a_contact_is_no_supply_of_its_own() {
    let mut doc = circuit(PotentialKind::Line, true, false, false);
    doc.transact("Name the branch behind a contact", |tx| {
        let lamp = tx
            .project()
            .symbols()
            .find(|s| s.symbol.0.contains("lamp"))
            .expect("the lamp")
            .id;
        let page = tx.project().symbol(lamp).expect("the lamp").page;
        let k = tx.add_device(DeviceTag::product("K1"), "Contactor")?;
        let k = place(
            tx,
            page,
            "iec/contacts/no",
            80.0,
            &["13", "14"],
            SymbolRole::Device {
                device: k,
                main: true,
            },
        )?;
        let behind = tx.add_potential("1L1", PotentialKind::Line)?;
        let name = place(
            tx,
            page,
            "iec/connectivity/potential_feed",
            90.0,
            &["1"],
            SymbolRole::PotentialFeed { potential: behind },
        )?;
        let breaker = tx
            .project()
            .symbols()
            .find(|s| s.symbol.0.contains("mcb"))
            .expect("the breaker")
            .id;
        tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(k, 0))?;
        tx.connect(Endpoint::pin(k, 1), Endpoint::pin(name, 0))?;
        Ok(())
    })
    .expect("the branch builds");
    let got = found(&doc);
    assert!(got.is_empty(), "{got:?}");
}
