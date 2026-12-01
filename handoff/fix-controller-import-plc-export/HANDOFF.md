# Handoff: fix controller import and PLC export bugs

Branch `claude/project-thread-j5ftny` in kopercad, from main f5d6be0..a028cd7. PR: see PROGRESS.md.
Open: verdicts for scenarios 639 (parts import report text) and 1581 (live radio hoist) on clean main.
Resume: `scripts/qa.sh --only 1580 --size 1366x768` (needs apt: openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0 in a cloud box).
Tests: `cargo test -p novo-controller -p novo-plc -p novo-parts`, `cargo test -p novo-cli --test cli export_plc`.
