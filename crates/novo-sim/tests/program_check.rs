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
    // Every standard block reads and checks too.
    use novo_sim::program::stdlib::ALL;
    for b in ALL {
        let prog = format!("{}\nPROGRAM P\nEND_PROGRAM", b.source);
        let p = Program::parse(&prog).unwrap_or_else(|e| panic!("{}: {e}", b.name));
        assert!(
            check(&p).iter().all(|f| f.level < Level::Error),
            "{}",
            b.name
        );
    }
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

fn program(vars: &str, body: &str) -> String {
    format!("PROGRAM P\nVAR\n{vars}\nEND_VAR\n{body}\nEND_PROGRAM")
}

#[test]
fn a_variable_and_its_inline_address_are_one_output_driven_twice() {
    let src = program(
        "    a AT %IX0.0 : BOOL;\n    q AT %QX0.0 : BOOL;",
        "q := a;\n%QX0.0 := NOT a;",
    );
    assert!(has(&src, Kind::DoublyWritten), "{:?}", kinds(&src));
}

#[test]
fn two_writes_of_one_output_on_one_line_are_found() {
    let src = program(
        "    a AT %IX0.0 : BOOL;\n    q AT %QX0.0 : BOOL;",
        "q := a; q := NOT a;",
    );
    assert!(has(&src, Kind::DoublyWritten), "{:?}", kinds(&src));
}

#[test]
fn a_word_over_a_bit_is_two_variables_on_overlapping_storage() {
    let src = program(
        "    q AT %QX1.0 : BOOL;\n    w AT %QW0 : INT;\n    a AT %IX0.0 : BOOL;",
        "q := a;\nw := 1;",
    );
    let found = check(&Program::parse(&src).unwrap());
    assert!(
        found
            .iter()
            .any(|f| f.kind == Kind::SharedAddress && f.level == Level::Error),
        "{found:?}"
    );
    // Neighbouring bits are different storage.
    let ok = program(
        "    q AT %QX0.0 : BOOL;\n    r AT %QX0.1 : BOOL;\n    a AT %IX0.0 : BOOL;",
        "q := a;\nr := a;",
    );
    assert!(!has(&ok, Kind::SharedAddress));
}

#[test]
fn an_output_or_input_used_only_by_its_address_is_not_called_unused() {
    let src = program(
        "    q AT %QX0.0 : BOOL;\n    a AT %IX0.0 : BOOL;\n    b AT %IX0.1 : BOOL;",
        "%QX0.0 := %IX0.0;\nIF %IX0.1 THEN %QX0.0 := TRUE; END_IF;",
    );
    let found = kinds(&src);
    assert!(
        !found
            .iter()
            .any(|(k, _)| matches!(k, Kind::OutputNeverWritten | Kind::InputNeverRead)),
        "{found:?}"
    );
}

#[test]
fn array_elements_written_one_each_are_not_one_variable_written_three_times() {
    let src = program(
        "    a : ARRAY[1..3] OF INT;\n    s : INT;",
        "a[1] := 1;\na[2] := 2;\na[3] := 3;\ns := a[1] + a[2] + a[3];",
    );
    assert!(!has(&src, Kind::DoublyWritten), "{:?}", kinds(&src));
}

#[test]
fn a_return_inside_a_loop_inside_a_loop_leaves_both() {
    let src = program(
        "    n : INT;\n    i : INT;",
        "WHILE TRUE DO\n    FOR i := 1 TO 3 DO\n        n := n + 1;\n        IF n > 5 THEN RETURN; END_IF;\n    END_FOR;\nEND_WHILE;",
    );
    assert!(!has(&src, Kind::EndlessLoop), "{:?}", kinds(&src));
    // An EXIT of the inner loop does not leave the outer one.
    let stuck = program(
        "    n : INT;\n    i : INT;",
        "WHILE TRUE DO\n    FOR i := 1 TO 3 DO\n        n := n + 1;\n        EXIT;\n    END_FOR;\nEND_WHILE;",
    );
    assert!(has(&stuck, Kind::EndlessLoop), "{:?}", kinds(&stuck));
}

