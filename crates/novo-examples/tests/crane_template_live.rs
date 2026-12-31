//! The frequency controlled travel motors of the Overhead crane template turn in the live view
//! (walk row PW-B-310).

use novo_core::{Document, Project};
use novo_examples::gallery::template::crane::{CraneOptions, build_crane_template_on};
use novo_sim::{MotorRun, device_states, is_motor, rest_state, settle};

#[test]
fn a_held_travel_button_turns_the_travel_motors() {
    let mut doc = Document::new(Project::new(""));
    build_crane_template_on(&mut doc, "2026-12-26", CraneOptions::default()).unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let mut poles = rest_state(project);
    let device = |tag: &str| {
        project
            .symbols()
            .filter(|s| {
                s.device()
                    .and_then(|d| project.device(d))
                    .is_some_and(|d| d.tag.to_string() == tag)
            })
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    let mut energized = Default::default();
    let run = |poles: &novo_sim::PoleState, energized: &mut std::collections::BTreeSet<_>| {
        let mut now = settle(project, &netlist, poles, &Default::default(), energized);
        for _ in 0..12 {
            *energized = now.energized.clone();
            now = settle(project, &netlist, poles, &Default::default(), energized);
        }
        now
    };
    for id in device("=CRN+GIR+MCC-S3") {
        poles.set_all(project, id, true);
    }
    run(&poles, &mut energized);
    for id in device("=CRN+GIR+MCC-S3") {
        poles.set_all(project, id, false);
    }
    run(&poles, &mut energized);
    // The motors drawn on a page, as running or not.
    let turning = |page: &str, settled: &novo_sim::Settled| {
        let states = device_states(project, &netlist, settled);
        let on_page: Vec<bool> = project
            .symbols()
            .filter(|s| is_motor(s) && project.page(s.page).is_some_and(|p| p.name == page))
            .map(|s| matches!(states.motors.get(&s.id), Some(MotorRun::Running { .. })))
            .collect();
        assert!(!on_page.is_empty(), "page {page} draws a motor");
        on_page.iter().filter(|&&r| r).count()
    };
    // Bridge: S4 and S5; crab: S7 and S8.
    for (page, button) in [("3", "S4"), ("3", "S5"), ("4", "S7"), ("4", "S8")] {
        let still = run(&poles, &mut energized);
        assert_eq!(
            turning(page, &still),
            0,
            "{button}: stands before the press"
        );
        for id in device(&format!("=CRN+GIR+MCC-{button}")) {
            poles.set_all(project, id, true);
        }
        let held = run(&poles, &mut energized);
        assert!(turning(page, &held) > 0, "{button}: the travel motors turn");
        for id in device(&format!("=CRN+GIR+MCC-{button}")) {
            poles.set_all(project, id, false);
        }
        let released = run(&poles, &mut energized);
        assert_eq!(turning(page, &released), 0, "{button}: stops when released");
    }
}

/// The brake of a frequency controlled motion has a breaker of its own: nothing but it stands
/// between the rails behind the main contactor and the brake's contactor, rectifier and coil.
#[test]
fn every_brake_supply_contactor_is_fed_through_a_two_pole_breaker() {
    let mut doc = Document::new(Project::new(""));
    build_crane_template_on(&mut doc, "2026-12-26", CraneOptions::default()).unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let net = |s: &novo_core::SymbolInstance, name: &str| {
        let i = s.pins.iter().position(|p| p.name == name)?;
        netlist.net_of(novo_core::Endpoint::pin(s.id, i as u16))
    };
    let of = |key: &'static str| project.symbols().filter(move |s| s.symbol.0.ends_with(key));
    let contactors: Vec<_> = of("contactors/main_2p").collect();
    assert!(!contactors.is_empty());
    for contactor in contactors {
        for (input, output) in [("1", "2"), ("3", "4")] {
            let supply = net(contactor, input).expect("wired");
            let breakers = of("protection/mcb_2p")
                .filter(|b| b.page == contactor.page && net(b, output) == Some(supply))
                .count();
            assert_eq!(breakers, 1, "page {:?} pole {input}", contactor.page);
        }
    }
}
