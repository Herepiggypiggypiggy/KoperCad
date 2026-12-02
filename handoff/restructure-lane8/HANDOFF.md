# Lane 8 handoff

## State
- Merged: 2250 (14 unused functions), 2251 (`Dependencies::wire_list_inputs`), 2272 (novo-machine `num`/`tag`).
- Open: 2269 (hoist run shares circuit reader with novo-sim), 2277 (interop `model_pins`/`model_groups`).
- Prepared, branch `lane8-complex` (head 0a2ab02), PR opens when a slot frees (max 2 open): one `novo_util::complex::Complex`
  for sim, drive and emc. Test counts equal main (449 across the three crates). Coordinator approved; lane 3 told.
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
Checked operator by operator: add, sub, mul, mul by f64, div and neg are bit-identical in the three types (emc's div goes via
conj, same bits). Only API differed (emc polar/deg use degrees) and recip (sim computed ONE/self, drive direct; sim never calls
it, so drive's form is used). Kept as `polar_deg`/`deg`. Not done: loop `new` and `step_after_settle` in novo-machine (they step
different module types; would need a trait), `direction` repeats in novo-terminals/novo-parts, small copies listed in
GRAPH-FINDINGS section 3 item 6 (`stored_text` x3 heat, `collect_text` x2, `three_pole` x3 novo-tests, `contact_limit_property`).
