# Canvas legibility handoff

Branch claude/project-thread-rseu6a, one PR (see PROGRESS.md for the head SHA).
Changed: crates/novo-canvas/src/cabinet.rs (plan_tags, tag colour), widget.rs (fit constants and tests), novo-app theme.rs (tag colour), first_view_tests.rs and reopen_fit_tests.rs (new rule: drawing large and whole in view).
Resume: `CARGO_TARGET_DIR=... cargo test -p novo-canvas -p novo-app`; screenshots with `scripts/qa.sh --only 01-start --size 1366x768 --out DIR` (needs xvfb, openbox, mesa-vulkan-drivers, libvulkan1, libxkbcommon-x11-0; apt-get works as root in cloud sessions).
Traps: disk fills fast (use CARGO_INCREMENTAL=0, delete target/debug/incremental). Fit rule is tested in widget.rs (a_tall_narrow_column... uses 240 mm now).
