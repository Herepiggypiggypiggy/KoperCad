# Handoff: terminal symbols

Branch `claude/project-thread-su7cq2`. Code: `crates/novo-symbols/src/terminal_block.rs`, `examples/terminal_blocks.rs`, `symbols/iec/terminals/block_*.toml` (generated, do not edit; rerun `cargo run -p novo-symbols --example terminal_blocks [-- preview.html]`).

Design
- Pin names: level prefix = label (`L1`) or number (`1`); feed = prefix; output = prefix + `.` (labelled only) + a..g. Chain: pins are the clamp numbers, no feed.
- Pins on circle-on-line shapes (chain, stack) sit at the clamp centre; the library test that wires must leave the bounding box skips those two functions.
- Function ids `terminal.block.{bar,chain,comb,stack}` (letter X). Format stays version 1; colour lives in `Block.levels`, not in the symbol.
- Feed is at the top (supply-at-top convention); thetooth's draft has shape A flipped. Users mirror it.

Resume: `cargo test -p novo-symbols`, then the wider crates (novo-tests robustness test places every multi-bridge terminal).
