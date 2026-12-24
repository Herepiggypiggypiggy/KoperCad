# Conveyor and packaging kit: roadmap

Plan: `/mnt/project-files/handoff/kits/conveyor-kit-plan.md` (sections 4, 5, 8). Kit pack: `addons/conveyor-kit/pack`.

1. DONE (this PR): line configurator. Template + wizard `configure-conveyor-line` -> `generate.conveyor_line` -> `novo_examples::lineup::conveyor` (belt sizing `belt.rs`, relay control, start sequence from the discharge end). Kit gate `scripts/gates/conveyor-kit.sh`, fixture `qa/fixtures/addons/conveyor-kit-0.1.0.kcaddon`, CI job.
2. NEXT: example `conveyor-line` as a kit example (the example folder moves out of core only after `belt-pair` exists in core, plan K1/K6), packaging-line example from the configurator, defects.
3. NEXT: parts file with sourced rows (Siemens V20, SIRIUS 3RW30, SEW/NORD, Interroll, Sick/Omron; every row a source and estimate/exact tag).
4. NEXT: simulation (flow engine bindings; waits for the shared plant engine, `novo_examples::pumping` style pure module first), cogs library, safety-function set (e-stop zones, pull cords, guard).
5. NEXT: lessons (Machines track), Dutch strings, catalogue publish.
6. Control choice relay or PLC per line (relay is the default; the PLC variant needs the PLC kit).
