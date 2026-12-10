# Safety validation plans and simulated pre-tests (research gap G8)

Source: `handoff/research/safety-design-methods.md` (project mount), section 4 G8.

## What it is

For each safety function (Check > Safety functions) KoperCAD lists the tests a person runs on the
built machine, with steps and the expected result, and keeps a record per test: result (open, passed,
failed, not applicable), by, date, measured value, note. The records are stored in the project under
`safety.validation` (JSON, one undo step "Safety validation") and travel with it.

The plan is generated from the function and the drawing (`novo_checks::validation::plan`):

| Test | Meaning |
| --- | --- |
| Trigger | Operate the bound sensor devices on a running machine; the safe state follows (stop category from the function). |
| Reset | Only for stop functions: releasing the trigger starts nothing, reset alone starts nothing, a deliberate start does. |
| Response time | Measured on the machine (no simulation). The measured field holds the number. |
| Sensor contact stuck closed | One test per switched pole of each bound sensor. |
| Conductor open at a sensor | De-energise to trip: the function must trip. |
| Sensor line shorted to the control supply | A potential starting with `+` or containing `24`. |
| Logic and actuator: output contacts welded, coil stays on | One pair per bound device (Cogs safety relay models run as drawn). |
| Control supply lost | The function must trip. |

A fault test "must hold" when the block's category is 3 or 4 with a second channel (single fault
tolerance claimed); otherwise one fault may lose the function and the test says to record what happens
and how the fault is found (proof test, inspection).

## Pre-test (simulation with fault injection)

`pre_test` plays the test on the drawing with `novo_sim::walkthrough`: the start buttons are pressed (the
hand devices open at rest and not part of the function, or the list typed in "Start with"), the machine
must run (else the pre-test says it cannot show a stop), the defect is injected, the trigger is
operated and every motor must be stopped. Outcomes: holds, lost but the category allows it, **lost
although the category claims tolerance (a design problem, red)**, not simulated (response time, no
start button, no motor).

**A pre-test is not a validation.** Real device times, wiring errors on site, failure rates and
diagnostic coverage are not in it. The section and the printed record say so.

## Staleness

Each recorded outcome stores a fingerprint of the safety function. Editing the function afterwards
turns the record "Outdated, test again" and it no longer counts as passed.

## Where the user finds it

Check > Safety functions (command `check.safety`), under the selected function: the collapsible
"Validation plan · n of m passed". "Run pre-tests" simulates, "Copy record as text" gives Markdown for
the technical file.

## Limits and next steps

- Records are keyed by the function name; renaming a function leaves its records under the old name.
- Pre-test safe state is "every motor stopped"; drives with STO or brakes (hoist, winch) and the PLC
  path are not judged yet.
- Stop category 1: the pre-test waits the function's stop delay (plus 1 s) before asking for the safe state, so a drawn
  off-delay is not judged as a stop that did not happen; the printed plan states the delay. It does not measure the
  delay or check that the drive stopped first (that needs the drive model).
- The validation record is a PDF of its own (below), not yet part of the handover pack (G9).

## Validation record (PDF)

Check > Safety functions > Validation plan > "Export validation record (PDF)" writes
`<project> validation.pdf` next to the project file: one page per safety function with the tests, steps,
expected result, the simulated pre-test of the last run (only while the function is unchanged since),
what was recorded (status, by, date, measured, note), the honest pre-test note and sign-off lines.
Code: `novo_reports::validation`, input built in `app/safety/validation_ui.rs`.
