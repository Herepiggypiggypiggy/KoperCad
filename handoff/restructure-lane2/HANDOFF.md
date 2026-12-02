# Handoff: restructure lane 2

Branch: claude/project-thread-qyezn2 (2.4 first). Coordinator session: see coordination/threads.md.
Method: baseline test count with `cargo test -p X --all-targets -- --list | grep -c ': test$'` before and after; `cargo tree` before and after; one shared CARGO_TARGET_DIR; full cfd tests take over 30 minutes, run only on the changed crates.
2.4: moved `novo-cfd/src/result.rs` and `rad/paths.rs` into `novo-thermal/src/cfd_result.rs`; novo-cfd re-exports them at the old paths; heatview depends on novo-thermal. Counts 542 before and after for heatview+cfd+thermal.
Trap: `scripts/check-windows-imports.sh` needs a built Windows dir or zip, not applicable to source-only moves.
