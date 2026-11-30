# Placement fixes: handoff

Branch `claude/project-thread-wf3gvs`. Tests: `cargo test -p novo-layout -p novo-editor -p novo-canvas` and `cargo test -p novo-app --lib cabinet`.
Key code: `novo-layout/src/rules.rs` (plan_around: zone passes over regions), `novo-layout/src/state.rs` (drop_refusal), `novo-app/src/app/cabinet.rs` (Ask::Drop, SetSite), `cabinet_rails.rs` (new_rail_at, plate_refusal), `novo-editor/src/row.rs` (device_clash) and `tool.rs` (commit_place, Move).
New tests: `novo-app/src/app/cabinet_place_fix_tests.rs`, `novo-editor/tests/editing.rs` (last two tests).
Traps: the Cabinet census (`census/cabinet.ceiling`) only goes down; new messages use Level::Info. Rails and ducts left on the plate after devices are removed split the plate into regions; Place all handles that per zone.
