# Signal recorder

A time chart of inputs, coils, contacts, lamps, motors and motor current while Live runs
(The owner approved it 2026-12-23).

- Engine: `crates/novo-sim/src/recorder.rs` (rows, trigger, 10 min history, CSV). Fed once per frame
  from `app/live/mod.rs` while the window is open.
- Window: `app/recorder/mod.rs`; the chart is `app/timing_chart.rs`, shared with the fault studies.
- Found in the app: Recorder button on the Live potentials card, the Live view button's flyout on the tool rail, or "Signal recorder" in the command field (`sim.recorder`). No menu row: the Simulate menu is full.
- Tests: `novo-tests/tests/suite/live_recorder.rs` (star-delta lesson project), QA 21137 and 21138,
  fixture from `cargo run -p novo-tests --example recorder_fixture -- qa/fixtures`.
- The star-delta macro writes `delay_s`; `coupling.rs` now reads it when there is no `delay`.
