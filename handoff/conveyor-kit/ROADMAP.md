# Conveyor and packaging kit: roadmap

Plan: `/mnt/project-files/handoff/kits/conveyor-kit-plan.md` (sections 4, 5, 8). Kit pack: `addons/conveyor-kit/pack`.

1. DONE (this PR): line configurator. Template + wizard `configure-conveyor-line` -> `generate.conveyor_line` -> `novo_examples::lineup::conveyor` (belt sizing `belt.rs`, relay control, start sequence from the discharge end). Kit gate `scripts/gates/conveyor-kit.sh`, fixture `qa/fixtures/addons/conveyor-kit-0.1.0.kcaddon`, CI job.
2. NEXT: example `conveyor-line` as a kit example (the example folder moves out of core only after `belt-pair` exists in core, plan K1/K6), packaging-line example from the configurator, defects.
3. NEXT: parts file with sourced rows (Siemens V20, SIRIUS 3RW30, SEW/NORD, Interroll, Sick/Omron; every row a source and estimate/exact tag).
4. NEXT: simulation (flow engine bindings; waits for the shared plant engine, `novo_examples::pumping` style pure module first), cogs library, safety-function set (e-stop zones, pull cords, guard).
5. NEXT: lessons (Machines track), Dutch strings, catalogue publish.
6. Control choice relay or PLC per line (relay is the default; the PLC variant needs the PLC kit).

## Night of 2026-12-24/25 (done as draft PRs, stack in PROGRESS.md)
- DONE (engines, tests, wizard and Ctrl+K where noted): sorting (scanner, diverters), energy per day, zero-pressure accumulation, merging lanes, line plan report (Ctrl+K "Conveyor line plan"), lifts and turntables, safety zones (Ctrl+K "Conveyor safety zones"), overview state model, packaging cell plan (Ctrl+K "Packaging cell plan"), lesson pack (conveyor-safety-set-coverage), scenarios 27998, 27999, 27983 written, not yet run.
- STILL OPEN: zero-pressure generator (the line's start gate is the belt ahead running, which a zone line must not use; needs its own control page), overview screen (the model has no screen yet), sorting/merge/lift examples as projects, line simulation on novo_examples::plant::flow, sourced parts, Dutch wizard strings (wizards have no _nl fields yet), PLC variant, run of the three new scenarios.
