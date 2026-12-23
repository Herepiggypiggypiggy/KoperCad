# Lessons ALU-303 and ALU-309: handoff

State: ALU-303 (six lessons, `alu303-*`, path `alu-303`) merged as PR 2903. ALU-309 had five lessons from PR 2957; this thread added three:
`alu309-braking-resistor` (Winch scenarios, DC bus), `alu309-bypass-interlock` (Drive with bypass macro, source interlock check, needs `show_problems = true`) and
`alu309-motor-start-sim` (Simulate motor start: direct, star-delta that never reaches speed, soft starter). Claims tests: `crates/novo-machine/tests/alu309_claims.rs`,
`crates/novo-tests/tests/suite/source_interlock.rs` (alu309_*), `crates/novo-app/src/app/sim/tests/alu309_claims_tests.rs`.

Not written: shared DC bus (engine only, no screen), ALU-303 topics that need ISO 13855, ISO 14119 or IEC 61800-5-2 (not held, see handoff/norms).
Walks: qa/scenarios 283091-283093 (1366) and 283191-283193 (1920); ALU-303 walks 283031-283036 and 283131-283136.

Traps: Place macro docks under the lesson card, its Place button is below the fold at 1366 (scroll); the search field has no label to click, use coordinates;
Problems at 1366 is a popup that closes on the next click; a lesson hides the Problems list unless `show_problems = true`; a pane scrolled to Result hides the Starter list.
Generator scripts were throwaway; the lesson.toml files are the source now.
