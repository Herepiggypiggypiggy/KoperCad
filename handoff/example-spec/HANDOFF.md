# Handoff: example spec and builder (P1)

Branch `claude/project-thread-hkzz10`. Design: `docs/examples/PIPELINE.md` (PR 2582).

Where things are
- Spec format and checks: `crates/novo-examples/src/spec.rs`, `spec_validate.rs`; tests `crates/novo-examples/tests/spec.rs`.
- Builder: `crates/novo-examples/src/build.rs`, on `gallery::kit`, `gallery::blocks` and `gallery::{prepare_cabinet, plan_cabinet}` (P2 moved the Kit down in PR 2585).
- Door spec: `examples/roller-door/*.toml`, embedded by `novo_examples::spec::embedded::door()`.
- CLI: `crates/novo-cli/src/commands/example.rs`.

Spec files: example.toml (identity, potentials, pages, strips), devices.toml (generic articles, device data,
cable parts), drawing.toml (elements by mm position, rungs, blocks), wiring.toml (wires `id:pin`, cables),
cabinet.toml (intent only; size is derived).

Traps
- Replanning a cabinet piles rails on the first try: `clear_plan` removes rails and placements between sizes.
- The area estimate of `recommend` is too tight for the rules planner (door: 300x400 left devices unplaced);
  the loop steps up until placed and `routes_clean`.
- `examples/roller-door/*.toml` was generated from the old `door.rs`; edit the TOML now, not the Rust.
- Door cabinet changed from 500x600 plate to the derived standard size (justified: sizes are derived).
