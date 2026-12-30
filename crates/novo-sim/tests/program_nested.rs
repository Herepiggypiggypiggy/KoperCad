//! Nested structures, array fields and arrays of structures.

use novo_sim::program::{Program, Runtime};

fn run(src: &str, scans: usize) -> Runtime {
    let p = Program::parse(src).unwrap_or_else(|e| panic!("{e}"));
    let mut rt = Runtime::new(p);
    for _ in 0..scans {
        rt.scan(10_000).unwrap();
    }
    rt
}

fn int(rt: &Runtime, n: &str) -> i64 {
    rt.value_of(n).unwrap_or_else(|| panic!("no {n}")).as_int()
}

const TYPES: &str = r#"
TYPE Point : STRUCT x : INT := 1; y : INT; END_STRUCT END_TYPE
TYPE Segment : STRUCT a : Point; b : Point; len : INT; END_STRUCT END_TYPE
TYPE Recipe : STRUCT name : INT; steps : ARRAY [1..3] OF INT; done : BOOL; END_STRUCT END_TYPE
"#;

#[test]
fn a_structure_can_hold_another_with_its_initial_values() {
    let rt = run(
        &format!(
            "{TYPES}\nPROGRAM P\nVAR s : Segment; w : INT; END_VAR\ns.b.x := 9;\ns.b.y := s.a.x + 4;\nw := s.b.x + s.b.y;\nEND_PROGRAM"
        ),
        2,
    );
    assert_eq!(int(&rt, "s.a.x"), 1, "the inner initial value");
    assert_eq!(int(&rt, "s.b.y"), 5);
    assert_eq!(int(&rt, "w"), 14);
}

#[test]
fn a_structure_field_can_be_an_array_indexed_by_a_variable() {
    let rt = run(
        &format!(
            "{TYPES}\nPROGRAM P\nVAR r : Recipe; i : INT; total : INT; END_VAR\nFOR i := 1 TO 3 DO\n    r.steps[i] := i * 10;\nEND_FOR;\ntotal := r.steps[1] + r.steps[2] + r.steps[3];\nEND_PROGRAM"
        ),
        1,
    );
    assert_eq!(int(&rt, "total"), 60);
    assert_eq!(int(&rt, "r.steps[2]"), 20);
}

#[test]
fn an_array_of_structures_is_indexed_before_the_field() {
    let rt = run(
        &format!(
            "{TYPES}\nPROGRAM P\nVAR pts : ARRAY [0..3] OF Point; i : INT; sum : INT; END_VAR\nFOR i := 0 TO 3 DO\n    pts[i].y := pts[i].x + i;\nEND_FOR;\nsum := pts[0].y + pts[1].y + pts[2].y + pts[3].y;\nEND_PROGRAM"
        ),
        1,
    );
    // x is 1 everywhere (initial value), y = 1 + i: 1 + 2 + 3 + 4.
    assert_eq!(int(&rt, "sum"), 10);
    assert_eq!(
        int(&rt, "pts[2].y"),
        3,
        "the watch name reads like the source"
    );
}

#[test]
fn an_array_of_structures_with_nested_fields_works() {
    let rt = run(
        &format!(
            "{TYPES}\nPROGRAM P\nVAR segs : ARRAY [1..2] OF Segment; k : INT; END_VAR\nsegs[2].b.x := 7;\nk := segs[2].b.x + segs[1].a.x;\nEND_PROGRAM"
        ),
        1,
    );
    assert_eq!(int(&rt, "k"), 8);
}

#[test]
fn structures_work_inside_a_user_block() {
    let rt = run(
        &format!(
            "{TYPES}\nFUNCTION_BLOCK Mover\nVAR_INPUT go : BOOL; END_VAR\nVAR s : Segment; hist : ARRAY [1..2] OF Point; END_VAR\nIF go THEN\n    s.b.x := s.b.x + 1;\n    hist[2].y := s.b.x;\nEND_IF;\nEND_FUNCTION_BLOCK\nPROGRAM P\nVAR m : Mover; END_VAR\nm(go := TRUE);\nEND_PROGRAM"
        ),
        3,
    );
    // b.x starts at 1 (the initial value of Point) and grows by one a scan.
    assert_eq!(int(&rt, "m.s.b.x"), 4);
    assert_eq!(int(&rt, "m.hist[2].y"), 4);
}

#[test]
fn mistakes_in_structure_types_are_named() {
    let bad = |src: &str| Program::parse(src).err().unwrap().to_string();
    let e = bad(
        "TYPE T : STRUCT a : Later; END_STRUCT END_TYPE\nPROGRAM P\nVAR t : T; END_VAR\nEND_PROGRAM",
    );
    assert!(e.contains("structure defined above"), "{e}");
    let e = bad(&format!(
        "{TYPES}\nPROGRAM P\nVAR r : ARRAY [1..2] OF Recipe; END_VAR\nEND_PROGRAM"
    ));
    assert!(e.contains("array field"), "{e}");
    let e = bad(&format!(
        "{TYPES}\nPROGRAM P\nVAR pts : ARRAY [0..3] OF Point; q : INT; END_VAR\nq := pts[1].z;\nEND_PROGRAM"
    ));
    assert!(e.contains("not a field"), "{e}");
}

#[test]
fn the_program_check_and_the_watch_table_cope_with_nested_names() {
    let src = format!(
        "{TYPES}\nPROGRAM P\nVAR segs : ARRAY [1..2] OF Segment; r : Recipe; q AT %QX0.0 : BOOL; END_VAR\nsegs[2].b.x := 7;\nr.steps[1] := segs[2].b.x;\nq := r.steps[1] > 3;\nEND_PROGRAM"
    );
    let p = Program::parse(&src).unwrap();
    let findings = novo_sim::program::check::check(&p);
    // Nothing here is wrong: no finding at all, and the report says so.
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(novo_sim::program::check::to_text(&findings), "No findings.");
    let rt = Runtime::new(p);
    assert!(rt.watch().iter().any(|w| w.name == "segs[2].b.x"));
}
