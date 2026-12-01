# Handoff: fix controller import and PLC export bugs

Branch `claude/project-thread-j5ftny`, PR #2085 (odd: odd lead, Main B), code head 7abdb368, evidence qa/pr2085-7abdb368 (head after evidence commit 5793931).
Open: waiting for review. 639 was an app bug (clipped report, fixed) plus stale wording; 1581 failed on main only for the missing add-on target.
Resume: `scripts/qa.sh --only 1580 --size 1366x768` (needs apt: openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0 in a cloud box).
Tests: `cargo test -p novo-controller -p novo-plc -p novo-parts`, `cargo test -p novo-cli --test cli export_plc`.
