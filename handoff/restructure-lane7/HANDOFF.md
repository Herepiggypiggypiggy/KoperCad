# Lane 7 handoff
State: PR 1 merged (#2217). PR 2 (QA gate: scripts/qa-gate.sh, qa/gates/*.list, guard) open from branch lane7-gate. PR 3 (scripts/golden-outputs.sh, scripts/public-items.sh, crates/novo-tests/examples/golden_dump.rs, qa/gates/golden-outputs.sha256, docs rows G3/G5) is prepared in worktree /home/user/gate (branch lane7-gate, may be gone) and must be redone from main after PR 2 merges if lost: both scripts are small, see the PR.
Resume: read ROADMAP.md, PROGRESS.md; gate evidence on the mount at qa/lane7-gate-main-81ff3620.
Traps: gate wall time is about 41 minutes (software GL, 4 cores); Linux needs xvfb openbox mesa-vulkan-drivers libxkbcommon-x11-0; wasm32 target for add-on scenarios is not needed by the list (none of them use add-ons). Journeys 11 and 12 and 795 red on main: fix the scenarios, then move them from the pending list.
Coordinator: session_015gECXXvdy9U4qirYwji3VR.
