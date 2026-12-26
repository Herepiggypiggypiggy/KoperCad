//! What the KOP-408 lessons (Lifecycle and maintainability) say about the motor starter example,
//! checked against what the program gives: the cable's cores, the bill of materials after spare
//! terminals, the overload relay's setting range and what the checks say about a stronger motor.

use novo_core::Value;
use novo_reports::query::{QValue, run};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn starter() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn bom_quantity(d: &Drive, order_number: &str) -> i64 {
    let output = novo_reports::generate_all(d.app.backend.document().unwrap().project())
        .into_iter()
        .find(|r| r.report == "bom")
        .expect("bom report");
    let rows: Vec<Vec<String>> = output.sections.iter().flat_map(|s| s.text_rows()).collect();
    let row = rows
        .iter()
        .find(|r| r[3] == order_number)
        .unwrap_or_else(|| panic!("no bom row for {order_number}"));
    row[1].parse().unwrap()
}

/// kop408-spares-and-obsolescence: the motor cable has four cores and none is spare, and spare
/// terminals are lines on the bill of materials.
#[test]
fn the_spares_lesson_quotes_the_cable_and_the_bill_of_materials() {
    let (_dir, mut d) = starter();
    let result = run(
        d.app.backend.document().unwrap().project(),
        "SELECT tag, cores, unused_cores FROM cables ORDER BY tag",
    )
    .unwrap();
    let motor = result
        .rows
        .iter()
        .find(|r| matches!(&r[0], QValue::Text(t) if t.ends_with("W1")))
        .expect("the motor cable");
    assert_eq!(motor[1], QValue::Int(4), "four cores");
    assert_eq!(motor[2], QValue::Int(0), "none of them spare");

    let before = bom_quantity(&d, "3044076");
    d.app.wb.queued.push("view.terminals_drawer");
    d.frame();
    d.app.wb.queued.push("terminal.add_spares");
    d.frame();
    d.frame();
    let after = bom_quantity(&d, "3044076");
    assert!(
        after > before,
        "spare terminals are ordered: {before} then {after}"
    );
}

/// kop408-retrofit: the overload relay's setting range tops out below 6.5 A; typing 6.5 A as the
/// motor's full-load current makes Issues name the relay's rating, never its setting range.
#[test]
fn the_retrofit_lesson_quotes_a_relay_range_no_check_compares() {
    let (_dir, mut d) = starter();
    let project = d.app.backend.document().unwrap().project();
    let result = run(
        project,
        "SELECT order_number, prop_setting_max_a FROM parts WHERE order_number = '3RU2116-1FB0'",
    )
    .unwrap();
    let max = match &result.rows[0][1] {
        QValue::Num(v) => *v,
        QValue::Int(v) => *v as f64,
        other => panic!("setting range max: {other:?}"),
    };
    assert!(max < 6.5, "the relay tops out at {max} A");

    let motor = project
        .devices()
        .find(|dev| dev.tag.to_string().ends_with("-M1"))
        .expect("the motor")
        .id;
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("new motor", |tx| {
        tx.set_property(motor, "flc_a", Some(Value::Float(6.5)))
    })
    .unwrap();
    d.frame();
    let problems = novo_reports::issues::open(d.app.backend.document().unwrap().project());
    assert!(
        problems
            .iter()
            .any(|p| p.message.contains("F2") && p.message.contains("6.5 A"))
            && problems.iter().all(|p| !p.message.contains("range")),
        "Issues names the overload relay's rating, not its range: {:?}",
        problems
            .iter()
            .map(|p| p.message.clone())
            .collect::<Vec<_>>()
    );
}
