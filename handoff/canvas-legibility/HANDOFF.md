# Canvas legibility handoff

Branch claude/project-thread-rseu6a, PR #2531 (cabinet tags + tag colour only).
Changed: crates/novo-canvas/src/cabinet.rs (plan_tags, tag colour), novo-app theme.rs (tag colour).
Resume: `CARGO_TARGET_DIR=... CARGO_INCREMENTAL=0 cargo test -p novo-canvas -p novo-app`; screenshots with `scripts/qa.sh --only 01-start --size 1366x768 --out DIR` (needs xvfb, openbox, mesa-vulkan-drivers, libvulkan1, libxkbcommon-x11-0; apt-get works as root in cloud sessions).
Run a scenario folder: `scripts/qa.sh run DIR --out OUT`. `KOPERCAD_BIN_DIR=.../debug` skips the rebuild.
Traps: disk fills fast (CARGO_INCREMENTAL=0, delete target/debug/incremental, scripts/free-disk.sh). QA cannot see cabinet tag rotation (scene dump has no canvas labels): the guard is the unit tests in cabinet.rs.
Fit experiment: see ROADMAP.md item 1. Head regression run (235 click scenarios, both sizes) vs clean main f33c681c: 16 scenarios fail only with the new fit: 154-emc-net-classes-schematic, 156-emc-cable-card, 1611, 1612b, 16165, 18, 18b, 19, 19b, 1869b, 21033, 21047, 216, 420, 633, 8106.
