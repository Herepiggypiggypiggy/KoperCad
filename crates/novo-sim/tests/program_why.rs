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

#[test]
fn a_statement_after_then_on_one_line_and_a_name_in_a_var_word_are_found() {
    let src = "PROGRAM P\nVAR stop AT %IX0.0 : BOOL; run AT %QX0.0 : BOOL; VAR1 : BOOL; END_VAR\nIF stop THEN run := FALSE; END_IF;\nrun := VAR1;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "run");
    assert_eq!(w.len(), 2, "{w:?}");
    assert_eq!((w[0].line, w[0].text.as_str()), (3, "run := FALSE"));
    assert_eq!(
        w[1].text, "run := VAR1",
        "VAR1 is a name, not a declaration"
    );
    assert!(
        why(src, &r, "stop").is_empty(),
        "a declaration is not a writer"
    );
}

#[test]
fn a_function_call_with_the_name_inside_is_not_a_writer_of_it() {
    let src = "PROGRAM P\nVAR x : BOOL; y : BOOL; z : BOOL; END_VAR\ny := NOT (x);\nz := NOT ( x );\nEND_PROGRAM";
    let r = rt(src, 1);
    assert!(why(src, &r, "x").is_empty(), "NOT (x) reads x");
    assert_eq!(why(src, &r, "y").len(), 1);
    let ladder = "PROGRAM P\nVAR a AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; END_VAR\nRUNG \"r\"\n  { [a] } -- ( q );\nEND_PROGRAM";
    let r = rt(ladder, 1);
    assert_eq!(
        why(ladder, &r, "q").len(),
        1,
        "a coil with blanks inside is found"
    );
}

#[test]
fn instruction_list_stores_are_writers_too() {
    let src = "PROGRAM P\nVAR a : INT := 2; b : INT := 3; sum : INT; END_VAR\nIL\n  LD a\n  ADD b\n  ST sum\nEND_IL\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "sum");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].line, 6);
    let names: Vec<&str> = w[0].operands.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(names, ["a", "b"], "the instructions in front of the store");
}

#[test]
fn the_first_of_two_coils_and_coils_without_dashes_are_found() {
    let src = "PROGRAM P\nVAR a AT %IX0.0 : BOOL; q AT %QX0.0 : BOOL; lamp AT %QX0.1 : BOOL; END_VAR\nRUNG \"two coils\"\n    [a] -- (q) -- (lamp);\nEND_PROGRAM";
    let r = rt(src, 1);
    for name in ["q", "lamp"] {
        assert_eq!(why(src, &r, name).len(), 1, "{name}");
    }
}

#[test]
fn several_statements_on_one_line_repeat_and_for_and_labelled_il_stores_are_found() {
    let src = "PROGRAM P\nVAR a : BOOL; x : INT; i : INT; END_VAR\nIF a THEN x := 1; ELSE x := 2; END_IF;\nREPEAT x := x + 1; UNTIL x > 3 END_REPEAT;\nFOR i := 1 TO 3 DO x := x + i; END_FOR;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "x");
    assert_eq!(w.len(), 4, "{w:?}");
    assert_eq!(why(src, &r, "i").len(), 1, "the loop variable of FOR");
    let il = "PROGRAM P\nVAR a : BOOL; q : BOOL; END_VAR\nIL\n\tLD a\nagain:\tST\tq\nEND_IL;\nEND_PROGRAM";
    let r = rt(il, 1);
    assert_eq!(why(il, &r, "q").len(), 1);
}

#[test]
fn an_array_index_in_a_statement_is_not_a_ladder_contact() {
    let src = "PROGRAM P\nVAR tab : ARRAY[0..3] OF INT; x : INT; y : INT; END_VAR\ny := tab[1] * (x);\nEND_PROGRAM";
    let r = rt(src, 1);
    assert!(why(src, &r, "x").is_empty(), "x is only read there");
    assert_eq!(why(src, &r, "y").len(), 1);
}

