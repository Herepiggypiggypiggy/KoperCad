# Evidence for PR #2225 (R turns a part picked at its pin instead of flipping a stray wire)

Code head: 663902c317d2cf4a1a01b92d802f0fd7f1bdb8dd (main 6f828e9e merged in; scenario numbers are unique after #2217). Pictures: /mnt/project-files/qa/pr2225-663902c3/ (head, and main/ for the failing run), not committed.

- Where the user finds it: Schematic, click a part right at one of its pins, press R or X. The part turns.
- Cause: a click on a pin starts a wire (by design). On a small part that click is also the pick, and R then flipped the wire's elbow, so the coil stayed at R0.
- report.md ("source at git 663902c3"): 21595 (1366x768), 21596 (1920x1080) and the hostile-keys scenario 601 (R and X in odd states) pass with check_layout.
- Guard: 21596 fails on clean main 3bcc405e (baseline-main-3bcc405e/report-new-scenarios.md). 21595 passes on main as well: at 1366x768 the pixel that picks the pin does not start a wire there, so it is a regression twin, not a guard. 601 passes on main too (baseline-main-3bcc405e/report-601.md).
- Engine test `r_turns_a_selected_coil_when_the_pick_landed_on_its_pin_and_started_a_wire` (novo-editor, tests/editing.rs); the whole novo-editor suite passes, clippy -D warnings clean on novo-editor and novo-app.
- Narrowed after review: the "picked" reading applies only while the pointer is still on the selected part that holds the start pin. With the pointer out on the sheet R flips the elbow as before. Opposite test `r_still_flips_the_elbow_when_the_pointer_has_left_the_part_after_a_pin_click` (part not turned, wire live, elbow flipped). W then a pin then R is unchanged.
