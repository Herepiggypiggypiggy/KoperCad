//! What the lesson `alu-315-script-it` tells the learner a terminal prints, on the motor control
//! centre it saves from the app: the check exits 0, the query gives one row per location, and
//! the parts list is written as a workbook.

use std::path::Path;

fn novo(args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = novo_cli::run(
        std::iter::once("kopercad-cli").chain(args.iter().copied()),
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_script_lesson_commands_give_the_exit_code_rows_and_file_it_says() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("mcc.kopercad");
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/motor-control-centre");
    let (code, out, err) = novo(&[
        "example",
        "build",
        spec.to_str().unwrap(),
        "--output",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");

    // The design check of the example exits 0.
    let (code, out, _) = novo(&["check", file.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");

    // One row per location, the field against the cabinet.
    let (code, out, err) = novo(&[
        "query",
        file.to_str().unwrap(),
        "SELECT location, count(*) AS devices FROM devices GROUP BY location",
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("+CAB") && out.contains("+FLD"), "{out}");
    assert!(out.contains("(2 rows)"), "{out}");

    // The parts list is written as a workbook.
    let bom = dir.path().join("mcc-bom.xlsx");
    let (code, out, err) = novo(&[
        "export",
        "bom",
        file.to_str().unwrap(),
        "-o",
        bom.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(bom.metadata().unwrap().len() > 0);
}
