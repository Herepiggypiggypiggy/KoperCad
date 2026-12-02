# Restructure lane 5a: novo-canvas `model.rs`

Plan: `handoff/codebase-map/RESTRUCTURE-PLAN.md` lane 5a (on the project mount). Rule: no behaviour change.

## Done
- Split `crates/novo-canvas/src/model.rs` (5,827 lines) into `model/{mod,style,glyphs,sheet,notes,scene,hit,labels,wires,strips,demo,tests}.rs`. `mod.rs` re-exports every public item, so every `novo_canvas::model::*` path is unchanged.
- `nfpa_keys_test.rs` and `tag_text_test.rs` moved next to it under `model/` (no `#[path]` attribute needed).

## Next
- Nothing planned. Possible later: drop the `pub(super)` widening where a method moves back with its only caller.

## Open questions
- None.
