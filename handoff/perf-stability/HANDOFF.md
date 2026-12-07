# T15 Performance and stability: handoff (2026-12-07)
Branch claude/project-thread-r1bxec, one PR "Speed budgets in CI, soak test, dirty-flag audit". Head SHA in PROGRESS.md.
Changed: crates/novo-tests/examples/scale_bench.rs (budgets: edit/undo 50, autosave 250, "3d scenes" 2500 placed before "3d scene": first prefix match wins), crates/novo-tests/tests/soak.rs, crates/novo-core/tests/dirty_flag.rs (tests only, no API change), .github/workflows/perf.yml, docs/PERFORMANCE.md.
Resume: `scripts/scale-bench.sh --size large --budget`; `cargo test -p novo-tests --test soak`; long: see docs/PERFORMANCE.md.
Traps: compare project JSON without next_id after undo. Release build of novo-tests takes ~20 min cold.
Not done: moving PDF-all-pages and all-cabinet 3D build to workers; GUI soak.
