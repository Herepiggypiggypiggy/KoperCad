//! The Station tests window on generated pump stations.

use novo_examples::lineup::PumpStationInput;

use super::Outcome;
use crate::app::gate1_tests::Drive;

fn open(input: &PumpStationInput) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_pump_station(input);
    d.app.toggle_station_tests();
    d.frame();
    (dir, d)
}

fn finish(d: &mut Drive) {
    let state = &mut d.app.wb.sim_windows.station_tests;
    state.start(d.app.backend.document().unwrap().project());
    let start = std::time::Instant::now();
    while state.running.is_some() {
        assert!(start.elapsed().as_secs() < 300, "the tests do not end");
        std::thread::sleep(std::time::Duration::from_millis(20));
        state.collect();
    }
}

#[test]
fn the_tests_run_beside_the_window_and_go_in_a_workbook() {
    let (_dir, mut d) = open(&PumpStationInput::default());
    finish(&mut d);
    d.frame();
    let bench = &d.app.wb.sim_windows.station_tests.benches[0];
    assert_eq!(bench.name, "Pump pit");
    let bad: Vec<_> = bench
        .tests
        .iter()
        .filter(|t| t.1 != Some(Outcome::Pass))
        .map(|t| (&t.0.name, &t.1))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
    let sheets = novo_examples::pumping::site_test::sheets(
        d.app.backend.document().unwrap().project(),
        &bench.station,
        &bench.tests,
    );
    let refs: Vec<&novo_reports::ReportOutput> = sheets.iter().collect();
    assert!(!novo_reports::xlsx_bytes(&refs).unwrap().is_empty());
}

/// A result holds for the drawing it was tried on.
#[test]
fn a_change_of_the_drawing_takes_the_results_away() {
    let (_dir, mut d) = open(&PumpStationInput::default());
    let state = &mut d.app.wb.sim_windows.station_tests;
    state.benches[0].tests[0].1 = Some(Outcome::Pass);
    assert_eq!(state.benches[0].score(), (1, 1));
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Rename", |tx| tx.set_info(|i| i.name = "Pit two".into()))
        .unwrap();
    d.frame();
    assert_eq!(
        d.app.wb.sim_windows.station_tests.benches[0].score(),
        (0, 0)
    );
}
