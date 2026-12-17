# Example cabinet fit: handoff

Branch `claude/project-thread-p057th`. See PROGRESS.md for the PR number and head.

State: code, guard test, scenario 26103 and the test fallout (lesson golden for emc-net-classes, work-card hole line, place-all test) are done. Workspace tests, clippy and golden outputs are green on the head at the time of writing.

Rule (a planning rule, not a standard): smallest stock enclosure (`sizing::starter_sizes`) whose plate holds device footprints plus gaps, 20 percent for ducts and 20 percent spare (`SizingRequest` defaults), and where Place all places every device. Heat does not stretch the box: when the closed box leaves less than 2 K to a device limit (`MIN_MARGIN_K`), `example::cooling_for` runs the heat sweep (novo-thermal) and stores the best fan pair as the cabinet's vents and fans (crane, 800 x 1200, margin -0.9 K closed, about +8 K with the pair).

Traps
- `size_and_place_where` tries each candidate on a copy of the project; the example's accept check runs the heat engine (and the sweep when the closed box is short), so example builds cost a few seconds more.
- The gallery heat test reads the stored vents and fans through `example::heat_scenario`.
- The starter keeps a deliberate door-room warning (front clearance 250 mm); five tests rely on it.
- Place all around kept ducts can leave a device unplaced on a tight plate; the place_fix test removes the ducts first.
- Resume: `cargo test -p novo-app --lib cabinet_fit -- --nocapture` prints plate, fill and defects of every example.
