# Handoff: lessons ALU-315 and ALU-316

Lessons: `assets/lessons/alu-315-*` and `alu-316-*` (chain order in `paths.toml`). Claims tests: `crates/novo-app/src/app/lesson/claims_alu_tests.rs`, `crates/novo-cli/tests/alu_315_script_lesson.rs`, `crates/novo-parts/tests/alu_316_table_lesson.rs`. No norm values are quoted (standards rule), so no lesson rests on a standard we lack.

## App fixes found by the walks
- `learn/mod.rs`: the lesson project `motor-starter` opens the Motor starter example.
- `variants/mod.rs`: a variant definition from the user library gets its starter enrichment.
- `macros/actions.rs`: a macro placed with typed values resolves its calculated parameters after the typed values.

## Walk method
`kopercad-cli lesson qa <id> --number N --out DIR`, then `scripts/qa.sh run`. "Do it for me" blocks are replaced by real input. Fixtures used: machine.csv, prices.csv, plate.dxf, ms.aml, block.stp, the crane-kit add-on (`qa/fixtures/addons/`). The QA file dialog `answer_dialog` takes the first word only: use paths without spaces.

## App quirks seen (not fixed)
- Shift/Ctrl-click near a wire starts a wire.
- At 1366 px the Learn card is clipped or covered when docks and windows stack (Parts, Import table, AML preview, report designer, Add-ons).
- A floating import window closes on Next unless docked.
- A palette exact-title match can rank another command above a lesson.
- Delete on a symbol leaves a device without a drawing; "Delete cable" removes the cable shown.
