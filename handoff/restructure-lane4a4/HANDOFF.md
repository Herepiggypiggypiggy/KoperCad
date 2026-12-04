# Handoff: lane 4A-4

PR 1 (#2384, impl split) merged. PR 2 groups Workbench fields into sub-structs with `python3 scripts/restructure/wb_group.py all` (GROUPS and ORDER in the script). On any conflict: reset to fresh main and re-run the script, never hand-merge; reviewers do a delta check of "same script, new base".
Check: `scripts/fmt.sh`, `cargo clippy -p novo-app --all-targets -- -D warnings`, `cargo test -p novo-app`, `scripts/public-items.sh` before/after identical.
New group: add an entry to GROUPS and ORDER, re-run on main, never touch fields the 4B areas in flight (rail, eplan) own.
Remaining ungrouped: parts and pickers, cabinet/rail, eplan and interop imports, jump and navigation, inspector panels, build/bench/commissioning, changes.
QA: bash /mnt/project-files/handoff/restructure-lane4a4/qa-chunk.sh <worktree> <outdir> <k> runs chunk k of 8 (box restarts; mount mkdir can fail, use a local outdir and copy). qa-setup.sh installs openbox and vulkan.
Coordinator: session_015gECXUDnyA5t5UZZCZfdAx.
