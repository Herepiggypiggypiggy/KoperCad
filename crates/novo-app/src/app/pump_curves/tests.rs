use novo_examples::lineup::{Control, PumpStationInput};

use novo_examples::pumping::library::{self, LibraryPump};

use super::{Sizes, overload, stations, verdict};
use crate::app::gate1_tests::Drive;

fn open(input: &PumpStationInput) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_pump_station(input);
    d.app.toggle_pump_curves();
    d.frame();
    (dir, d)
}

fn project(d: &Drive) -> &novo_core::Project {
    d.app.backend.document().unwrap().project()
}

#[test]
fn a_pit_and_a_booster_set_both_have_curves() {
    let input = PumpStationInput::default();
    let (_dir, d) = open(&input);
    let found = stations(project(&d)).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].name.as_str(), found[0].set.pumps),
        ("Pump pit", 2)
    );
    let at = found[0]
        .set
        .working(&found[0].set.pipes[0].1, 1, 1.0, false)
        .unwrap();
    assert!((at.flow_m3h - input.flow_m3h).abs() < 0.01, "{at:?}");
    assert_eq!(overload(&found[0].set, 1.0), None);

    let (_dir, d) = open(&PumpStationInput {
        control: Control::Pressure {
            cut_in_bar: 3.0,
            cut_out_bar: 4.5,
        },
        ..PumpStationInput::default()
    });
    let found = stations(project(&d)).unwrap();
    assert_eq!(found[0].name, "Booster set");
    // The motor of the drawing carries a pump alone at the cut-in pressure; a smaller one does not.
    let set = &found[0].set;
    assert!(set.motor_kw >= set.most_shaft_kw(), "{set:?}");
    assert_eq!(overload(set, 1.0), None);
    let small = novo_examples::pumping::pump_set::PumpSet {
        motor_kw: 0.9 * set.most_shaft_kw(),
        ..set.clone()
    };
    assert!(overload(&small, 1.0).unwrap().contains("cut-in pressure"));
}

#[test]
fn a_lift_says_that_a_drive_does_not_pay() {
    let mut input = PumpStationInput::default();
    input.system.length_m = 5.0;
    input.system.minor_k = 1.0;
    let (_dir, d) = open(&input);
    let set = &stations(project(&d)).unwrap()[0].set;
    let years = (
        set.year_at_full_speed(1, 200.0).unwrap(),
        set.year_on_drives(1, 200.0).unwrap(),
    );
    assert!(verdict(set, &years.0, &years.1).contains("does not save"));
}

/// The points of a data sheet go into the project in one undo step, and the water follows them.
#[test]
fn data_sheet_points_replace_the_planning_curve() {
    let (_dir, mut d) = open(&PumpStationInput::default());
    let before = stations(project(&d)).unwrap()[0].set.h0;
    let mut found = stations(project(&d)).unwrap();
    let station = &mut found[0];
    station.sizes.curve().extend([(0.0, 30.0), (40.0, 20.0)]);
    let (key, toml) = (station.key.clone(), station.sizes.to_toml());
    d.app.keep_pump_curve(key, toml);
    d.frame();
    let mut after = stations(project(&d)).unwrap();
    assert!((after[0].set.h0 - 30.0).abs() < 1e-9);
    assert_eq!(after[0].sizes.curve().len(), 2);
    assert!(matches!(after[0].sizes, Sizes::Pit(_)));
    d.app.backend.document_mut().unwrap().undo().unwrap();
    d.frame();
    let back = stations(project(&d)).unwrap()[0].set.h0;
    assert_eq!(back, before);
}

#[test]
fn a_project_without_pumps_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_project();
    d.app.toggle_pump_curves();
    d.frame();
    let why = stations(project(&d)).err().unwrap();
    assert!(why.contains("no pump station"), "{why}");
}

/// The curve of a real pump goes in with its name, and points typed by hand take the name away.
#[test]
fn a_pump_of_the_library_drives_the_station() {
    let (_dir, mut d) = open(&PumpStationInput::default());
    let mut found = stations(project(&d)).unwrap();
    let station = &mut found[0];
    let pumps = [LibraryPump {
        name: "Acme P-40".into(),
        description: String::new(),
        rated_kw: 3.0,
        points: vec![(0.0, 24.0), (20.0, 22.0), (40.0, 17.0), (60.0, 9.0)],
        source: String::new(),
    }];
    let (flow, head) = (station.set.design_flow_m3h, station.sizes.design_head_m());
    assert_eq!(
        library::suitable(&pumps, flow, head).len(),
        1,
        "{flow} {head}"
    );
    station.sizes.curve().clone_from(&pumps[0].points);
    station.sizes.pump().clone_from(&pumps[0].name);
    let (key, toml) = (station.key.clone(), station.sizes.to_toml());
    d.app.keep_pump_curve(key, toml);
    d.frame();
    let mut after = stations(project(&d)).unwrap();
    assert_eq!(after[0].sizes.pump(), "Acme P-40");
    assert!((after[0].set.h0 - 24.0).abs() < 1.0, "{}", after[0].set.h0);
}
