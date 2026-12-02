2026-12-02 13:37 UTC thread started; read plan, map, CLAUDE.md. No open PR touches crates/novo-cli.
2026-12-02 13:50 UTC baseline: built kopercad-cli from main 8465815, golden script (203 runs: help of every subcommand, info/check/query/export/revisions/import/calc/manual on the Motor starter example and a cabinet fixture) hashes stable across two runs. Files in golden/.
2026-12-02 14:10 UTC PR 1 code done: lib.rs 2,554 -> 281 lines; cli.rs 508; commands/ 14 files. fmt, clippy -D warnings, 102 novo-cli tests (same as before), pub items identical, golden hash identical (d27da7c6...).
