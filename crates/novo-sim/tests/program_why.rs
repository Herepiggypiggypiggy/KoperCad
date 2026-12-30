//! "Why is it off?": the statements that write a variable and what they read.

use novo_sim::program::why::why;
use novo_sim::program::{Address, Program, Runtime};

fn rt(src: &str, scans: usize) -> Runtime {
    let mut r = Runtime::new(Program::parse(src).unwrap());
    for _ in 0..scans {
        r.scan(10_000).unwrap();
    }
    r
}

#[test]
fn an_st_assignment_lists_what_it_reads_with_the_values_now() {
    let src = "PROGRAM P\nVAR start AT %IX0.0 : BOOL; stop_ok AT %IX0.1 : BOOL := TRUE; run AT %QX0.0 : BOOL; limit : INT := 7; END_VAR\n(* the seal-in *)\nrun := (start OR run)\n    AND stop_ok AND limit = 7; // end\nEND_PROGRAM";
    let mut r = Runtime::new(Program::parse(src).unwrap());
    r.set_input_bool(Address::parse("%IX0.1").unwrap(), true);
    for _ in 0..2 {
        r.scan(10_000).unwrap();
    }
    let w = why(src, &r, "run");
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].line, 4, "the first line of the statement");
    assert!(w[0].text.starts_with("run := (start OR run)") && w[0].text.contains("limit = 7"));
    let names: Vec<&str> = w[0].operands.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(names, ["start", "run", "stop_ok", "limit"]);
    let value = |n: &str| w[0].operands.iter().find(|o| o.0 == n).unwrap().1.clone();
    assert_eq!(value("start"), "FALSE");
    assert_eq!(value("stop_ok"), "TRUE");
    assert_eq!(value("limit"), "7");
}

#[test]
fn a_ladder_coil_lists_the_contacts_in_front_of_it() {
    let src = "PROGRAM P\nVAR start AT %IX0.0 : BOOL; stop_ok AT %IX0.1 : BOOL := TRUE; run AT %QX0.0 : BOOL; END_VAR\nRUNG \"Start with seal-in\"\n    { [start] | [run] } -- [stop_ok] -- (run);\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "run");
    assert_eq!(w.len(), 1);
    let names: Vec<&str> = w[0].operands.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(names, ["start", "run", "stop_ok"]);
}

#[test]
fn several_writers_all_show_and_literals_and_text_are_not_variables() {
    let src = "PROGRAM P\nVAR a : INT; b : INT; t : TIME; s : STRING; END_VAR\na := 1;\nIF b > 3 THEN\n    a := b * 2; (* double *)\nEND_IF;\nt := T#5s;\ns := 'a := b';\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "a");
    assert_eq!(w.len(), 2);
    assert!(w[0].operands.is_empty(), "a literal reads nothing");
    assert_eq!(w[1].operands, [("b".to_owned(), "0".to_owned())]);
    assert!(
        why(src, &r, "t")[0].operands.is_empty(),
        "T#5s is a time, not a variable"
    );
    assert!(why(src, &r, "nothing").is_empty());
    // Text in quotes is skipped.
    assert!(why(src, &r, "s")[0].operands.is_empty());
}
