# Evidence for PR #2208 (R flips the elbow out of a pin, R turns a coil picked by its tag, one overlap message, page number reason in the form)

Code head: 2d1a32e5e2ad42b26efea98eefecac7e392abd54 (the code is unchanged since a4a3bde4; this head adds scenarios). Pictures: /mnt/project-files/qa/pr2208-2d1a32e5/ (main's pictures in main/), not committed.

- Where the user finds it: W, click a pin, press R before the next click (the wire turns the other way out of the pin). Right-click a page in the Pages panel, Properties, type 1.5 in Number: the reason shows under the field.
- report.md ("source at git 2d1a32e5"): 9 runs pass with check_layout, both sizes: 21281/21282 (R out of a pin), 21291/21292 (page number reason as you type), 21293/21294 (R on a contactor coil picked by clicking its body, the tester's exact steps) and the regression scenarios 1145, 17, 20160.
- Guard: on clean main ad13d132 (scene dump patch only) 21281, 21282, 21291, 21292 fail (baseline-main-ad13d132/report-new-scenarios.md).
- 21293/21294 pass on main too: the tester's coil rotate does not reproduce in the app (R turns the coil to R90, "turned: 1" in the scene). The engine fix for a coil picked as a device (tag search, outline) is covered by `r_turns_a_coil_selected_as_its_device`, which fails on main.
- Regression: the only existing Schematic scenarios that use R in a wire or open Page properties are 1145, 17 and 20160; all pass on head and on main.
- Tests: whole workspace `cargo test --workspace --no-fail-fast` passes; clippy -D warnings clean on novo-editor and novo-app.
