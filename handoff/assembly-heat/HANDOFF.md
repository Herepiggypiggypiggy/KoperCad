# Assembly heat: handoff (2026-12-07)

Branch claude/project-thread-90oaeo (kopercad). Code: crates/novo-thermal/src/assembly.rs (engine, 14 unit tests), crates/novo-app/src/app/calculations/assembly_heat.rs (tab), hook in calculations/mod.rs (TABS has 7 entries), QA scenario qa/scenarios/614390-assembly-heat-tab.qa, test in app/example/tests/general.rs.

Resume: `cargo test -p novo-thermal --lib assembly`, `cargo test -p novo-app --lib assembly`, `scripts/qa.sh --only assembly-heat`.

Where the user finds it: Check > Calculations > Assembly heat.

Honest status: MODEL / estimate. Exact in tests: conductor and busbar loss hand values, quadratic device loss, surface-factor rise, limits table. Not matched to the standard's annex tables (not reproduced). Assumptions shown in the UI: top-to-mean factor 1.35, shell surface = half the mean rise, breaker stand-in 0.12 V per pole, conductor at 70 C, bar at 80 C, 55 C device air limit when the maker gives none.
Clause numbers in the UI follow the norms thread's check of the copy. Verdict label is "Within limits by calculation (estimate)", never reached until every statement (even heat, free air, sized conductors, >200 A layout) is ticked and every loss figure is maker data (fallbacks and planning figures keep 10.10.4.1 b open).

Traps: the project's `load_factor` is a share of the LOSS, so the current share is its square root (done in the tab). A device without load or loss data is "open", never passing. Lane C owns the verification record; this lane exposes `assembly::Report`, `report_text` and `Verdict`.
