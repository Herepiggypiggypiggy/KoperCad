2026-12-09 14:50 UTC Engine, reader, check, Calculations Starting table and tests written; novo-checks tests and clippy pass.
2026-12-10 01:50 UTC PR 2 per-branch dip: engine, issue text, UI rows, fixture, scenarios, tests written.
2026-12-10 06:30 UTC PR 3 star-delta spike plus start time and rotor heat: engine `calc/start_time.rs`, reader keys, table columns, inspector rows, fixture, scenarios 260034/35, tests written.
2026-12-10 10:30 UTC PR 4 starter macros and interlock: Drive with bypass and Autotransformer starter macros, source_interlock check (ProblemKind::SourceInterlock), fixture source-interlock.kopercad, QA 260040/41, tests written.
2026-12-10 11:30 UTC PR 5 (after 2727): `iec/transformers/autotransformer_3ph` symbol, Autotransformer starter macro uses it, `source_interlock` follows transformer windings (1x to 2x pins).
2026-12-10 12:30 UTC PR 6 simulation tie-in: Calculations > Motor starters > Simulate opens Simulate motor start seeded from the drawing (`sim/start_link.rs`), result lists Calculations estimate beside the simulation and flags a difference over a third; tests `sim/tests/start_link.rs`, QA 260050/260051.
