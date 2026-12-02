# Evidence for PR #2208 (R flips the elbow out of a pin, R turns a coil picked by its tag, one overlap message, page number reason in the form)

Code head: 38767d161de0fc9e6d21d0f752b1cd22b6f976b4 (this head wraps the page-number reason line inside the docked pane in the Page properties caller only, through a new `note_row_wrapped`; the shared `note_row` used by PLC, terminal edit and Issues rows is untouched. The page-number scenarios are renumbered to 21591/21592, which were colliding with the macros scenario). Pictures: /mnt/project-files/qa/pr2208-38767d16/, not committed.

- Where the user finds it: W, click a pin, press R before the next click (the wire turns the other way out of the pin). Right-click a page in the Pages panel, Properties, type 1.5 in Number: the reason shows under the field.
- report.md ("source at git 38767d16"): 9 runs pass with check_layout, both sizes: 21281/21282 (R out of a pin), 21591/21592 (page number reason as you type), 21293/21294 (R on a contactor coil picked by clicking its body, the tester's exact steps) and the regression scenarios 1145, 17, 20160.
- Guard: 21591 and 21592 fail on clean main 98761a7a (baseline-main-98761a7a/report-new-scenarios.md). 21281 and 21282 fail on main ad13d132 with the scene dump patch only (baseline-main-ad13d132/report-21281-21282.md; the code they test is unchanged since).
- 21293/21294 pass on main too: the tester's coil rotate does not reproduce in the app (R turns the coil to R90, "turned: 1" in the scene). The engine fix for a coil picked as a device (tag search, outline) is covered by `r_turns_a_coil_selected_as_its_device`, which fails on main.
- Regression: the only existing Schematic scenarios that use R in a wire or open Page properties are 1145, 17 and 20160; all pass on head and on main.
- Tests: whole workspace `cargo test --workspace --no-fail-fast` passes; clippy -D warnings clean on novo-editor and novo-app.
