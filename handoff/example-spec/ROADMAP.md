# Example spec and builder (lane P1)

Scope: design `docs/examples/PIPELINE.md` sections 2 and 4 and the P1 row of section 6.

Done
- Spec types, parsing, validation and the `example new` skeleton in `novo-examples` (`spec.rs`, `spec_validate.rs`).
- Generic builder `novo-examples/src/build.rs` on the `Kit` (moved down from novo-app so the CLI stays headless); enclosure derived from the parts
  (`novo_layout::sizing::recommend`, then the next size up until everything is placed and routed).
- Roller door ported: `examples/roller-door/` is the source; `door.rs` builds the embedded spec.
- `kopercad-cli example new <id>` and `example build <folder> [--output file]`.

Next
- Swap the size loop for `novo_layout::fit::size_and_place` when the right-size PR is merged.
- Gates (P2) read specs through `Spec::load`; goldens for the door.
- M1..M4 port the other examples; grow the spec (blocks for feeders, PLC `plc.toml`, `sim.toml`).

Open questions
- Rebase onto P2 (PR 2585): put registry entries for the door through `novo_examples::build`.
