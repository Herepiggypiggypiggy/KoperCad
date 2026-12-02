# Lane 8 handoff

## State (2026-12-02 21:15Z)
- Merged: 2250 (14 unused functions), 2251 (`Dependencies::wire_list_inputs`), 2272 (novo-machine `num`/`tag`),
  2277 (interop `model_pins`/`model_groups`), 2281 (one `novo_util::complex::Complex` for sim, drive, emc),
  2289 (heat `stored_text`, lesson `collect_text`, novo-tests builders).
- Open: 2269 (hoist run shares circuit reader with novo-sim), green, waiting on its reviewer.
- Left on purpose: `contact_limit_property` (xref and checks use different `ContactKind` types), novo-machine loop `new` and
  `step_after_settle`, `direction` repeats in novo-terminals/novo-parts, two unused novo-cfd functions (cfd owner).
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
Done in 2281: checked operator by operator, add/sub/mul/mul-f64/div/neg bit-identical in all three; `polar_deg`/`deg` kept for
emc; `recip` uses drive's direct form (sim never called it). Test counts unchanged (449).
