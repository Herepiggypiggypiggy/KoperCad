# Wiring and terminal fixes: handoff

Branch `claude/project-thread-ulefov` (kopercad). One PR from main with every fix in ROADMAP.md.

Where things live:
- `crates/novo-editor/src/lines.rs`, `edit.rs`: free wire via `connect_on`; `refuse_mixed_potentials` after a wire.
- `crates/novo-editor/src/feed_name.rs`: provisional feeds are all taken out of the picture while each looks at its net.
- `crates/novo-editor/src/tool.rs`: `accept_all_proposals`, `begin_implicit_wire` (Esc returns to Select).
- `crates/novo-editor/src/potential.rs`: `renumber_feeds`, `mark_earthed` after a potential change.
- `crates/novo-terminals`: `require_neighbours` (strip.rs), `reset_pe_override` (earth.rs), `kind_for_terminal_name`
  (naming.rs), `has_room` and `wire_description` (place.rs, strings.rs); accept_suggestions skips wires with no room.
- `crates/novo-app`: wire_panel.rs colour codes, workbench.rs F2 on a wire, potentials.rs feed numbering,
  macro_actions.rs numbers macro wires, terminals.rs Accept all, terminal_edit.rs names in rename and Declined.

Tests: `crates/novo-editor/tests/wiring_fixes.rs`, `crates/novo-terminals/tests/wiring_fixes.rs`,
`crates/novo-app/src/app/wiring_fix_tests.rs`. novo-editor now depends on novo-terminals (was dev only).
Use `CARGO_TARGET_DIR` shared; test only changed crates while iterating.
