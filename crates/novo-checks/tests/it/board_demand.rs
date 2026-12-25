use novo_checks::{ProblemKind, check};
use novo_core::{DeviceTag, Document};

fn board(demand: f64, main: f64) -> Vec<novo_checks::Problem> {
    let mut doc = Document::default();
    doc.transact("Board", |tx| {
        tx.add_device(DeviceTag::product("Q1"), "")?;
        tx.set_info(|i| {
            i.properties.insert("board.demand_a".into(), demand.into());
            i.properties.insert("board.main_a".into(), main.into());
        })
    })
    .unwrap();
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::BoardDemand)
        .collect()
}

#[test]
fn demand_above_the_main_fuse_is_a_problem_on_the_main_switch() {
    let found = board(65.5, 63.0);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].at.len(), 1);
    assert!(found[0].message.contains("65.5 A"), "{}", found[0].message);
}

#[test]
fn demand_up_to_the_main_fuse_is_not() {
    assert!(board(63.0, 63.0).is_empty());
    assert!(board(40.0, 63.0).is_empty());
}
