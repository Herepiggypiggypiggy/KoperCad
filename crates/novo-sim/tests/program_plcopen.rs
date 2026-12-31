//! PLCopen XML in and out of the interpreter.

use novo_sim::program::{Address, Program, Runtime, plcopen};

fn a(t: &str) -> Address {
    Address::parse(t).unwrap()
}

const ST_PROJECT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<project xmlns="http://www.plcopen.org/xml/tc6_0201">
  <fileHeader companyName="x" productName="y" productVersion="1" creationDateTime="2020-01-01T00:00:00"/>
  <types>
    <pous>
      <pou name="Pulse" pouType="functionBlock">
        <interface>
          <inputVars><variable name="go"><type><BOOL/></type></variable></inputVars>
          <outputVars><variable name="q"><type><BOOL/></type></variable></outputVars>
        </interface>
        <body><ST><xhtml xmlns="http://www.w3.org/1999/xhtml">q := go AND 1 &lt; 2;</xhtml></ST></body>
      </pou>
      <pou name="Main" pouType="program">
        <interface>
          <localVars>
            <variable name="start" address="%IX0.0"><type><BOOL/></type></variable>
            <variable name="lamp" address="%QX0.0"><type><BOOL/></type></variable>
            <variable name="limit"><type><INT/></type><initialValue><simpleValue value="7"/></initialValue></variable>
            <variable name="p"><type><derived name="Pulse"/></type></variable>
          </localVars>
        </interface>
        <body><ST><xhtml xmlns="http://www.w3.org/1999/xhtml">
p(go := start);
lamp := p.q AND limit = 7;
</xhtml></ST></body>
      </pou>
    </pous>
  </types>
</project>"#;

