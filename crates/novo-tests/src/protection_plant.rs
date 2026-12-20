//! A circuit with the protective devices the live view acts on, for tests across crates.
//!
//! Circuit A (400 V, TN-S): supply -> C16 breaker `-Q1` -> contactor `-K1` -> overload relay `-F2`
//! (8 A, class 10) -> 4 kW motor `-M1`.
//! Circuit B (230 V): L1 and N -> 30 mA RCD `-Q2` -> lamp `-H1` (60 W).

use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, Pin, Placement, Point, PotentialKind, PotentialSet,
    SymbolId, SymbolRole, Tx, Value,
};

/// The handles of the plant.
pub struct ProtectionPlant {
    pub doc: Document,
    pub q1: DeviceId,
    pub f2: DeviceId,
    pub q2: DeviceId,
    pub motor: SymbolId,
    pub lamp: SymbolId,
    /// The contactor's symbol (close its poles to run the motor).
    pub k1: SymbolId,
}

#[allow(clippy::too_many_arguments)]
fn put(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    key: &str,
    x: f64,
    y: f64,
    pins: &[&str],
    groups: &[[u16; 2]],
    device: Option<DeviceId>,
) -> SymbolId {
    let pins = pins
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
        .collect();
    let role = match device {
        Some(device) => SymbolRole::Device { device, main: true },
        None => SymbolRole::Unassigned,
    };
    let id = tx
        .place_symbol(page, key, Placement::at(Point::new(x, y)), pins, role)
        .unwrap();
    if !groups.is_empty() {
        tx.update::<novo_core::SymbolInstance>(id, |s| {
            s.pass_through = groups.iter().map(|g| g.to_vec()).collect();
        })
        .unwrap();
    }
    id
}

pub fn protection_plant() -> ProtectionPlant {
    build("iec/contacts/contactor_3p", 1.0, 8.0)
}

/// The same plant for the QA scenarios: the contactor is a switch-disconnector, which rests closed
/// so the motor runs without a coil, the relay is set to 6 A (the motor draws about 8 A, so it trips
/// in a few minutes of run time) and the symbols are spread out so the page reads.
pub fn protection_plant_running() -> ProtectionPlant {
    build("iec/switches/switch_disconnector_3p", 3.0, 6.0)
}

fn build(k1_key: &str, dy: f64, relay_a: f64) -> ProtectionPlant {
    let mut doc = Document::default();
    let p = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let (_, pots) = tx.add_potential_system(
                "400 V",
                PotentialSet::ThreePhase {
                    voltage: 400.0,
                    neutral: true,
                    pe: true,
                    pen: false,
                },
                Some(50.0),
                "",
            )?;
            let dev = |tx: &mut Tx<'_>, tag: &str| tx.add_device(DeviceTag::product(tag), "");
            let q1 = dev(tx, "Q1")?;
            tx.set_property(q1, "rated_current_a", Some(Value::Float(16.0)))?;
            tx.set_property(q1, "trip_curve", Some(Value::Text("C".into())))?;
            let k1d = dev(tx, "K1")?;
            let f2 = dev(tx, "F2")?;
            tx.set_property(f2, "rated_current_a", Some(Value::Float(10.0)))?;
            tx.set_property(f2, "setting_a", Some(Value::Float(relay_a)))?;
            tx.set_property(f2, "trip_class", Some(Value::Text("10".into())))?;
            let m1 = dev(tx, "M1")?;
            tx.set_property(m1, "power_kw", Some(Value::Float(4.0)))?;
            let q2 = dev(tx, "Q2")?;
            tx.set_property(q2, "rated_current_a", Some(Value::Float(25.0)))?;
            tx.set_property(q2, "rcd_ma", Some(Value::Float(30.0)))?;
            let h1 = dev(tx, "H1")?;
            tx.set_property(h1, "power_w", Some(Value::Float(60.0)))?;
            let three = [[0, 1], [2, 3], [4, 5]];
            let six = ["1", "2", "3", "4", "5", "6"];
            let q1s = put(
                tx,
                page,
                "iec/protection/mcb_3p",
                0.0,
                0.0,
                &six,
                &three,
                Some(q1),
            );
            let k1 = put(tx, page, k1_key, 0.0, 20.0 * dy, &six, &three, Some(k1d));
            let f2s = put(
                tx,
                page,
                "iec/protection/overload_relay",
                0.0,
                40.0 * dy,
                &six,
                &three,
                Some(f2),
            );
            let motor = put(
                tx,
                page,
                "iec/motors/motor_3ph",
                0.0,
                60.0 * dy,
                &["U1", "V1", "W1", "PE"],
                &[],
                Some(m1),
            );
            for i in 0..3u16 {
                let feed = put(
                    tx,
                    page,
                    "t/feed",
                    -20.0 - f64::from(i) * 8.0,
                    -20.0,
                    &["1"],
                    &[],
                    None,
                );
                tx.update::<novo_core::SymbolInstance>(feed, |s| {
                    s.role = SymbolRole::PotentialFeed {
                        potential: pots[i as usize],
                    };
                })?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(q1s, 2 * i))?;
                tx.connect(Endpoint::pin(q1s, 2 * i + 1), Endpoint::pin(k1, 2 * i))?;
                tx.connect(Endpoint::pin(k1, 2 * i + 1), Endpoint::pin(f2s, 2 * i))?;
                tx.connect(Endpoint::pin(f2s, 2 * i + 1), Endpoint::pin(motor, i))?;
            }
            // Circuit B: L1 and N through the RCD to a lamp.
            let rcd = put(
                tx,
                page,
                "iec/protection/rcd_2p",
                100.0,
                0.0,
                &["1", "2", "3", "4"],
                &[[0, 1], [2, 3]],
                Some(q2),
            );
            let lamp = put(
                tx,
                page,
                "iec/signalling/lamp",
                100.0,
                40.0 * dy,
                &["1", "2"],
                &[],
                Some(h1),
            );
            let n = pots
                .iter()
                .copied()
                .find(|id| {
                    tx.project()
                        .potential(*id)
                        .is_some_and(|p| p.kind == PotentialKind::Neutral)
                })
                .unwrap();
            for (slot, potential) in [(0u16, pots[0]), (2, n)] {
                let feed = put(
                    tx,
                    page,
                    "t/feed",
                    80.0 + f64::from(slot) * 4.0,
                    -20.0,
                    &["1"],
                    &[],
                    None,
                );
                tx.update::<novo_core::SymbolInstance>(feed, |s| {
                    s.role = SymbolRole::PotentialFeed { potential };
                })?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(rcd, slot))?;
                tx.connect(Endpoint::pin(rcd, slot + 1), Endpoint::pin(lamp, slot / 2))?;
            }
            Ok((q1, f2, q2, motor, lamp, k1))
        })
        .unwrap()
        .0;
    ProtectionPlant {
        doc,
        q1: p.0,
        f2: p.1,
        q2: p.2,
        motor: p.3,
        lamp: p.4,
        k1: p.5,
    }
}
