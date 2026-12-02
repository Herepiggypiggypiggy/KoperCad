//! The demo document.

use super::*;

/// A direct-on-line motor starter on one A3 page: the Gate 1 circuit, drawn
/// with placeholder symbols. Used by the app until real pages can be drawn.
pub fn demo_document() -> novo_core::Result<(novo_core::Document, PageId)> {
    use novo_core::{DeviceTag, Document, Pin, Placement as MPlacement};
    let mut doc = Document::default();
    let (page, _) = doc.transact("Demo motor starter", |tx| {
        let page = tx.add_page("1")?;
        tx.update::<novo_core::Page>(page, |p| p.title = "DOL motor starter".into())?;
        let three = |a: &str, b: &str, c: &str, d: &str, e: &str, f: &str| {
            vec![
                Pin::new(a, -8.0, -8.0),
                Pin::new(b, 0.0, -8.0),
                Pin::new(c, 8.0, -8.0),
                Pin::new(d, -8.0, 8.0),
                Pin::new(e, 0.0, 8.0),
                Pin::new(f, 8.0, 8.0),
            ]
        };
        let two = |a: &str, b: &str| vec![Pin::new(a, 0.0, -8.0), Pin::new(b, 0.0, 8.0)];
        let dev = |tx: &mut novo_core::Tx<'_>, tag: &str, what: &str| {
            tx.add_device(DeviceTag::parse(tag)?, what)
        };
        let role = |device, main| SymbolRole::Device { device, main };
        let at = |x: f64, y: f64| MPlacement::at(Point::new(x, y));

        let q1 = dev(tx, "-Q1", "Motor protection breaker")?;
        let k1 = dev(tx, "-K1", "Main contactor")?;
        let m1 = dev(tx, "-M1", "Motor 4 kW")?;
        let s1 = dev(tx, "-S1", "Stop")?;
        let s2 = dev(tx, "-S2", "Start")?;

        // Main circuit.
        let q = tx.place_symbol(
            page,
            "iec/mpcb3",
            at(80.0, 60.0),
            three("1", "3", "5", "2", "4", "6"),
            role(q1, true),
        )?;
        let k = tx.place_symbol(
            page,
            "iec/contactor3",
            at(80.0, 108.0),
            three("1", "3", "5", "2", "4", "6"),
            role(k1, false),
        )?;
        let m = tx.place_symbol(
            page,
            "iec/motor3",
            at(80.0, 160.0),
            vec![
                Pin::new("U1", -8.0, -8.0),
                Pin::new("V1", 0.0, -8.0),
                Pin::new("W1", 8.0, -8.0),
            ],
            role(m1, true),
        )?;
        for i in 0..3u16 {
            tx.connect(Endpoint::pin(q, 3 + i), Endpoint::pin(k, i))?;
            tx.connect(Endpoint::pin(k, 3 + i), Endpoint::pin(m, i))?;
        }

        // Control circuit with self-hold.
        let stop = tx.place_symbol(
            page,
            "iec/nc",
            at(200.0, 60.0),
            two("11", "12"),
            role(s1, true),
        )?;
        let start = tx.place_symbol(
            page,
            "iec/no",
            at(200.0, 108.0),
            two("13", "14"),
            role(s2, true),
        )?;
        let hold = tx.place_symbol(
            page,
            "iec/no",
            at(232.0, 108.0),
            two("13", "14"),
            role(k1, false),
        )?;
        let coil = tx.place_symbol(
            page,
            "iec/coil",
            at(200.0, 160.0),
            two("A1", "A2"),
            role(k1, true),
        )?;
        let j1 = tx.add_junction(page, Point::new(200.0, 84.0))?;
        let j2 = tx.add_junction(page, Point::new(200.0, 132.0))?;
        let w = tx.connect(Endpoint::pin(stop, 1), Endpoint::junction(j1))?;
        tx.update::<novo_core::Wire>(w, |w| w.number = Some("3".into()))?;
        tx.connect(Endpoint::junction(j1), Endpoint::pin(start, 0))?;
        let w = tx.connect(Endpoint::junction(j1), Endpoint::pin(hold, 0))?;
        tx.update::<novo_core::Wire>(w, |w| w.route = vec![Point::new(232.0, 84.0)])?;
        tx.connect(Endpoint::pin(start, 1), Endpoint::junction(j2))?;
        let w = tx.connect(Endpoint::pin(hold, 1), Endpoint::junction(j2))?;
        tx.update::<novo_core::Wire>(w, |w| w.route = vec![Point::new(232.0, 132.0)])?;
        let w = tx.connect(Endpoint::junction(j2), Endpoint::pin(coil, 0))?;
        tx.update::<novo_core::Wire>(w, |w| w.number = Some("4".into()))?;
        Ok(page)
    })?;
    Ok((doc, page))
}
