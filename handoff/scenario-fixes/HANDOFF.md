# Scenario fixes handoff (2026-12-01)
Branch claude/project-thread-3765z1, PR #2108 (even: even lead + Main A). Code sha ad0ec313, evidence in qa/pr2108-ad0ec313/.
Baseline: clean main f2edb9c0. Build: CARGO_TARGET_DIR=/tmp/kc-target; qa needs apt openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0.
Open: nothing; #2110 awaits review. Do not push to #2108 (READY).
Traps: after the PR is READY do not push; follow-ups go in a new PR from main.
