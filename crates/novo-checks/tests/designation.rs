//! Pin designations of one device (`DuplicatePin`, IEC 61666 clause 4.1).

use novo_checks::{Problem, ProblemKind, check};
use novo_core::*;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

fn duplicates(project: &Project) -> Vec<Problem> {
    check(project)
        .into_iter()
        .filter(|p| p.kind == ProblemKind::DuplicatePin)
        .collect()
}

/// A device drawn as two symbols with the given pin names.
fn drawn(first: &[&str], second: &[&str]) -> Project {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let device = tx.add_device(tag("-K1"), "")?;
            for (n, names) in [first, second].into_iter().enumerate() {
                let pins = names
                    .iter()
                    .enumerate()
                    .map(|(i, name)| Pin::new(*name, 0.0, i as f64 * 8.0))
                    .collect();
                tx.place_symbol(
                    page,
                    "contact_no",
                    Placement::at(Point::new(10.0 + 40.0 * n as f64, 10.0)),
                    pins,
                    SymbolRole::Device {
                        device,
                        main: n == 0,
                    },
                )?;
            }
            Ok(())
        })
        .unwrap();
    project
}

#[test]
fn distinct_pin_names_are_clean() {
    assert!(duplicates(&drawn(&["13", "14"], &["23", "24"])).is_empty());
}

#[test]
fn the_same_pin_name_on_two_symbols_of_one_device_is_flagged_once() {
    let found = duplicates(&drawn(&["13", "14"], &["13", "24"]));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("-K1:13"), "{}", found[0].message);
    assert_eq!(found[0].at.len(), 2);
}

#[test]
fn two_pins_of_one_symbol_with_one_name_are_flagged() {
    assert_eq!(duplicates(&drawn(&["A1", "A1"], &["A2"])).len(), 1);
}

#[test]
fn unnamed_pins_are_left_to_the_pin_name_checks() {
    assert!(duplicates(&drawn(&["", " "], &["", "24"])).is_empty());
}

/// Entry points of one terminal (IEC 61666:2010 Annex A, informative).
mod entry_points {
    use super::*;

    fn strip(names: &[&str]) -> Project {
        let mut project = Project::default();
        project
            .transact("build", |tx| {
                let strip = tx.add_terminal_strip(tag("-X1"))?;
                for name in names {
                    tx.add_terminal(strip, *name)?;
                }
                Ok(())
            })
            .unwrap();
        project
    }

    fn found(project: &Project) -> Vec<Problem> {
        check(project)
            .into_iter()
            .filter(|p| p.kind == ProblemKind::EntryPointName)
            .collect()
    }

    #[test]
    fn entries_without_a_base_terminal_are_fine() {
        assert!(found(&strip(&["11.1", "11.2", "12.1", "12.2"])).is_empty());
        assert!(found(&strip(&["11.A", "11.B"])).is_empty());
    }

    #[test]
    fn a_base_terminal_next_to_its_entries_is_ambiguous() {
        let p = found(&strip(&["11", "11.1", "11.2"]));
        assert_eq!(p.len(), 1);
        assert!(
            p[0].message.contains("does not name one terminal"),
            "{}",
            p[0].message
        );
    }

    #[test]
    fn numbers_and_letters_on_one_terminal_are_one_problem() {
        let p = found(&strip(&["11.1", "11.B"]));
        assert_eq!(p.len(), 1);
        assert!(
            p[0].message.contains("numbers and with letters"),
            "{}",
            p[0].message
        );
    }

    #[test]
    fn plain_names_with_a_full_stop_and_no_entries_are_left_alone() {
        assert!(found(&strip(&["1", "2", "PE", "3.5"])).is_empty());
    }
}
