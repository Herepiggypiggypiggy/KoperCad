# Example cabinet fit: handoff

Branch `claude/project-thread-p057th`. See PROGRESS.md for the PR number and head.

State: code, guard test, scenario 26103 and the test fallout (lesson golden for emc-net-classes, work-card hole line, place-all test) are done. Workspace tests, clippy and golden outputs are green on the head at the time of writing.

Rule (a planning rule, not a standard): smallest stock enclosure (`sizing::starter_sizes`) whose plate holds device footprints plus gaps, 20 percent for ducts and 20 percent spare (`SizingRequest` defaults), where Place all places every device even with 5 percent less plate (`REPLAN_SLACK`), and where the heat engine leaves no device over its limit. Heat can pick a larger box: the crane (241 W) is 600 x 1800 x 400 until it gets real cooling.

Traps
- `size_and_place_where` tries each candidate on a copy of the project and runs the heat engine, so example builds cost a few seconds more.
- The starter keeps a deliberate door-room warning (front clearance 250 mm); five tests rely on it.
- Place all around kept ducts can leave a device unplaced on a tight plate; the place_fix test removes the ducts first.
- Resume: `cargo test -p novo-app --lib cabinet_fit -- --nocapture` prints plate, fill and defects of every example.
