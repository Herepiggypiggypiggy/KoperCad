//! PW-B-126: a generated soft starter feeder runs its motor in Live, and passes nothing when the
//! plant is isolated.

use novo_core::{Document, Project};
use novo_examples::lineup::{FeederRow, SupplyInput, lineup_from_rows};
use novo_sim::walkthrough::{Action, Check, MotorIs, Step, Verdict, Walkthrough, run};

#[test]
fn a_soft_starter_feeder_runs_its_motor() {
    let feeder = FeederRow {
        name: "M".into(),
        count: 1,
        power_kw: 11.0,
        starter: "soft".into(),
        control: "local".into(),
        length_m: 20.0,
        heater: false,
        spare: false,
        section: String::new(),
    };
    let supply = SupplyInput {
        id: "p".into(),
        name: "p".into(),
        plant: "=PRB".into(),
        short_circuit_ka: 25.0,
        diversity: 0.7,
    };
    let built = lineup_from_rows(&[feeder], &supply).expect("rows");
    let spec = built.lineup.build_spec().expect("spec");
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &spec).expect("builds");
    let project = doc.project();
    let tag = |end: &str| {
        project
            .devices()
            .map(|d| d.tag.to_string())
            .find(|t| t.ends_with(end))
            .expect(end)
    };
    let step = |t, action| Step {
        t,
        action,
        note: String::new(),
    };
    let steps = vec![
        step(
            0.5,
            Action::Operate {
                device: tag("-S112"),
                pin: None,
                operated: true,
            },
        ),
        step(
            4.0,
            Action::Expect {
                check: Check::Motor {
                    device: tag("-M11"),
                    is: MotorIs::Running,
                },
            },
        ),
    ];
    let walk = Walkthrough {
        format: 1,
        name: "soft".into(),
        description: String::new(),
        tail: 0.5,
        steps,
    };
    for s in run(project, &walk).steps {
        assert_ne!(s.verdict, Verdict::Fail, "{}", s.detail);
    }

    let soft = project
        .symbols()
        .find(|s| s.symbol.0.ends_with("/drives/soft_starter"))
        .expect("a soft starter");
    let isolated =
        novo_sim::unpowered_poles(project, &novo_sim::rest_state(project), &Default::default());
    assert!(novo_sim::rest_state(project).is_closed(soft.id, 0));
    assert!(!isolated.is_closed(soft.id, 0));
}
