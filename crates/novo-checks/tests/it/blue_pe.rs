//! A PE terminal ordered as the blue feed-through block, and its repair.

use novo_checks::{ProblemKind, Severity, check, use_pe_block};
use novo_core::*;
use novo_tests::motor_starter;

fn blue(doc: &Document) -> Vec<novo_checks::Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::PeBlock)
        .collect()
}

#[test]
fn the_blue_block_on_a_pe_terminal_is_an_error_until_the_pe_block_replaces_it() {
    let mut doc = Document::default();
    let s = motor_starter(&mut doc).unwrap();
    doc.transact("Blocks", |tx| {
        let part = tx.add_part("Phoenix Contact", "3044089")?;
        for kind in ["neutral", "protective_earth"] {
            tx.set_property(
                s.x1,
                format!("terminal_part.{kind}"),
                Some(Value::Int(i64::try_from(part.0).expect("small id"))),
            )?;
        }
        Ok(())
    })
    .unwrap();

    let found = blue(&doc);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Error);
    assert!(found[0].message.contains("3044092"), "{}", found[0].message);

    let (changed, _) = doc.transact("Use the PE block", use_pe_block).unwrap();
    assert!(changed > 0);
    assert!(blue(&doc).is_empty());
    // Running it again changes nothing.
    assert_eq!(doc.transact("Again", use_pe_block).unwrap().0, 0);
}
