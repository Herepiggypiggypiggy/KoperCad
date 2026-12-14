# Terminal block counting (issue 2667, lane 4)

Where: `novo_terminals::blocks` (src/blocks.rs). BOM (`novo-reports/src/bom.rs`) and the `terminals` query table (column `block`) use it.

Rule today (no model change needed): the part property `positions` (whole number, default 1, 1..=64) says how many clamps an article has. Consecutive clamps of a strip in one jumper group with one article are cut into blocks of that size; a short last block counts as one and is `partial` (rounded up). Everything else is one block per clamp.

Not touched on purpose: the wire list, labels (one per clamp) and the netlist (bridged clamps are already one node through the jumper group). `ScreenRow` (terminal plan) is lane 5's; it can call `blocks()` for a block column.

Second pass after the model lane (Terminal.positions, Terminal.block, comb, stack) merges: read those fields in `blocks()`, add tests per shape.

## Pass 2 (after model PR 2748)
`blocks()` reads `Terminal.positions` and `Terminal.block`. A bar with positions > 1, a comb and a stack are one block per record (`Block.single`), never merged with neighbours, whatever their jumper group; pins = positions (bar) or the definition's pin count. A chain definition sets the block size like the article property. Article order: the record's own part, the definition's part, then the strip's. Scenario 27451 and fixture `terminal-block-shapes.novo`.
Not here: pin-level netlist of comb and stack (symbols lane), terminal plan Block column (strip editor lane).
