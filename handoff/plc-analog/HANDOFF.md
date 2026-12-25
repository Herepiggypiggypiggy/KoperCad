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

## Instrumentation night stack (2026-12-24 to 12-25), merge in this order

| # | PR | Branch | What |
| --- | --- | --- | --- |
| 1 | 3602 (ready) | claude/analog-instruments-list-qfi850 | instrument list wizard, data sheets, loop diagrams |
| 2 | 3616 | claude/analog-scaling-qfi850 | scaling and range checks |
| 3 | 3624 | claude/analog-calibration-qfi850 | calibration check and sheets |
| 4 | 3689 | claude/analog-loopsummary-qfi850 | loop supply summary |
| 5 | 3696 | claude/analog-hart-iolink-qfi850 | HART and IO-Link checks |
| 6 | 3731 | claude/analog-barriers-qfi850 | zener barrier loop check |
| 7 | 3740 | claude/analog-injector-qfi850 | loop injector window |
| 8 | 3750 | claude/analog-lessons-qfi850 | three lessons |
| 9 | 3769 | claude/analog-setpoints-qfi850 | alarm and trip setpoint list |
| 10 | 3783 | claude/analog-outputs-qfi850 | valve positioner output check |
| 11 | 3790 | claude/analog-junction-qfi850 | junction box and multipair schedule |
| 12 | 3800 | claude/analog-loopcheck-qfi850 | loop check sheets |
| 13 | 3810 | claude/analog-scenarios-qfi850 | scenarios 28676 to 28678 |
| 14 | 3892 | claude/analog-prefill-qfi850 | setpoint list and loop checks take the project's instrument list |
| 15 | 3911 | claude/analog-lessons2-qfi850 | lessons on setpoints and valve fail positions |
| 16 | 3919 | claude/analog-copy-report-qfi850 | Copy report and Copy CSV on report windows |
| 17 | 3921 | claude/analog-texthint-qfi850 | no empty-page hint on text pages |

Each is based on the one above it; all but the first are drafts. Where each is found: PLC kit wizards (Ctrl+K), lessons
under Learn > PLC analog and fieldbus. Code: `novo-examples/src/analog/`, app glue `novo-app/src/app/addons/content.rs`
(and `injector.rs`), generators in `novo-addons/src/kit_content/generators.rs`.
Traps: rebuild `qa/fixtures/addons/plc-kit-0.4.0.kcaddon` after any kit data change; a wizard table takes 12 columns
at most and a unit 8 characters, or the card silently disappears; text fields are required unless `optional = true`.
Not checked anywhere: HART, IO-Link and barrier figures that are marked estimated; no calibration or Ex standard is held.

2026-12-25 03:15Z: main merged into 3602 (head 87d32701) and up the stack. Package order agreed with the PLC kit thread: 3602, then 3545, then 3560; tell that thread when 3602 is in main.

## Instrument loops (2026-12-25, branch `claude/analog-index-qfi850`, stacked on the bundle PR 3921)
- `novo_examples::analog::InstrumentIndex`, kept in the project property `plc.instruments.index` (JSON).
- Window: Ctrl+K "Instrument loops" (`app/addons/loops.rs`, generator `generate.plc_loops`, scenario 28679).
- The instrument list fills it; a filled setpoint table is kept in it; empty setpoint, junction and
  calibration-range tables read from it.
- Next: loop checks and valve outputs from the index, a junction box editor in the window, table pages
  with a title block, loop checks as Commissioning items (that crate has its own thread).
