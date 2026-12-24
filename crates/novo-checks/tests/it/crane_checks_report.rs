//! The design report, the mapping to generic rules, and guards on the whole rule pack.

use novo_checks::crane::*;

const TESTS: [&str; 4] = [
    include_str!("crane_checks_sizing.rs"),
    include_str!("crane_checks_drawing.rs"),
    include_str!("crane_checks_connections_safety.rs"),
    include_str!("crane_checks_naming_parts_docs.rs"),
];

/// A small project that passes every check that has data.
fn good() -> Model {
    let motor = |tag: &str| Motor {
        tag: tag.into(),
        unit: "bridge".into(),
        role: Role::Bridge,
        fast_a: Some(2.1),
        slow_a: Some(2.6),
        rpm: Some(1400.0),
        ed_percent: Some(40.0),
        symbol_type: "T1".into(),
        nameplate_type: "T1".into(),
    };
    Model {
        motors: vec![motor("-M1"), motor("-M2")],
        breakers: vec![Breaker {
            tag: "-Q1".into(),
            rated_a: 6.3,
            range_a: Some((3.97, 6.3)),
            setting_a: Some(5.2),
            shows_setting: true,
            protects: Protects::Unit("bridge".into()),
            upstream: None,
        }],
        contactors: vec![Contactor {
            tag: "-K1".into(),
            unit: "bridge".into(),
            function: ContactorFunction::Direction,
            ac3_a: 12.0,
        }],
        ..Model::default()
    }
}

fn bad() -> Model {
    let mut m = good();
    m.breakers[0].setting_a = Some(7.0);
    m.contactors[0].ac3_a = 4.0;
    m.documentation = Some(Documentation::default());
    m
}

#[test]
fn good_project_is_clean_and_run_is_deterministic() {
    let s = Settings::default();
    let m = good();
    let before = m.clone();
    assert_eq!(run(&m, &s), vec![]);
    assert_eq!(m, before, "checks never edit the model");
    let b = bad();
    assert_eq!(run(&b, &s), run(&b, &s));
}

#[test]
fn findings_come_sorted_by_group_and_id() {
    let f = run(&bad(), &Settings::default());
    let keys: Vec<(char, &str)> = f.iter().map(|x| (x.group.letter(), x.check)).collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted);
    assert!(
        f.iter()
            .any(|x| x.check == "D05" && x.severity == Severity::Error)
    );
    assert!(f.iter().any(|x| x.check == "H04"));
}

#[test]
fn report_lists_summary_findings_assumptions_and_checklist() {
    let s = Settings::default();
    let f = run(&bad(), &s);
    let r = report_markdown(
        &f,
        &s,
        &ReportOptions {
            title: "Example crane".into(),
            two_cranes: false,
        },
    );
    assert!(r.starts_with("# Example crane\n"));
    assert!(r.contains("Errors must be fixed"));
    assert!(r.contains("**D05** [error] -K1"));
    assert!(r.contains("### H Documentation"));
    assert!(r.contains("- `d.ampacity_a` in the rules file"));
    assert!(r.contains("- [ ] I01 "));
    assert!(!r.contains("I14"), "two-crane item only for two cranes");
    let two = report_markdown(
        &[],
        &s,
        &ReportOptions {
            title: String::new(),
            two_cranes: true,
        },
    );
    assert!(two.starts_with("# Project check report\n"));
    assert!(two.contains("Nothing found."));
    assert!(two.contains("No errors."));
    assert!(two.contains("I14"));
}

#[test]
fn summary_counts_match_the_findings() {
    let s = Settings::default();
    let f = run(&bad(), &s);
    let r = report_markdown(&f, &s, &ReportOptions::default());
    for g in [Group::D, Group::H] {
        let n = |sev| {
            f.iter()
                .filter(|x| x.group == g && x.severity == sev)
                .count()
        };
        let row = format!(
            "| {} {} | {} | {} | {} |",
            g.letter(),
            g.title(),
            n(Severity::Error),
            n(Severity::Warning),
            n(Severity::Info)
        );
        assert!(r.contains(&row), "missing `{row}` in\n{r}");
    }
}

#[test]
fn assumptions_follow_the_rules_file() {
    let text = DEFAULT_RULES.replace("basis = \"assumed\"", "basis = \"default\"");
    let s = Settings::parse(&text).unwrap();
    assert!(s.assumed.is_empty());
    let r = report_markdown(&[], &s, &ReportOptions::default());
    assert!(r.contains("No thresholds are marked as assumed."));
}

#[test]
fn every_check_has_one_mapping_and_the_named_generic_rule_exists() {
    let lib = include_str!("../../src/lib.rs");
    assert_eq!(MAPPING.len(), CATALOGUE.len());
    for d in CATALOGUE {
        let n = MAPPING.iter().filter(|m| m.id == d.id).count();
        assert_eq!(n, 1, "{} has {n} mapping rows", d.id);
    }
    for m in MAPPING {
        assert!(def(m.id).is_some(), "{} is not in the catalogue", m.id);
        assert!(!m.note.is_empty());
        if let Some(kind) = m.existing {
            assert!(
                lib.contains(&format!("(ProblemKind::{kind})")),
                "{} maps to unknown ProblemKind::{kind}",
                m.id
            );
        }
    }
    let table = catalogue_markdown();
    assert_eq!(table.lines().count(), CATALOGUE.len() + 2);
    assert!(table.contains("| D02 | error |"));
}

#[test]
fn every_check_is_exercised_by_a_test() {
    for d in CATALOGUE {
        let quoted = format!("\"{}\"", d.id);
        assert!(
            TESTS.iter().any(|t| t.contains(&quoted)),
            "no test names check {}",
            d.id
        );
    }
}

#[test]
fn design_document_table_is_the_generated_catalogue() {
    let doc = include_str!("../../../../docs/design/crane-checks.md");
    assert!(
        doc.contains(&catalogue_markdown()),
        "docs/design/crane-checks.md is out of date: regenerate its table"
    );
    assert!(doc.contains(&format!("{} checks", CATALOGUE.len())));
}
