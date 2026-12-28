//! A generator's drawings added to another project keep their supply voltage: the Factory
//! builder adds each machine this way, and nothing in it powered up in the live view without it.

use novo_core::{DeviceTag, Document, Project};
use novo_sim::walkthrough::{Action, Check, NetIs, Step, Verdict, Walkthrough, run};
use novo_workflow::append::append_project;

fn example(id: &str) -> Document {
    let mut doc = Document::new(Project::new(""));
    let spec = novo_examples::all_examples(std::path::Path::new("../.."))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap();
    (spec.build)(&mut doc).unwrap();
    doc
}

#[test]
fn an_appended_machine_powers_up_in_a_new_project() {
    let source = example("conveyor-line");
    // A new project, which states no supply voltage of its own.
    let mut site = Document::default();
    for structure in ["=A", "=B"] {
        let structure = DeviceTag::parse(structure).unwrap();
        site.transact("Append", |tx| {
            append_project(tx, source.project(), &structure)
        })
        .unwrap();
    }
    let project = site.project();
    let supplies: Vec<String> = project
        .devices()
        .filter(|d| {
            d.tag.to_string().ends_with("-G1")
                && d.tag.function.first().is_some_and(|f| f == "A" || f == "B")
        })
        .map(|d| d.tag.to_string())
        .collect();
    assert_eq!(supplies.len(), 2);
    let steps = supplies
        .iter()
        .map(|tag| Step {
            t: 2.0,
            action: Action::Expect {
                check: Check::Net {
                    at: format!("{tag}:L+"),
                    is: NetIs::Live,
                },
            },
            note: String::new(),
        })
        .collect();
    let report = run(
        project,
        &Walkthrough {
            format: 1,
            name: "supplies".into(),
            description: String::new(),
            tail: 0.5,
            steps,
        },
    );
    for step in &report.steps {
        assert_eq!(step.verdict, Verdict::Pass, "{}", step.detail);
    }
}

/// Each machine keeps its own supply names to itself: with its main switch open nothing reaches
/// it by name from the main switch of the machine beside it.
#[test]
fn an_appended_machines_main_switch_disconnects_that_machine() {
    let source = example("conveyor-line");
    let mut site = Document::default();
    for structure in ["=A", "=B"] {
        let structure = DeviceTag::parse(structure).unwrap();
        site.transact("Append", |tx| {
            append_project(tx, source.project(), &structure)
        })
        .unwrap();
    }
    let project = site.project();
    let switch = |of: &str| {
        project
            .devices()
            .find(|d| {
                d.tag.to_string().ends_with("-Q0")
                    && d.tag.function.first().is_some_and(|f| f == of)
            })
            .map(|d| d.tag.to_string())
            .unwrap()
    };
    let (a, b) = (switch("A"), switch("B"));
    let expect = |tag: &str, is| Step {
        t: 2.0,
        action: Action::Expect {
            check: Check::Net {
                at: format!("{}Q1:1", tag.strip_suffix("Q0").unwrap()),
                is,
            },
        },
        note: tag.to_owned(),
    };
    // The 24 V control supply behind the same switch.
    let control = |tag: &str, is| Step {
        t: 2.0,
        action: Action::Expect {
            check: Check::Net {
                at: format!("{}G1:L+", tag.strip_suffix("Q0").unwrap()),
                is,
            },
        },
        note: tag.to_owned(),
    };
    let steps = vec![
        Step {
            t: 1.0,
            action: Action::Operate {
                device: a.clone(),
                pin: None,
                operated: true,
            },
            note: String::new(),
        },
        expect(&a, NetIs::Dead),
        expect(&b, NetIs::Live),
        control(&a, NetIs::Dead),
        control(&b, NetIs::Live),
    ];
    let report = run(
        project,
        &Walkthrough {
            format: 1,
            name: "main switch".into(),
            description: String::new(),
            tail: 0.5,
            steps,
        },
    );
    for step in report.steps.iter().filter(|s| s.verdict != Verdict::Done) {
        assert_eq!(step.verdict, Verdict::Pass, "{} {}", step.note, step.detail);
    }
}