#[test]
fn a_store_with_a_label_or_tabs_ends_the_chain_of_the_next_store() {
    let src = "PROGRAM P\nVAR a : BOOL; b : BOOL; p : BOOL; q : BOOL; END_VAR\nIL\n\tLD a\n\tST\tp\nagain: LD b\n\tST q\nEND_IL;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "q");
    assert_eq!(w.len(), 1);
    let names: Vec<&str> = w[0].operands.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(names, ["b"], "a is p's condition, not q's: {w:?}");
    let src2 = "PROGRAM P\nVAR a : BOOL; b : BOOL; p : BOOL; q : BOOL; END_VAR\nIL\n\tLD a\nlab: ST p\n\tLD b\n\tST q\nEND_IL;\nEND_PROGRAM";
    let r2 = rt(src2, 1);
    let names: Vec<String> = why(src2, &r2, "q")[0]
        .operands
        .iter()
        .map(|o| o.0.clone())
        .collect();
    assert_eq!(names, ["b"]);
}

#[test]
fn the_loop_variable_of_for_is_cut_at_do() {
    let src = "PROGRAM P\nVAR x : INT; i : INT; END_VAR\nFOR i := 1 TO 3 DO x := x + i; END_FOR;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "i");
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].text, "i := 1 TO 3");
    assert!(w[0].operands.is_empty(), "i does not read x: {w:?}");
    let wx = why(src, &r, "x");
    assert_eq!(wx.len(), 1);
    assert_eq!(wx[0].text, "x := x + i");
}

#[test]
fn a_statement_inside_a_comment_over_two_lines_is_not_a_writer() {
    let src = "PROGRAM P\nVAR x : BOOL; y : BOOL; END_VAR\n(* Example: an output follows an input:\n   x := y; *)\nx := TRUE;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "x");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].line, 5);
}

#[test]
fn a_variable_of_a_function_block_with_the_programs_name_is_not_the_programs() {
    let src = "FUNCTION_BLOCK Hyst\nVAR_INPUT x : REAL; END_VAR\nVAR_OUTPUT q : BOOL; END_VAR\nq := x > 1.0;\nq := q AND x < 5.0;\nEND_FUNCTION_BLOCK\nPROGRAM P\nVAR q : BOOL; h : Hyst; END_VAR\nh(x := 2.0);\nq := h.q;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "q");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].line, 10);
}

#[test]
fn an_array_element_that_is_assigned_is_found() {
    let src = "PROGRAM P\nVAR a : ARRAY[0..3] OF INT; b : INT; END_VAR\na[1] := 5;\na[2] := b + 1;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "a[1]");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].text, "a[1] := 5");
    assert_eq!(why(src, &r, "a[2]").len(), 1);
}

#[test]
fn a_one_line_rung_and_a_for_with_do_on_the_next_line_are_found() {
    let src = "PROGRAM P\nVAR a AT %IX0.0 : BOOL; k AT %QX0.0 : BOOL; i : INT; s : INT; END_VAR\nRUNG \"Main contactor\" [a] -- (k);\nFOR i := 1 TO 3\n    DO s := s + i; END_FOR;\nEND_PROGRAM";
    let r = rt(src, 1);
    let w = why(src, &r, "k");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].line, 3);
    let w = why(src, &r, "i");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].text, "i := 1 TO 3");
}

#[test]
fn a_one_line_rung_with_a_title_shows_what_it_reads_also_with_an_umlaut() {
    for title in ["Main contactor", "Fün", "Café"] {
        let src = format!(
            "PROGRAM P\nVAR a AT %IX0.0 : BOOL; b AT %IX0.1 : BOOL; k AT %QX0.0 : BOOL; END_VAR\nRUNG \"{title}\" [a] -- [b] -- (k);\nEND_PROGRAM"
        );
        let r = rt(&src, 1);
        let w = why(&src, &r, "k");
        assert_eq!(w.len(), 1, "{title}: {w:?}");
        let names: Vec<_> = w[0].operands.iter().map(|o| o.0.as_str()).collect();
        assert_eq!(names, ["a", "b"], "{title}");
    }
}

#[test]
fn a_rung_title_with_an_umlaut_keeps_its_letters() {
    let src = "PROGRAM P\nVAR a AT %IX0.0 : BOOL; k AT %QX0.0 : BOOL; END_VAR\nRUNG \"Fün\" [a] -- (k);\nEND_PROGRAM";
    let p = novo_sim::program::Program::parse(src).unwrap();
    assert_eq!(p.rungs[0].title, "Fün");
}
