# PLC analog loop wizard (PLC kit T8): handoff

Branch `claude/project-thread-qfi850`. In the app: Ctrl+K "Analog loop wizard" with the PLC kit installed.

- Engine `novo_examples::analog` (`mod.rs` budget, `draw.rs` spec writer); tests `novo-examples --test analog_loops`.
- Generator `generate.plc_analog_loops`; app `run_plc_analog_loops`, `new_plc_analog_loops`; report kept as
  property `plc.analog.report`.
- QA scenarios 28640 and 28640b use their own fixture `qa/fixtures/addons/plc-kit-analog-0.2.0.kcaddon`, so the
  shared plc-kit fixture is not touched. Rebuild it with `scripts/build-plc-kit-addon.sh` after kit data changes.

Not built: RTD and thermocouple loops, more card and transmitter data sheets, PLC program export (excluded).

## Paused 2026-12-23 (session cap)

Draft PR 3315. Next: (1) finish `cargo test --workspace` (stopped part way; no failures up to then, app tests
passed); (2) `scripts/qa-evidence-build.sh 3315`; (3) mark ready and send the head to the reviewer (odd PR
ending 5: Main B, see coordination/review-routing.md).

## 2026-12-24
Second slice on branch claude/analog-rtd-tc-qfi850: RTD (Pt100/Pt1000, 2/3/4-wire) and thermocouple (J/K/N/T) loops, Siemens AI 8xU/I/RTD/TC ST card, plc-kit 0.4.0. No sensor standard is cited (none held).
