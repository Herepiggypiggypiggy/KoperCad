# Evidence for PR #2200 (wires go round devices, no copy of a wire's first leg, plugs are connectors, Earth gives PE)

Code head: aedc6eef9a25d40f8fa2a943531f7124b087ea9a. Pictures: /mnt/project-files/qa/pr2200-aedc6eef/ (not committed).

- Scenarios 21271, 21272 (plug shows the Other half field) and 21275, 21276 (a wire between two coils goes round the third coil between them) at both sizes: 4 runs pass, report.md says "source at git aedc6eef".
- Guard: all four fail on clean main 08d4c285 (the scene dump patch only was applied to the main worktree so it can read the wire bends).
- SCH-225 (Earth gives PE) has no QA scenario: the palette's first hit for "earth" is the PE terminal and the Earth tile cannot be chosen by key or text in the harness. It is covered by the editor tests `an_earth_symbol_wired_to_a_pin_gives_that_net_the_pe_potential` and `an_earth_placed_with_the_tool_and_wired_by_clicks_gives_the_net_pe`, both fail on main.
- WIR F-05 (second wire from one pin onto the first wire's corner) is covered by `a_second_wire_that_only_repeats_the_first_wires_first_leg_is_refused`, fails on main. The old loop-back fixture in editing.rs now goes through a free corner first, since a straight copy is refused.
- Tests: whole workspace `cargo test --workspace --no-fail-fast` passes; clippy -D warnings clean on novo-editor and novo-app.
