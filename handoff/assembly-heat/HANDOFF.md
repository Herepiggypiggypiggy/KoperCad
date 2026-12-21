# Assembly heat: handoff (2026-12-07)

Branch claude/project-thread-90oaeo (kopercad). Code: crates/novo-thermal/src/assembly.rs (engine, 14 unit tests), crates/novo-app/src/app/calculations/assembly_heat.rs (tab), hook in calculations/mod.rs (TABS has 7 entries), QA scenario qa/scenarios/614390-assembly-heat-tab.qa, test in app/example/tests/general.rs.

Resume: `cargo test -p novo-thermal --lib assembly`, `cargo test -p novo-app --lib assembly`, `scripts/qa.sh --only assembly-heat`.

Where the user finds it: Check > Calculations > Assembly heat.

Honest status: MODEL / estimate. Exact in tests: conductor and busbar loss hand values, quadratic device loss, surface-factor rise, limits table. Not matched to the standard's annex tables (not reproduced). Assumptions shown in the UI: top-to-mean factor 1.35, shell surface = half the mean rise, breaker stand-in 0.12 V per pole, conductor at 70 C, bar at 80 C, 55 C device air limit when the maker gives none.
Clause numbers in the UI follow the norms thread's check of the copy. Verdict label is "Within limits by calculation (estimate)", never reached until every statement (even heat, free air, sized conductors, >200 A layout) is ticked and every loss figure is maker data (fallbacks and planning figures keep 10.10.4.1 b open).

Traps: the project's `load_factor` is a share of the LOSS, so the current share is its square root (done in the tab). A device without load or loss data is "open", never passing. Lane C owns the verification record; this lane exposes `assembly::Report`, `report_text` and `Verdict`.

## Status 2026-12-08
Merged: #2516, #2521, #2533, #2546. The tab reads the project's wires by default (untick "Wires from the project" for typed totals). Devices take `tested_rise_k` for 10.10.3.6 re-rating. Lane C stores the verdict. Blocked on user input: TR 60890:2014 copy, licensed Table H.1/K.1 rows. QA gate tip: run it detached with setsid and check that a clean-main build really succeeded.

## Round 4: busbar in 3D, collision, DXF (follow-up to #2622)
- novo-scene3d: `Inputs.busbars`, `BUSBAR_TINT`; a busbar is a solid copper box with its bar section (label "Busbar").
- Cabinet plate: a device lying over a busbar is marked as a collision (`mark_devices_on_busbars`).
- novo-interop wiring DXF: explicit `RailKind::Busbar` arm, layer BUSBARS only when the plate has a busbar.
- Scenario 614395. Still open: busbar in the Layout engine's own collision check (only the plate view marks it), TR 60890 route.

## Round 5: busbars are obstacles in the layout engine (2026-12-09)
- novo-layout: `CabinetLayout.busbars: Vec<Busbar>` (bar + keep-out, default `BUSBAR_KEEPOUT_MM` 20, per bar `busbar.keepout_mm`; a planning figure, not an IEC 61439 value), `model::busbars`, `busbar_hits`, `Report.busbar_hits`.
- Place all (`autoplan::plan`) blocks the keep-out (a level bar closes the plate width like a duct); `fit::candidates` adds the keep-out area to the required plate and rejects plates that do not hold the bar whole; `FitReport` has `busbars`, `busbar_area` (counted as occupied), `busbar_hits`, `busbars_outside` (all in `defects()`), so the cabinet gate sees them.
- novo-checks: a device over a bar raises DeviceCollision; Cabinet plate marks it; scene dump `busbars` string.
- Scenarios 614397/614398 (fixture `qa/fixtures/cabinet-busbar.novo`, rewrite with `cargo test -p novo-app write_busbar_fixture -- --ignored`). Tests: `crates/novo-layout/tests/busbar.rs`.
- Overlap: the right-size thread's denser planner must keep using `autoplan::plan`/`plan_in` blocks (busbars in `blocked`) and `holds_devices` bar rules.
