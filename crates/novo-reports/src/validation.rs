//! The safety validation record as a report: for each safety function the tests of its validation
//! plan with the steps, the expected result, the simulated pre-test beside it and what the person
//! recorded on the machine (result, by, date, measured value, note), with sign-off lines.
//!
//! The report reads a plain [`ValidationReportInput`], filled by the app from
//! `novo_checks::validation`, so it stays independent of how the records are stored.
//!
//! The simulated pre-test is a rehearsal of the drawing, not a validation; every function section
//! says so, and the status of a test whose function changed afterwards is printed as outdated.

use crate::safety::wrap;
use crate::table::{Column, ReportOutput, Section};

/// Id of the validation record in exports.
pub const REPORT_ID: &str = "safety-validation";

/// Printed under every function.
pub const PRE_TEST_NOTE: &str = "The simulated pre-test rehearses the drawing with the fault injected. It is not a validation: real device times, wiring on site and failure rates are not in it. The result on the machine is what validates.";

/// Characters of the Detail column that fit on a printed sheet.
const DETAIL_CHARS: usize = 78;

/// One test of the plan and its record.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TestRow {
    pub kind: String,
    pub title: String,
    pub steps: Vec<String>,
    pub expected: String,
    /// The simulated pre-test; empty when none was run.
    pub pre_test: String,
    /// `Open`, `Passed`, `Failed`, `Not applicable` or `Outdated, test again`.
    pub status: String,
    pub by: String,
    pub date: String,
    pub measured: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FunctionValidation {
    pub name: String,
    pub tests: Vec<TestRow>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ValidationReportInput {
    pub project_name: String,
    pub functions: Vec<FunctionValidation>,
}

fn row(item: &str, detail: &str, result: &str) -> Vec<crate::table::Cell> {
    vec![item.into(), detail.into(), result.into()]
}

fn push_wrapped(s: &mut Section, item: &str, text: &str, result: &str) {
    for (n, line) in wrap(text, DETAIL_CHARS).iter().enumerate() {
        s.push(
            if n == 0 {
                row(item, line, result)
            } else {
                row("", line, "")
            },
            Vec::new(),
        );
    }
}

/// The validation record, one section (one page) per safety function.
pub fn validation_report(input: &ValidationReportInput) -> ReportOutput {
    let mut sections = Vec::new();
    for (i, f) in input.functions.iter().enumerate() {
        let passed = f
            .tests
            .iter()
            .filter(|t| t.status == "Passed" || t.status == "Not applicable")
            .count();
        let title = format!("Validation {}: {}", i + 1, f.name);
        let mut s = Section::new(
            &format!("validation-{}", i + 1),
            &title,
            vec![
                Column::new("item", "Item", 14.0),
                Column::new("detail", "Detail", 60.0),
                Column::new("result", "Result", 22.0),
            ],
        );
        s.push(row("Project", &input.project_name, ""), Vec::new());
        s.push(
            row(
                "Progress",
                &format!("{passed} of {} tests passed or explained", f.tests.len()),
                if !f.tests.is_empty() && passed == f.tests.len() {
                    "Complete"
                } else {
                    "Not complete"
                },
            ),
            Vec::new(),
        );
        for (n, t) in f.tests.iter().enumerate() {
            push_wrapped(
                &mut s,
                &format!("{}. {}", n + 1, t.kind),
                &t.title,
                &t.status,
            );
            for (k, step) in t.steps.iter().enumerate() {
                push_wrapped(&mut s, "", &format!("{}) {step}", k + 1), "");
            }
            push_wrapped(&mut s, "Expected", &t.expected, "");
            if !t.pre_test.is_empty() {
                push_wrapped(&mut s, "Pre-test", &t.pre_test, "simulated");
            }
            let mut rec = Vec::new();
            if !t.by.is_empty() || !t.date.is_empty() {
                rec.push(format!("by {} on {}", t.by, t.date));
            }
            if !t.measured.is_empty() {
                rec.push(format!("measured {}", t.measured));
            }
            if !t.note.is_empty() {
                rec.push(format!("note: {}", t.note));
            }
            if !rec.is_empty() {
                push_wrapped(&mut s, "Recorded", &rec.join("; "), "");
            }
        }
        push_wrapped(&mut s, "Note", PRE_TEST_NOTE, "");
        s.keep_tail = 6;
        for who in ["Tested by", "Checked by", "Revision and date"] {
            s.push(row(who, "______________________", ""), Vec::new());
        }
        sections.push(s);
    }
    ReportOutput {
        report: REPORT_ID.into(),
        title: "Safety validation record".into(),
        revision: 0,
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> ValidationReportInput {
        ValidationReportInput {
            project_name: "Plant".into(),
            functions: vec![FunctionValidation {
                name: "Stop".into(),
                tests: vec![
                    TestRow {
                        kind: "Trigger".into(),
                        title: "Operate -S0 while the machine runs".into(),
                        steps: vec!["Start.".into(), "Operate -S0.".into()],
                        expected: "The machine stops.".into(),
                        pre_test: "The safe state is reached.".into(),
                        status: "Passed".into(),
                        by: "TV".into(),
                        date: "2026-12-10".into(),
                        measured: "38 ms".into(),
                        note: String::new(),
                    },
                    TestRow {
                        kind: "Fault".into(),
                        title: "Contactor welded".into(),
                        expected: "One fault does not lose the function.".into(),
                        status: "Outdated, test again".into(),
                        ..TestRow::default()
                    },
                ],
            }],
        }
    }

    fn text(r: &ReportOutput) -> String {
        r.sections
            .iter()
            .flat_map(|s| s.rows.iter())
            .flat_map(|row| row.cells.iter())
            .map(|c| format!("{c:?}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn one_page_per_function_with_records_and_the_honest_note() {
        let r = validation_report(&input());
        assert_eq!(r.sections.len(), 1);
        let t = text(&r);
        for needle in [
            "1. Trigger",
            "Operate -S0 while the machine runs",
            "by TV on 2026-12-10; measured 38 ms",
            "Outdated, test again",
            "1 of 2 tests passed or explained",
            "Not complete",
            "not a validation",
            "Tested by",
        ] {
            assert!(t.contains(needle), "{needle} missing in {t}");
        }
    }

    #[test]
    fn a_function_with_every_test_passed_is_complete() {
        let mut i = input();
        i.functions[0].tests.truncate(1);
        assert!(text(&validation_report(&i)).contains("Complete"));
    }

    #[test]
    fn the_sign_off_lines_never_stand_alone_on_the_last_page() {
        let setup = crate::PageSetup::default();
        let per = setup.rows_per_page();
        // Walk the number of tests so the sign-off block lands on every position near a page break.
        for n in 1..40 {
            let mut i = input();
            let t = i.functions[0].tests[1].clone();
            i.functions[0].tests = vec![t; n];
            let r = validation_report(&i);
            let rows = r.sections[0].rows.len();
            let pages = crate::paginate(&r, &setup);
            let last = pages.last().unwrap();
            if pages.len() > 1 {
                assert!(
                    last.rows.len() > 3,
                    "{n} tests, {rows} rows, {per} per page: last page holds only {} rows",
                    last.rows.len()
                );
            }
        }
    }
}
