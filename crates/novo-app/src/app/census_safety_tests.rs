//! Problem triangles census for the EMC, safety, protection, calculations and
//! standards area (lane T11). Counts the places that still put a problem in
//! front of the person as a toast, a coloured sentence or a banner. The
//! ceiling lives in `handoff/problem-triangles/ceilings/safety.txt` (one file
//! per area, so two lane PRs never edit the same number) and only goes down.

// 2026-12-10: `safety/validation_ui` joined the census, ceiling 66 -> 70. Its four sites are the
// status colours that mark one record or one pre-test result (passed / failed / outdated, holds /
// lost / lost but allowed): a coloured mark on the row it describes, not a sentence about a
// problem. The one real problem sentence ("n pre-tests would fail") is a flag row, not counted.
// 2026-12-10: 70 -> 69. The three safety PDF exports share one path helper and one writer
// (`safety_export_path`, `write_report_output`), which removed a duplicated error site.
const FILES: &[&str] = &[
    "emc/mod",
    "emc/adapter",
    "emc/view",
    "emc/schematic",
    "emc/record",
    "emc/plate",
    "safety/mod",
    "safety/calc",
    "safety/functions",
    "safety/spec_ui",
    "safety/report",
    "safety/validation_ui",
    "protection/mod",
    "calculations/mod",
    "calculations/mechanical",
    "standards/mod",
    "standards/report",
    "electrical",
];

fn census() -> usize {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
    FILES
        .iter()
        .map(|f| {
            let text = std::fs::read_to_string(dir.join(format!("{f}.rs")))
                .unwrap_or_else(|e| panic!("census file {f}.rs: {e}"));
            text.lines()
                .filter(|l| {
                    l.contains("Level::Error")
                        || l.contains("Level::Warning")
                        || l.contains(".error")
                        || l.contains(".warning")
                        || l.contains("banner(")
                })
                .count()
        })
        .sum()
}

#[test]
fn problem_census_safety_stays_under_its_ceiling() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../handoff/problem-triangles/ceilings/safety.txt");
    let ceiling: usize = std::fs::read_to_string(path)
        .expect("ceiling file")
        .trim()
        .parse()
        .expect("a number");
    let now = census();
    assert!(
        now <= ceiling,
        "{now} sites against a ceiling of {ceiling}: show the new problem as a flag, or lower the ceiling when sites go"
    );
}
