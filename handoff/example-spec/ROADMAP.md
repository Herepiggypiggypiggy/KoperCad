# Example spec and builder (lane P1)

Scope: design `docs/examples/PIPELINE.md` sections 2 and 4 and the P1 row of section 6.

Done
- Spec types, parsing, validation and the `example new` skeleton in `novo-examples` (`spec.rs`, `spec_validate.rs`).
- Generic builder `novo-app/src/app/example/spec_build.rs` on the `Kit`; enclosure derived from the parts
  (`novo_layout::sizing::recommend`, then the next size up until everything is placed and routed).
- Roller door ported: `examples/door/` is the source; `door.rs` builds the embedded spec.
- `kopercad-cli example new <id>` and `example build <folder> [--output file]`.

Next
- Swap the size loop for `novo_layout::fit::size_and_place` when the right-size PR is merged.
- Gates (P2) read specs through `Spec::load`; goldens for the door.
- M1..M4 port the other examples; grow the spec (blocks for feeders, PLC `plc.toml`, `sim.toml`).

Open questions
- novo-cli now depends on novo-app (headless builder needs the app's cabinet planner). If a headless
  crate for the planner appears, move the dependency.
