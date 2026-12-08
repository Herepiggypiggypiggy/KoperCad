# Handoff: example spec and builder (P1)

Branch `claude/project-thread-hkzz10`. Design: `docs/examples/PIPELINE.md` (PR 2582).

Where things are
- Spec format and checks: `crates/novo-examples/src/spec.rs`, `spec_validate.rs`; tests `crates/novo-examples/tests/spec.rs`.
- Builder: `crates/novo-examples/src/build.rs`, on `gallery::kit`, `gallery::blocks` and `gallery::{prepare_cabinet, plan_cabinet}` (P2 moved the Kit down in PR 2585).
- Door spec: `examples/roller-door/*.toml`, embedded by `novo_examples::spec::embedded::roller_door()`.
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

State: P1 is merged (PR 2590). Open follow-up: swap the builder's own step-up loop for the fit API of PR 2592
(`size_and_place_where`, `candidates()`, `apply()`, `FitReport.accepted`) once it lands; the coordinator says when.
Known door gaps for other lanes: cabinet fill 25 % against the 35..60 % rule (G-cabinet partial), no cable entries,
heat limits missing on 3 devices. Windows lesson-replay test is a known flake (own thread).
