# Lane 4D-UI handoff
Branch claude/lane4d-ui-<function> per PR, from origin/main. Target dir: export CARGO_TARGET_DIR=/home/user/target-4dui.
State 2026-12-03 15:45 UTC: PR #2364 open (preview_area, head c8fb7a4f), waiting for Main A. Next: inspector.rs inspector, then inspector_body, live_anim paint. QA needs openbox + mesa-vulkan-drivers (apt-get install works as root); qa-gate takes ~35 min per side, use a git worktree for the main baseline with KOPERCAD_BIN_DIR copies of the binaries; tool: cmp_strings.py here.
Baseline: `cargo test -p novo-app --all-targets -- --list | grep -c ': test$'` on clean main before editing.
