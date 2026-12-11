# Lane 5: strip editor and terminal screen for multi-position blocks (issue 2667)
Status 2026-12-10 11:50Z: BLOCKED on lane 1 (model: Terminal.positions, Terminal.block, TerminalBlockDef). Not on main yet, no PR open. No stacked PRs, so lane 5 starts after lane 1 merges.
Code to change: crates/novo-terminals/src/{strip.rs,screen.rs,geometry.rs,grouping.rs}, crates/novo-app/src/app/{terminals.rs,terminal_edit.rs}.
Plan:
1. strip_view: one Row per physical block (Chain: consecutive records in a jumper group sharing a part; Bar/Comb/Stack: one record), positions/levels inside the row, block column.
2. Terminal screen: per level rows, pin names X5:1a, X6:L2.c.
3. Edit: positions, level label/potential, block def pick; reorder/nudge/order-by-potential/by-wire-number keep a block intact (blocks move as one).
4. Rail length and cabinet 3D use physical block width (positions x pitch); check novo-layout/novo-scene3d.
5. Tests: unit per shape, old file loads unchanged, undo/redo, ordering with blocks; QA scenarios 1366x768 and 1920x1080; 3+ verification passes; evidence per CLAUDE.md; PR names where user finds it (Terminals > strip editor).
