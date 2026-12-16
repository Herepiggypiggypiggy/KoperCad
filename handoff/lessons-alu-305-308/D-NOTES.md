# Group D notes (ALU-308: earthing, RCD and drives, redundant 24 V and UPS, generator)

Lessons (all `status = "draft"`, track `machines`, orders 400-430, base `@example:pump-station`, Dutch twins complete):

| Lesson | Works today | GAP (what must exist to flip to ready) |
| --- | --- | --- |
| alu-308-earthing-systems | select -Q0, open Electrical inputs and read the Earthing system field, predicts on TN/TT/IT, first-fault current from leakage capacitance | lane D rules: IT insulation monitor on the network, IT second fault (0.8 x U0 over twice the loop), first-fault current from leakage, no grounded EMC filter on IT, TT RCD per group; a project-property `expect` (FieldCheck reads device properties only); a solve op that picks a drop-down |
| alu-308-rcd-and-drives | select -U1 and -U2, predicts (type B, 9 mA budget, sum of leakage, B never behind A, nuisance trips) | RCD type key on rcd_2p/rcd_4p parts, drive leakage key (mA), rule "six-pulse three-phase drive behind a non-B RCD", rule "summed leakage above 0.3 x IDn", findings with a location |
| alu-308-redundant-24v-ups | select -G1, place a second PSU (`psu`) and the redundancy module (`red24`), predicts (parallel is not redundancy, N+1, 120 % output breaker, UPS two roles) | wire solve for the module (manual today); N+1 count check, supply OK signal check, output breaker at 120 % check; a fault kind that fails a supply in the live view; a UPS model with its limited fault current |
| alu-308-generator-supply | open Electrical inputs and Calculations, predicts (decrement, instantaneous pickup never reached, harmonics, two sources never together) | generator supply kind with X"d and decrement; decrement-aware trip check; genset source impedance in a harmonics study; ATS macro and changeover interlock rule. The research did not find readable ATS logic (research section 12), so that step teaches the principle only and says so |

Honesty: no lesson claims a control the app lacks. Each lesson's last step says what KoperCAD does not check yet.

Quoted numbers, backed by `crates/novo-app/src/app/lesson/claims_alu308d_tests.rs` (module `claims_alu308d_tests` must be added to `lesson/mod.rs` by the lane lead):
IT first-fault 0.07 / 0.36 / 2.17 A (1, 5, 30 uF, 230 V, 50 Hz, formula only, estimate), 0.3 x 30 mA = 9 mA, 5+5 = 10 mA, 60 A / 20 A -> N+1 = 4, 120 % of 20 A = 24 A, generator 3 x held against 10 x pickup. App strings: Earthing system, not stated, Plant, Control circuit insulation fault method, b) unearthed, insulation monitor.

Lines for the lane lead:
- claims.toml (`[claims]`): the per-lesson test names are
  alu-308-earthing-systems = ["crates/novo-app/src/app/lesson/claims_alu308d_tests.rs::the_earthing_lesson_quotes_the_it_first_fault_currents", ".../the_earthing_lesson_names_the_dialog_the_program_shows"]
  alu-308-rcd-and-drives = [".../the_rcd_lesson_quotes_the_leakage_budget"]
  alu-308-redundant-24v-ups = [".../the_redundancy_lesson_quotes_the_sizing", ".../the_redundancy_lesson_places_symbols_that_exist"]
  alu-308-generator-supply = [".../the_generator_lesson_quotes_a_short_circuit_that_stays_below_the_pickup"]
- programmes.toml ALU-308: add `path = "power-quality"` (shared with groups C) listing, in my part, earthing-systems, rcd-and-drives, redundant-24v-ups, generator-supply. Drafts stay out of a path until shown (paths.toml header).
- QA walk numbers 4340 to 4343 (one per lesson), not generated yet (see PROGRESS).

Open items: replay of the place steps in alu-308-redundant-24v-ups (coordinates 168,116 and 160,156 on page 1 are free space by reading drawing.toml, not by seeing the sheet; check at walk time and W31 ring spots); `lesson lint --warnings` and `lesson quality --strict` results below.

## Gate results (2026-12-15, kopercad-cli debug build)
- `lesson lint --warnings`: no findings for the four lessons (no unknown command or anchor, so every GAP is a step the app can already run as reading/predict).
- `lesson quality <id> --strict`: 0 findings for all four. `lesson drift`: clean for all four.
- `lesson scorecard`: grades 55 / 66 / 66 / 55 (earthing, generator, rcd, redundant). Columns `finished` (n/a for reading lessons, W23) and `claims` (until claims.toml lines are merged) are `missing`; `current` is missing because the status is draft. `teaching`/`checks` partial on earthing and redundant: their manual steps (drop-down, wire drags) have no tick.
- QA scenarios generated: 4340 (earthing), 4341 (rcd), 4342 (redundant), 4343 (generator). NOT run: no app build / display here. Real-input walks at 1366 and 1920 and `every_shipped_lesson_replays_*` are still to do, especially the two place steps in 4342 (ring spots 168,116 and 160,156 on page 1 are chosen from drawing.toml, not seen).
- Claims test file written but not compiled (app test build not run): add `mod claims_alu308d_tests;` to `crates/novo-app/src/app/lesson/mod.rs` and run `cargo test -p novo-app claims_alu308d`.
- Not touched: programmes.toml, paths.toml, baseline.txt, quality-baseline.txt, claims.toml, registry.json, tracks.toml, ui.toml.