#[test]
fn a_memory_word_written_twice_is_not_called_an_output() {
    let src = program(
        "    m AT %MW0 : INT;\n    a AT %IX0.0 : BOOL;",
        "IF a THEN %MW0 := 1; END_IF;\nIF NOT a THEN %MW0 := 2; END_IF;\nm := m;",
    );
    let found = check(&Program::parse(&src).unwrap());
    let t = found
        .iter()
        .find(|f| f.kind == Kind::DoublyWritten)
        .map(|f| f.message.clone())
        .unwrap_or_default();
    assert!(t.starts_with("memory address"), "{t}");
}

#[test]
fn an_instance_of_a_user_block_that_is_never_called_is_found() {
    let src = "FUNCTION_BLOCK Filler\nVAR_INPUT step : INT; END_VAR\nVAR_OUTPUT level : INT; END_VAR\nlevel := level + step;\nEND_FUNCTION_BLOCK\nPROGRAM P\nVAR f : Filler; used : Filler; x : INT; END_VAR\nused(step := 1);\nx := used.level;\nEND_PROGRAM";
    let found = check(&Program::parse(src).unwrap());
    let never: Vec<&str> = found
        .iter()
        .filter(|f| f.kind == Kind::BlockNeverCalled)
        .map(|f| f.message.as_str())
        .collect();
    assert_eq!(never.len(), 1, "{found:?}");
    assert!(never[0].contains("`f`"), "{never:?}");
}

#[test]
fn a_set_point_the_panel_writes_is_not_read_but_never_written() {
    use novo_sim::program::check::check_with;
    let src = program(
        "    limit : INT := 50;\n    level : INT;",
        "level := limit;",
    );
    let p = Program::parse(&src).unwrap();
    assert!(
        check(&p).iter().any(|f| f.kind == Kind::ReadNeverWritten),
        "alone the text never writes it"
    );
    assert!(
        !check_with(&p, &["limit".to_owned()])
            .iter()
            .any(|f| f.kind == Kind::ReadNeverWritten)
    );
}

#[test]
fn drawn_cards_with_words_at_even_bytes_check_clean() {
    // An analog card at bytes 2 to 5 and a digital card from byte 8: the shape From drawing writes.
    let src = program(
        "    ai1 AT %IW2 : INT;\n    ai2 AT %IW4 : INT;\n    di AT %IX8.0 : BOOL;\n    q AT %QX0.0 : BOOL;",
        "q := di AND (ai1 > ai2);",
    );
    assert!(!has(&src, Kind::SharedAddress), "{:?}", kinds(&src));
    let clash = program(
        "    ai2 AT %IW4 : INT;\n    di AT %IX4.0 : BOOL;\n    q AT %QX0.0 : BOOL;",
        "q := di AND (ai2 > 1);",
    );
    assert!(has(&clash, Kind::SharedAddress), "{:?}", kinds(&clash));
}

#[test]
fn the_cross_reference_lists_structure_fields() {
    let src = "TYPE Tank : STRUCT level : REAL; limit : REAL; END_STRUCT END_TYPE\nPROGRAM P\nVAR tank : Tank; hi : BOOL; END_VAR\ntank.level := 1.0;\nhi := tank.level > tank.limit;\nEND_PROGRAM";
    let p = novo_sim::program::Program::parse(src).unwrap();
    let rows = novo_sim::program::check::references(&p);
    let level = rows
        .iter()
        .find(|r| r.name == "tank.level")
        .expect("field listed");
    assert!(
        !level.writes.is_empty() && !level.reads.is_empty(),
        "{level:?}"
    );
    assert!(rows.iter().any(|r| r.name == "tank.limit"));
}
