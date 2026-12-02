# Lane 5d roadmap: split novo-cli (restructure, no behaviour change)

Owner thread: "Restructure lane 5d". Plan: handoff/codebase-map/RESTRUCTURE-PLAN.md lane 5d.

1. PR 1: `lib.rs` (2,554 lines) into `lib.rs` (run, dispatch, exit codes), `cli.rs` (clap definitions) and `commands/` (one file per subcommand, `commands/export/` for the export family). DONE, see PROGRESS.
2. PR 2: `qa.rs` (2,900 lines) into `qa/{mod,runner,steps,report}.rs` plus scenario parsing and cheap checks, tests to `qa/tests.rs`.
3. Later, only if wanted: move addons.rs, audit.rs, eplan.rs, macros.rs, parts.rs, testuser.rs under `commands/` (they are already one file per subcommand; left in place to keep PR 1 small).

Rules: first PR line "Restructure, no behaviour change."; gates G1 G2 G3 G5 (and a qa.sh smoke for PR 2); no stacking; merge main right before READY; no logs in the repo.