#[test]
fn st_units_import_and_the_program_runs_with_its_block() {
    let imp = plcopen::read(ST_PROJECT).unwrap();
    assert!(imp.skipped.is_empty(), "{:?}", imp.skipped);
    assert_eq!(imp.pous.len(), 2);
    let src = imp.program_source(None).unwrap();
    let mut r = Runtime::new(Program::parse(&src).unwrap_or_else(|e| panic!("{e}\n{src}")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    assert!(r.output_bool(a("%QX0.0")));
}

const LD_PROJECT: &str = r#"<project xmlns="http://www.plcopen.org/xml/tc6_0201">
  <types><pous>
    <pou name="Seal" pouType="program">
      <interface><localVars>
        <variable name="start" address="%IX0.0"><type><BOOL/></type></variable>
        <variable name="stop" address="%IX0.1"><type><BOOL/></type></variable>
        <variable name="run" address="%QX0.0"><type><BOOL/></type></variable>
      </localVars></interface>
      <body><LD>
        <leftPowerRail localId="1"><connectionPointOut/></leftPowerRail>
        <contact localId="2" variable="start"><connectionPointIn><connection refLocalId="1"/></connectionPointIn></contact>
        <contact localId="3" variable="run"><connectionPointIn><connection refLocalId="1"/></connectionPointIn></contact>
        <contact localId="4" variable="stop" negated="true">
          <connectionPointIn><connection refLocalId="2"/><connection refLocalId="3"/></connectionPointIn>
        </contact>
        <coil localId="5" variable="run"><connectionPointIn><connection refLocalId="4"/></connectionPointIn></coil>
      </LD></body>
    </pou>
  </pous></types>
</project>"#;

#[test]
fn a_ladder_body_becomes_a_working_seal_in() {
    let imp = plcopen::read(LD_PROJECT).unwrap();
    assert!(imp.skipped.is_empty(), "{:?}", imp.skipped);
    let src = imp.program_source(Some("seal")).unwrap();
    let mut r = Runtime::new(Program::parse(&src).unwrap_or_else(|e| panic!("{e}\n{src}")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    r.set_input_bool(a("%IX0.0"), false);
    r.scan(10_000).unwrap();
    assert!(
        r.output_bool(a("%QX0.0")),
        "held by its own contact:\n{src}"
    );
    r.set_input_bool(a("%IX0.1"), true);
    r.scan(10_000).unwrap();
    assert!(!r.output_bool(a("%QX0.0")));
}

#[test]
fn what_cannot_be_read_is_listed_with_the_reason_not_dropped() {
    let xml = r#"<project><types><pous>
      <pou name="G" pouType="program"><interface/><body><FBD/></body></pou>
      <pou name="E" pouType="program"><interface/><body><LD>
        <leftPowerRail localId="1"/>
        <contact localId="2" variable="a" edge="rising"><connectionPointIn><connection refLocalId="1"/></connectionPointIn></contact>
        <coil localId="3" variable="y"><connectionPointIn><connection refLocalId="2"/></connectionPointIn></coil>
      </LD></body></pou>
      <pou name="S" pouType="program"><interface><localVars><variable name="t"><type><wstring/></type></variable></localVars></interface><body><ST><xhtml>x:=1;</xhtml></ST></body></pou>
      <pou name="Ok" pouType="program"><interface/><body><ST><xhtml>;</xhtml></ST></body></pou>
    </pous></types></project>"#;
    let imp = plcopen::read(xml).unwrap();
    assert_eq!(imp.pous.len(), 1);
    assert_eq!(imp.skipped.len(), 3);
    assert!(
        imp.skipped[0].contains("FBD body is not read yet"),
        "{:?}",
        imp.skipped
    );
    assert!(imp.skipped[1].contains("edge contact"), "{:?}", imp.skipped);
    assert!(imp.skipped[2].contains("WSTRING"), "{:?}", imp.skipped);
}

#[test]
fn damaged_files_are_refused_with_a_line() {
    for (xml, needle) in [
        ("", "no XML element"),
        ("<project><types>", "never closed"),
        ("<project></types>", "closes"),
        ("<foo/>", "not a PLCopen"),
        ("<project><types/></project>", "no `<pous>`"),
        ("<project a=b/>", "needs quotes"),
    ] {
        let e = plcopen::read(xml).expect_err(xml).to_string();
        assert!(e.contains(needle), "{xml:?}: {e}");
    }
    let deep = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
    assert!(
        plcopen::read(&deep)
            .unwrap_err()
            .to_string()
            .contains("deeper")
    );
}

#[test]
fn entities_and_cdata_in_the_body_are_read() {
    let xml = r#"<project><types><pous><pou name="C" pouType="program"><interface>
      <localVars><variable name="a" address="%IX0.0"><type><BOOL/></type></variable><variable name="y" address="%QX0.0"><type><BOOL/></type></variable></localVars></interface>
      <body><ST><xhtml><![CDATA[y := a AND 1 < 2;]]></xhtml></ST></body></pou></pous></types></project>"#;
    let imp = plcopen::read(xml).unwrap();
    assert!(imp.pous[0].source.contains("y := a AND 1 < 2;"));
    Program::parse(&imp.pous[0].source).unwrap();
}

#[test]
fn a_program_written_and_read_back_runs_the_same() {
    let src = "PROGRAM Motor\nVAR\n    start AT %IX0.0 : BOOL;\n    stop AT %IX0.1 : BOOL;\n    run AT %QX0.0 : BOOL;\n    limit : INT := 7;\nEND_VAR\nrun := (start OR run) AND NOT stop AND limit = 7;\nEND_PROGRAM\n";
    let xml = plcopen::write(src).unwrap();
    assert!(xml.contains("pouType=\"program\""));
    assert!(xml.contains("address=\"%IX0.0\""));
    let back = plcopen::read(&xml).unwrap();
    assert!(back.skipped.is_empty(), "{:?}", back.skipped);
    let text = back.program_source(None).unwrap();
    let mut r = Runtime::new(Program::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}")));
    r.set_input_bool(a("%IX0.0"), true);
    r.scan(10_000).unwrap();
    r.set_input_bool(a("%IX0.0"), false);
    r.scan(10_000).unwrap();
    assert!(r.output_bool(a("%QX0.0")));
}

#[test]
fn writing_refuses_what_it_cannot_carry() {
    let e = plcopen::write(
        "PROGRAM P\nVAR\n  a AT %IX0.0 : BOOL;\nEND_VAR\nRUNG \"r\"\n  [a];\nEND_PROGRAM\n",
    );
    assert!(e.is_err());
}

const FULL: &str = "\
(* a program with types, a block with VAR_IN_OUT and a function *)
TYPE Mode : (idle, filling := 5, done); END_TYPE
TYPE Tank : STRUCT
    level : INT;
    limit : INT := 50;
    mark : ARRAY [1..2] OF INT;
END_STRUCT END_TYPE

FUNCTION_BLOCK Filler
VAR_INPUT step : INT := 5; END_VAR
VAR_IN_OUT level : INT; END_VAR
VAR_OUTPUT busy : BOOL; END_VAR
level := level + step;
busy := TRUE; (* VAR is not a section here; END_VAR neither *)
END_FUNCTION_BLOCK

FUNCTION Twice : INT
VAR_INPUT x : INT; END_VAR
Twice := x * 2;
END_FUNCTION

PROGRAM Filling
VAR
    start AT %IX0.0 : BOOL;
    valve AT %QX0.0 : BOOL;
    mode : Mode;
    tank : Tank;
    fill : Filler;
    msg : STRING;
    hist : ARRAY [0..2] OF INT;
END_VAR
VAR CONSTANT cap : INT := 100; END_VAR
msg := 'Ready; (* not a comment *)';
IF start THEN
    fill(step := 5, level := tank.level);
    hist[1] := Twice(tank.level);
END_IF;
valve := tank.level >= tank.limit AND tank.level < cap;
END_PROGRAM
";

#[test]
fn blocks_functions_types_strings_and_in_outs_survive_a_round_trip() {
    let xml = plcopen::write(FULL).unwrap_or_else(|e| panic!("{e}"));
    assert!(xml.contains("pouType=\"functionBlock\""), "{xml}");
    assert!(xml.contains("pouType=\"function\""));
    assert!(xml.contains("<inOutVars>"));
    assert!(xml.contains("<string/>"));
    assert!(xml.contains("<struct>") && xml.contains("<enum>"));
    assert!(xml.contains("<returnType><INT/></returnType>"));
    assert!(xml.contains("constant=\"true\""));
    let back = plcopen::read(&xml).unwrap();
    assert!(back.skipped.is_empty(), "{:?}", back.skipped);
    assert_eq!(back.types.len(), 2);
    assert_eq!(back.pous.len(), 3);
    let text = back.program_source(Some("Filling")).unwrap();
    let mut r = Runtime::new(Program::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}")));
    r.set_input_bool(a("%IX0.0"), true);
    for _ in 0..10 {
        r.scan(10_000).unwrap();
    }
    assert!(r.output_bool(a("%QX0.0")), "level reached 50: {text}");
    assert_eq!(r.value_of("tank.level").unwrap().as_int(), 50);
    assert_eq!(r.value_of("hist[1]").unwrap().as_int(), 100);
}

#[test]
fn a_comment_or_text_that_looks_like_a_section_does_not_confuse_the_writer() {
    let xml = plcopen::write(FULL).unwrap();
    // The string literal with a comment mark stays in the body, escaped, untouched.
    assert!(xml.contains("Ready; (* not a comment *)"));
}

#[test]
fn a_block_with_a_ladder_body_is_refused_with_its_name() {
    let src = "FUNCTION_BLOCK B\nVAR_INPUT a : BOOL; END_VAR\nVAR_OUTPUT q : BOOL; END_VAR\nRUNG \"r\"\n  [a] ( q );\nEND_FUNCTION_BLOCK\nPROGRAM P\nVAR b : B; END_VAR\nb(a := TRUE);\nEND_PROGRAM\n";
    assert!(
        plcopen::write(src).is_err(),
        "a ladder body in a block is not written"
    );
}

#[test]
fn comments_behind_declarations_do_not_end_up_in_names_or_types() {
    let src = "PROGRAM Motor\nVAR\n    start AT %IX0.0 : BOOL; (* S1 start, NO *)\n    stop_ok\tAT\t%IX0.1 : BOOL; // NC stop\n    run AT %QX0.0 : BOOL;\nEND_VAR\nrun := start OR run;\nEND_PROGRAM\n";
    let xml = plcopen::write(src).unwrap();
    assert!(xml.contains("name=\"start\""), "{xml}");
    assert!(xml.contains("name=\"stop_ok\""), "{xml}");
    assert!(
        xml.contains("address=\"%IX0.1\""),
        "a tab before AT keeps the address: {xml}"
    );
    assert!(
        !xml.contains("S1 start") && !xml.contains("NC stop"),
        "{xml}"
    );
    let back = plcopen::read(&xml).unwrap();
    let text = back.program_source(None).unwrap();
    Program::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
}

#[test]
fn comments_in_fields_enum_items_and_a_return_type_are_dropped() {
    let src = "TYPE Tank : STRUCT\n    level : INT; (* mm *)\n    limit : INT := 50; // max\nEND_STRUCT END_TYPE\nTYPE Mode : (idle, (* waiting *) filling, done); END_TYPE\nFUNCTION F : INT (* note *)\nVAR_INPUT a : INT; END_VAR\nF := a;\nEND_FUNCTION\nPROGRAM P\nVAR t : Tank; END_VAR\nt.level := F(a := 1);\nEND_PROGRAM\n";
    let xml = plcopen::write(src).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        xml.contains("name=\"level\"") && xml.contains("name=\"limit\""),
        "{xml}"
    );
    assert!(xml.contains("<value name=\"filling\"/>"), "{xml}");
    assert!(xml.contains("<returnType><INT/></returnType>"), "{xml}");
    assert!(
        !xml.contains("mm") && !xml.contains("waiting") && !xml.contains("note"),
        "{xml}"
    );
}

#[test]
fn an_indented_or_crlf_il_body_is_refused_and_an_st_line_starting_with_sfc_is_not() {
    let il = "PROGRAM P\r\nVAR a : BOOL; END_VAR\r\n  IL\r\n  LD a\r\n  ST a\r\nEND_PROGRAM\r\n";
    assert!(
        plcopen::write(il).is_err(),
        "IL with CRLF and an indent is not Structured Text"
    );
    let st = "PROGRAM P\nVAR sfcReady : BOOL; END_VAR\nsfcReady := TRUE;\nEND_PROGRAM\n";
    plcopen::write(st).unwrap_or_else(|e| panic!("an ST line may start with sfc: {e}"));
}

#[test]
fn a_language_word_with_more_behind_it_on_its_line_is_still_refused() {
    for body in ["IL LD a\n    ST q", "SFC STEP s1", "FBD x"] {
        let src = format!("PROGRAM P\nVAR a : BOOL; q : BOOL; END_VAR\n{body}\nEND_PROGRAM");
        let r = plcopen::write(&src);
        assert!(r.is_err(), "{body} was written");
    }
    let ok = "PROGRAM P\nVAR il : INT; END_VAR\nil := 1;\nEND_PROGRAM";
    assert!(
        plcopen::write(ok).is_ok(),
        "an ST statement that starts with those letters"
    );
}

#[test]
fn a_type_that_cannot_be_read_is_refused_and_a_readable_one_is_not_changed() {
    let wrap = |decl: &str| format!("PROGRAM P\nVAR {decl} END_VAR\nEND_PROGRAM");
    let xml = plcopen::write(&wrap("a : ARRAY[1..3]\n\tOF\n\tREAL;")).unwrap();
    assert!(
        xml.contains("lower=\"1\" upper=\"3\"") && xml.contains("<REAL/>"),
        "{xml}"
    );
    // A type named like an array is a name, not an array.
    let src = "TYPE ArrayData : STRUCT n : INT; END_STRUCT END_TYPE\nPROGRAM P\nVAR b : ArrayData; END_VAR\nEND_PROGRAM";
    let xml = plcopen::write(src).unwrap();
    assert!(xml.contains("<derived name=\"ArrayData\"/>"), "{xml}");
    assert!(plcopen::write(&wrap("c : ARRAY[1..2, 1..3] OF INT;")).is_err());
    let xml =
        plcopen::write("FUNCTION F : REAL VAR_INPUT x : INT; END_VAR\nF := 1.0;\nEND_FUNCTION")
            .unwrap();
    assert!(xml.contains("<returnType><REAL/></returnType>"), "{xml}");
}
