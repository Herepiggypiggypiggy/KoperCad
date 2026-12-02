# Lane 8 handoff

## State
- PR 2250 (even): removes 14 unused functions. PR 2251 (odd): `Dependencies::wire_list_inputs` for five reports.
- Verification recipe: remove, then `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  (unused imports show up one crate at a time), fmt, tests of touched crates. In cloud sessions use
  `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` or the disk allowance runs out.

## Kept on purpose (single occurrence but intended API)
write_plate_pdf (docs/PLATE-DRAWING.md), open_controller_import_with (scripts/tests), short_circuit_temperature,
ctrl_alt, motor_pot, is_victim, remove_sidecar, group_l_eff, item_by_attribute. Trait-impl and test-hook names
in the CSV (input_hook, prepare, __repr__, from_iter, div, tag_anchor, ...) are false positives.
novo-cfd `device_film_w` and `open_enthalpy_out_w` are unused too but left for the cfd owner.

## novo-cfd finding
solver.rs (1,900 lines) is the transient time-march reference; solver/steady/ is a deliberate second path
(pseudo-transient steady state, CFD-FAST) that `mod steady;`s from solver.rs. Not a half-finished split.
The 55% shared lines are the same face stencil (assemble_momentum/energy vs momentum_rhs/diffuse_velocity/
advance_temperature). Merging them is a numerics change, not tidy-up. Safe step: split solver.rs by file
(films, openings, temperature) in lane 5e.

## Complex numbers
novo-sim::analog::Complex (108 lines), novo-drive::induction::C (59), novo-emc::busbar::C. novo-drive has no
internal deps, novo-emc does not depend on drive or sim. Only a new shared crate below all three (novo-util,
PR 2234, lane 3) can hold one type. Needs coordinator OK; do after 2234 merges.
