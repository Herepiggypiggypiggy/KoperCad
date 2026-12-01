# Scenario fixes handoff (2026-12-01)
Branch claude/project-thread-3765z1-sweeps, PR #2131 (odd: odd lead + Main B). Earlier PRs #2108 and #2110 merged.
Baseline: clean main f2edb9c0 for round 1. Build: CARGO_TARGET_DIR=/tmp/kc-target; qa needs apt openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0.
Traps: after a PR is READY do not push (a merge of main for a conflict is the exception, post the new head); frames (`wait`) pass faster than wall clock at 1366x768, use wait_s for 3D and heat; stacked triangles: click, then step with the next arrow.
