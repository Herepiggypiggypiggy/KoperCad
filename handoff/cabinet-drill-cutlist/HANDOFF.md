# Handoff: cabinet drill and cut-list backlog

Branch claude/project-thread-4cthg8 restarted from main after #2067 merged (rail marks). PR B (CLI .dxf output) is on this branch; see PROGRESS.md for its number.

Resume: `export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_TARGET_DIR=/home/user/tgt`; `cargo test -p novo-layout`; `cargo test -p novo-app --lib cabinet_rules`; scenario `scripts/qa.sh --only 2186`.
QA needs `apt-get update && apt-get install -y xvfb openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0`.

Decisions and traps:
- Rail marks are by position (top, then left, then model id): same as assembly, kitting, drill plan. Duct names in the cut list stay the wire production report's names (a test ties them); do not change them without the wire report.
- Plate drawing text placement: rail marks go first (left of the rail, else above, else below), then device tags try above, below and two more rows each way, else the row that lies on the fewest texts.
- The project mount is at its file cap: evidence is committed in the PR under qa/pr<N>-<sha8>/ (reports and pictures only).
- Do not build in the repo: use the shared CARGO_TARGET_DIR.
