//! Writes `qa/fixtures/earth-fault.novo`: two 230 V socket circuits on B16
//! breakers, TN-S with a 0.35 ohm supply. `-Q1` feeds `-X1` over 250 m (no
//! disconnection in time), `-Q2` feeds `-X2` over 20 m (passes).
//!
//! `cargo run -p novo-tests --example earth_fault_fixture -- qa/fixtures/earth-fault.novo`

use novo_core::{
    DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialSet, SymbolRole, Value,
};

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "earth-fault.novo".into());
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let (_, pots) = tx.add_potential_system(
            "230 V",
            PotentialSet::ThreePhase {
                voltage: 400.0,
                neutral: true,
                pe: true,
                pen: false,
            },
            Some(50.0),
            "",
        )?;
        tx.set_info(|i| {
            i.properties.insert("supply.ze_ohm".into(), 0.35.into());
        })?;
        for (n, (x, length)) in [(60.0, 250.0), (140.0, 20.0)].into_iter().enumerate() {
            let q = tx.add_device(DeviceTag::product(format!("Q{}", n + 1)), "")?;
            tx.set_property(q, "rated_current_a", Some(Value::Float(16.0)))?;
            tx.set_property(q, "trip_curve", Some(Value::Text("B".into())))?;
            let x_dev = tx.add_device(DeviceTag::product(format!("X{}", n + 1)), "")?;
            let feed = tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(x, 24.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: pots[n] },
            )?;
            let breaker = tx.place_symbol(
                page,
                "iec/protection/mcb_1p",
                Placement::at(Point::new(x, 48.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 16.0)],
                SymbolRole::Device {
                    device: q,
                    main: true,
                },
            )?;
            tx.update::<novo_core::SymbolInstance>(breaker, |s| {
                s.pass_through = vec![vec![0, 1]];
            })?;
            let socket = tx.place_symbol(
                page,
                "iec/terminals/socket_outlet",
                Placement::at(Point::new(x, 112.0)),
                vec![
                    Pin::new("L", 0.0, 0.0),
                    Pin::new("N", 8.0, 0.0),
                    Pin::new("PE", 16.0, 0.0),
                ],
                SymbolRole::Device {
                    device: x_dev,
                    main: true,
                },
            )?;
            tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(breaker, 0))?;
            let wire = tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(socket, 0))?;
            tx.update::<novo_core::Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
            tx.set_property(wire, "length_m", Some(length.into()))?;
        }
        Ok(())
    })
    .expect("draw");
    novo_storage::ProjectFile::create(std::path::Path::new(&out), doc.project()).expect("save");
    println!("wrote {out}");
}
