//! STRUCT types: fields are variables `p.x`, in the program and inside user blocks.

use novo_sim::program::{Program, Runtime, Value};

fn run(src: &str, scans: usize) -> Runtime {
    let p = Program::parse(src).unwrap_or_else(|e| panic!("{e}"));
    let mut rt = Runtime::new(p);
    for _ in 0..scans {
        rt.scan(10_000).unwrap();
    }
    rt
}

#[test]
fn a_struct_holds_fields_with_initial_values_that_the_program_reads_and_writes() {
    let rt = run(
        r#"
TYPE Axis : STRUCT
    pos : INT := 5;
    speed : INT;
    on : BOOL;
END_STRUCT END_TYPE
PROGRAM P
VAR
    a : Axis;
    b : Axis;
    sum : INT;
END_VAR
a.pos := a.pos + 1;
b.speed := 7;
sum := a.pos + b.speed + b.pos;
END_PROGRAM
"#,
        3,
    );
    assert_eq!(rt.value_of("sum"), Some(Value::Int(8 + 7 + 5)));
    assert_eq!(rt.value_of("a.pos"), Some(Value::Int(8)));
    assert_eq!(rt.value_of("b.speed"), Some(Value::Int(7)));
}

#[test]
fn a_struct_inside_a_function_block_is_per_instance() {
    let rt = run(
        r#"
TYPE Pair : STRUCT a : INT; b : INT; END_STRUCT END_TYPE
FUNCTION_BLOCK Acc
VAR_INPUT inc : INT; END_VAR
VAR_OUTPUT total : INT; END_VAR
VAR p : Pair; END_VAR
p.a := p.a + inc;
p.b := p.b + 1;
total := p.a * 100 + p.b;
END_FUNCTION_BLOCK
PROGRAM P
VAR x : Acc; y : Acc; ox : INT; oy : INT; END_VAR
x(inc := 2);
y(inc := 5);
ox := x.total;
oy := y.total;
END_PROGRAM
"#,
        2,
    );
    assert_eq!(rt.value_of("ox"), Some(Value::Int(402)));
    assert_eq!(rt.value_of("oy"), Some(Value::Int(1002)));
}

#[test]
fn struct_mistakes_are_said_plainly() {
    let e = |src: &str| Program::parse(src).unwrap_err().to_string();
    assert!(e("TYPE C : INT; END_TYPE PROGRAM P END_PROGRAM").contains("only STRUCT"));
    assert!(
        e("TYPE S : STRUCT x : Foo; END_STRUCT END_TYPE PROGRAM P END_PROGRAM")
            .contains("elementary")
    );
    assert!(
        e("TYPE S : STRUCT x : INT; x : INT; END_STRUCT END_TYPE PROGRAM P END_PROGRAM")
            .contains("twice")
    );
    assert!(
        e("TYPE S : STRUCT x : INT; END_STRUCT END_TYPE PROGRAM P VAR a : S; a : S; END_VAR END_PROGRAM")
            .contains("twice")
    );
    assert!(Program::parse(
        "TYPE S : STRUCT x : INT; END_STRUCT END_TYPE PROGRAM P VAR a : S; END_VAR a.y := 1; END_PROGRAM"
    )
    .is_err());
}

#[test]
fn an_enumeration_names_whole_numbers_for_variables_and_case_labels() {
    let rt = run(
        r#"
TYPE Mode : (idle, run := 5, stop); END_TYPE
PROGRAM P
VAR m : Mode := run; out : INT; n : INT; END_VAR
CASE m OF
    idle: out := 1;
    run: out := 2;
    stop: out := 3;
END_CASE;
n := stop;
m := stop;
END_PROGRAM
"#,
        2,
    );
    assert_eq!(
        rt.value_of("out"),
        Some(Value::Int(3)),
        "second scan sees stop"
    );
    assert_eq!(rt.value_of("n"), Some(Value::Int(6)));
}

#[test]
fn enumeration_mistakes_are_said_plainly() {
    let e = |src: &str| Program::parse(src).unwrap_err().to_string();
    assert!(e("TYPE M : (a, a); END_TYPE PROGRAM P END_PROGRAM").contains("twice"));
    assert!(e("TYPE M : (); END_TYPE PROGRAM P END_PROGRAM").contains("no enumerators"));
}
