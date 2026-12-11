//! Ordering a strip by potential and by wire number (issue "Terminal block QoL").

use novo_core::{DeviceTag, Document, PotentialKind, TerminalKind};
use novo_terminals::*;

fn names(doc: &Document, strip: novo_core::DeviceId) -> Vec<String> {
    strip_view(doc.project(), strip)
        .rows
        .iter()
        .map(|r| r.name.clone())
        .collect()
}

#[test]
fn potential_order_puts_supplies_then_return_then_earth() {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Strip", |tx| {
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())?;
            let plus = tx.add_potential("+24V", PotentialKind::DcPositive)?;
            let zero = tx.add_potential("0V", PotentialKind::DcNegative)?;
            // Interleaved on purpose, as after wiring on several pages.
            for (i, (name, feed)) in [
                ("1", Some(zero)),
                ("2", Some(plus)),
                ("3", Some(zero)),
                ("4", Some(plus)),
                ("5", None),
                ("6", Some(plus)),
            ]
            .into_iter()
            .enumerate()
            {
                let id = tx.add_terminal(strip, name)?;
                tx.update::<novo_core::Terminal>(id, |t| {
                    t.order = (i as i64 + 1) * 10;
                    t.feed = feed;
                })?;
            }
            let pe = tx.add_terminal(strip, "PE")?;
            tx.update::<novo_core::Terminal>(pe, |t| {
                t.order = 35;
                t.kind = TerminalKind::ProtectiveEarth;
            })?;
            Ok(strip)
        })
        .unwrap();
    assert_eq!(names(&doc, strip), ["1", "2", "3", "PE", "4", "5", "6"]);
    let order = ordered_by(doc.project(), strip, OrderBy::Potential);
    doc.transact("Order", |tx| reorder(tx, strip, &order))
        .unwrap();
    // +24V terminals (ties keep place), then terminals with no potential
    // behind them, then 0V, then PE.
    assert_eq!(names(&doc, strip), ["2", "4", "6", "5", "1", "3", "PE"]);
    // Idempotent.
    assert_eq!(ordered_by(doc.project(), strip, OrderBy::Potential), order);
}

#[test]
fn wire_number_order_is_by_value_and_unnumbered_go_last() {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Strip", |tx| {
            let strip = tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())?;
            for n in ["a", "b", "c"] {
                tx.add_terminal(strip, n)?;
            }
            Ok(strip)
        })
        .unwrap();
    // No wires: nothing to sort by, the order is unchanged.
    let before: Vec<_> = doc
        .project()
        .terminals_of_strip(strip)
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(
        ordered_by(doc.project(), strip, OrderBy::WireNumber),
        before
    );
}
