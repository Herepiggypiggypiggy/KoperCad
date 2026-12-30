use novo_sim::fault::FaultKind;
use novo_sim::study::FaultWhat;

use super::study_from_project;
use crate::actions::Action;
use crate::app::gate1_tests::Drive;

/// PW-A-024: a fault on a motor of the drawing is studied behind its breaker,
/// not on a stub hung on the busbar.
#[test]
fn a_motor_fault_is_studied_behind_its_protective_devices() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.doc().project();
    let (mut study, _) = study_from_project(project, &project.netlist(), "plant").expect("devices");
    assert!(!study.devices.is_empty());
    let motor = study
        .nodes
        .iter()
        .find(|n| n.device.is_none())
        .expect("a motor node")
        .name
        .clone();
    study
        .add_fault(
            &format!("-{motor}"),
            FaultWhat::Short {
                kind: FaultKind::ThreePhase,
            },
            0.0,
            0.1,
        )
        .unwrap();
    let prepared = study.prepared();
    assert!(prepared.warnings.is_empty(), "{:?}", prepared.warnings);
    // PW-A-088: the overload relay cannot break a short circuit, so the fuse
    // that clears it is the selective choice, not a failure of selectivity.
    assert!(study.devices.iter().any(|d| d.overload_only));
    let last = prepared.study.scenarios.len() - 1;
    let result = prepared.study.run(last).unwrap();
    let fault = &result.faults[0];
    assert!(fault.selective, "{fault:?}");
}
