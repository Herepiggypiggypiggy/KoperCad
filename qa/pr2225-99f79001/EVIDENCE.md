# Evidence for PR #2225 (R turns a part picked at its pin instead of flipping a stray wire)

Code head: 99f79001ab9ba0031a3ea6dd7a1681a9309f4ff5. Pictures: /mnt/project-files/qa/pr2225-99f79001/ (head, and main/ for the failing run), not committed.

- Where the user finds it: Schematic, click a part right at one of its pins, press R or X. The part turns.
- Cause: a click on a pin starts a wire (by design). On a small part that click is also the pick, and R then flipped the wire's elbow, so the coil stayed at R0.
- report.md ("source at git 99f79001"): 21595 (1366x768) and 21596 (1920x1080) pass with check_layout. report-601-head.md: the hostile-keys scenario 601 (R and X in odd states) passes on head.
- Guard: 21596 fails on clean main 3bcc405e (baseline-main-3bcc405e/report-new-scenarios.md). 21595 passes on main as well: at 1366x768 the pixel that picks the pin does not start a wire there, so it is a regression twin, not a guard. 601 passes on main too (baseline-main-3bcc405e/report-601.md).
- Engine test `r_turns_a_selected_coil_when_the_pick_landed_on_its_pin_and_started_a_wire` (novo-editor, tests/editing.rs); the whole novo-editor suite passes, clippy -D warnings clean on novo-editor and novo-app.
- Not changed: W then a pin then R still flips the elbow (that wire is not "picked", and no selection is turned unless the click started it from nothing in hand).
