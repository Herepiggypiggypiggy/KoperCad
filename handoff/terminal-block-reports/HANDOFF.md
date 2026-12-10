# Terminal block counting (issue 2667, lane 4)

Where: `novo_terminals::blocks` (src/blocks.rs). BOM (`novo-reports/src/bom.rs`) and the `terminals` query table (column `block`) use it.

Rule today (no model change needed): the part property `positions` (whole number, default 1, 1..=64) says how many clamps an article has. Consecutive clamps of a strip in one jumper group with one article are cut into blocks of that size; a short last block counts as one and is `partial` (rounded up). Everything else is one block per clamp.

Not touched on purpose: the wire list, labels (one per clamp) and the netlist (bridged clamps are already one node through the jumper group). `ScreenRow` (terminal plan) is lane 5's; it can call `blocks()` for a block column.

Second pass after the model lane (Terminal.positions, Terminal.block, comb, stack) merges: read those fields in `blocks()`, add tests per shape.
