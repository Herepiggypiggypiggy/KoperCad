//! The program check on small programs, one mistake each.

use novo_sim::program::Program;
use novo_sim::program::check::{Kind, Level, check};

fn kinds(src: &str) -> Vec<(Kind, Level)> {
    let p = Program::parse(src).unwrap_or_else(|e| panic!("{e}"));
    check(&p).into_iter().map(|f| (f.kind, f.level)).collect()
}

fn has(src: &str, k: Kind) -> bool {
    kinds(src).iter().any(|(x, _)| *x == k)
}

#[test]
fn a_clean_motor_starter_has_no_findings() {
    let p = Program::parse(
        r#"
PROGRAM P
VAR
    start AT %IX0.0 : BOOL;
    stop  AT %IX0.1 : BOOL;
    run   AT %QX0.0 : BOOL;
END_VAR
IF stop THEN run := FALSE; ELSIF start OR run THEN run := TRUE; END_IF;
END_PROGRAM
"#,
    )
    .unwrap();
    assert_eq!(check(&p), vec![]);
}

#[test]
fn unused_written_only_and_read_only_variables_are_found() {
    let src = r#"
PROGRAM P
VAR
    spare : INT;
    scratch : INT;
    ghost : INT;
    out AT %QX0.0 : BOOL;
END_VAR
scratch := 5;
out := ghost > 0;
END_PROGRAM
"#;
    let k = kinds(src);
    assert!(k.contains(&(Kind::Unused, Level::Info)));
    assert!(k.contains(&(Kind::WrittenNeverRead, Level::Info)));
    assert!(k.contains(&(Kind::ReadNeverWritten, Level::Warning)));
}

#[test]
fn an_output_driven_from_two_places_is_a_warning_but_if_else_and_set_reset_are_fine() {
    let two = r#"
PROGRAM P
VAR a AT %IX0.0 : BOOL; b AT %IX0.1 : BOOL; q AT %QX0.0 : BOOL; END_VAR
q := a;
q := b;
END_PROGRAM
"#;
    assert!(has(two, Kind::DoublyWritten));
    let exclusive = r#"
PROGRAM P
VAR a AT %IX0.0 : BOOL; b AT %IX0.1 : BOOL; q AT %QX0.0 : BOOL; END_VAR
IF a THEN q := b; ELSE q := FALSE; END_IF;
END_PROGRAM
"#;
    assert!(!has(exclusive, Kind::DoublyWritten));
    let latch = r#"
PROGRAM P
VAR a AT %IX0.0 : BOOL; b AT %IX0.1 : BOOL; q AT %QX0.0 : BOOL; END_VAR
IF a THEN q := TRUE; END_IF;
IF b THEN q := FALSE; END_IF;
END_PROGRAM
"#;
    assert!(!has(latch, Kind::DoublyWritten));
}

#[test]
fn two_variables_on_one_address_is_an_error() {
    let src = "PROGRAM P\nVAR a AT %IX0.0 : BOOL; b AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; END_VAR\nq := a AND b;\nEND_PROGRAM";
    assert!(kinds(src).contains(&(Kind::SharedAddress, Level::Error)));
}

#[test]
fn unread_inputs_undriven_outputs_and_uncalled_blocks_are_found() {
    let src = r#"
PROGRAM P
VAR
    unused_in AT %IX0.0 : BOOL;
    dead_out  AT %QX0.0 : BOOL;
    t : TON;
END_VAR
END_PROGRAM
"#;
    assert!(has(src, Kind::InputNeverRead));
    assert!(has(src, Kind::OutputNeverWritten));
    assert!(has(src, Kind::BlockNeverCalled));
}

#[test]
fn a_loop_with_no_way_out_is_flagged_and_one_with_exit_is_not() {
    let bad = "PROGRAM P\nVAR n : INT; END_VAR\nWHILE TRUE DO n := n + 1; END_WHILE;\nEND_PROGRAM";
    assert!(has(bad, Kind::EndlessLoop));
    let ok = "PROGRAM P\nVAR n : INT; END_VAR\nWHILE TRUE DO n := n + 1; IF n > 5 THEN EXIT; END_IF; END_WHILE;\nEND_PROGRAM";
    assert!(!has(ok, Kind::EndlessLoop));
}

#[test]
fn ladder_programs_and_the_shipped_examples_check_without_errors() {
    let src = include_str!("../../../examples/plc-cabinet/plc/program.st");
    let p = Program::parse(src).unwrap();
    let f = check(&p);
    assert!(
        f.iter().all(|f| f.level < Level::Error),
        "{}",
        novo_sim::program::check::to_text(&f)
    );
}

#[test]
fn references_list_the_lines_that_read_and_write_each_variable() {
    let p = Program::parse(
        "PROGRAM P\nVAR a AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; n : INT; END_VAR\nq := a;\nn := n + 1;\nIF a THEN n := 0; END_IF;\nEND_PROGRAM",
    )
    .unwrap();
    let r = novo_sim::program::check::references(&p);
    let get = |n: &str| r.iter().find(|v| v.name == n).unwrap();
    assert_eq!(get("a").reads, vec![3, 5]);
    assert!(get("a").writes.is_empty());
    assert_eq!(get("q").writes, vec![3]);
    assert_eq!(get("n").reads, vec![4]);
    assert_eq!(get("n").writes, vec![4, 5]);
    assert_eq!(
        get("q").address.map(|a| a.to_string()),
        Some("%QX0.0".to_string())
    );
}
