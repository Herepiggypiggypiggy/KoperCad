# Bottom tool bar: handoff
Branch claude/project-thread-8c58du. The old floating dock became the left rail in V3a (#1683, docs/design/visual-redesign.md 3.2). The bar reuses `rail::entry_button` with `Look { row: true }`, so rows, tooltips, anchors and flyouts are shared. `Settings::tools_left` false (default) = bar; true = rail. Test harness `Drive::new` sets tools_left true so older rail tests stand; bar tests are in `rail/tests/bottom_bar.rs`.
Evidence: qa/pr<N>-<sha8>/ on the mount. Scenario 21500 guards it (fails on main: no "Tools left" button).
Trap: scenarios that click left-rail coordinates need `tools_left`; none found failing in the sample run.
