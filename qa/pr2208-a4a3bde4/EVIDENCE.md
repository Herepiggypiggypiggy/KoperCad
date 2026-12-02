# Evidence for PR #2208 (R flips the elbow out of a pin, R turns a coil picked by its tag, one overlap message, page number reason in the form)

Code head: a4a3bde4d375c0d6df1cff4890a85b276e04c07b. Pictures: /mnt/project-files/qa/pr2208-a4a3bde4/ (main's pictures in main/), not committed.

- Where the user finds it: draw a wire (W), click a pin, press R before the next click: the wire now turns the other way out of the pin. Page properties (right-click a page) shows the dot reason under Number as you type.
- Scenarios 21281 and 21282 (R out of a pin) at both sizes: report.md ("source at git a4a3bde4"), pass with check_layout.
- Guard: both fail on clean main ad13d132 (baseline-main-ad13d132/report-new-scenarios-fail.md). The scene dump patch is already on main.
- Regression: the only existing Schematic scenarios that use R in a wire or open Page properties are 1145, 17 and 20160; they pass on this head (in report.md) and on main (baseline-main-ad13d132/report-regression.md). No other scenario uses R mid-wire.
- R turning a coil picked by its tag (device selection) and the Lines hint without the doubled reason are covered by engine tests that fail on main (editing.rs `r_turns_a_coil_selected_as_its_device`, `r_flips_the_elbow_in_corners...`). A scenario for the coil case also passes on main (the app selects the symbol), so none is added; the tester's exact coil case is not reproduced in the app and is asked back.
- Tests: whole workspace `cargo test --workspace --no-fail-fast` passes; clippy -D warnings clean on novo-editor and novo-app.
