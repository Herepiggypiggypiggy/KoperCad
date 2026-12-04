# Handoff: lane 4A-4

PR 1 (#2384) and PR 2 (#2397, wave 1) merged. PR 3 (wave 2, ORDER in the script) groups Workbench fields into sub-structs with `python3 scripts/restructure/wb_group.py all` (GROUPS and ORDER in the script). On any conflict: reset to fresh main and re-run the script, never hand-merge; reviewers do a delta check of "same script, new base".
Check: `scripts/fmt.sh`, `cargo clippy -p novo-app --all-targets -- -D warnings`, `cargo test -p novo-app`, `scripts/public-items.sh` before/after identical.
New group: add an entry to GROUPS and ORDER, re-run on main, never touch fields the 4B areas in flight (rail, eplan) own.
Remaining ungrouped: cabinet/rail rects, terminal and location edit, inspector panels, clip, flags, live, assistant, notes, custom device, add-ons (they already are sub-state structs or belong to areas in flight).
QA: bash /mnt/project-files/handoff/restructure-lane4a4/qa-chunk.sh <worktree> <outdir> <k> runs chunk k of 8 (box restarts; mount mkdir can fail, use a local outdir and copy). qa-setup.sh installs openbox and vulkan.
Coordinator: session_015gECXUDnyA5t5UZZCZfdAx.
