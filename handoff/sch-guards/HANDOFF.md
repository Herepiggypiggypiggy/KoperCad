# Schematic guards handoff

Branch claude/project-thread-bxv9w0, one commit on main 15369a3. Code: crates/novo-editor/src/{tool,row,view}.rs (guards), novo-checks house_rules.rs (RedundantWire), novo-app inspector.rs, terminals.rs, macro_actions.rs, novo-canvas viewport.rs.
Tests: novo-editor tests/guards.rs, novo-checks tests/redundant_wires.rs; full novo-app lib tests passed except 5 fixed (placements moved onto the sheet).
Disk: use CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0, a full novo-app test build fills the cloud disk otherwise.
Open: QA evidence (qa/pr<N>-<sha8>) not yet produced; bridging decision (see ROADMAP).
