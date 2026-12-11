# Custom terminal configurator: handoff

Branch `claude/terminal-configurator`, built on top of PR 2748 (model). PR opens after 2748 and 2740 merge.

Code
- `crates/novo-terminals/src/configurator.rs`: `Draft`, `Preset`, `PRESETS`, `Misfit`, `unique_name` (14 tests).
- `crates/novo-app/src/app/terminal_configurator/`: window (`mod.rs`), picture (`preview.rs`), tests.
- Command `terminal.custom` in `novo-workflow` (commands/draw.rs, language/draw.rs, menus.rs PALETTE_ONLY),
  icon row in `novo-theme/src/presentation.rs`, `Target::Block` and `Kind::Block` in `palette.rs`
  (`terminal_block_rows` feeds Ctrl+K, Q search and the Terminals folder in `place_palette::rows_for`).
- Wheel: `CUSTOM_TERMINAL` is always the last item of the Terminal wedge (`app/wheel.rs`).
- QA scenario `qa/scenarios/27300-custom-terminal-configurator.qa`.

Rules kept: a preset button starts a new block; saving a smaller block cuts the terminals that use it in the
same undo step (Main A follow-up); removal is refused while terminals use a block.

Resume: `cargo test -p novo-terminals configurator`, `cargo test -p novo-app --lib terminal_configurator`,
`cargo test -p novo-workflow`.

Traps: new commands need a presentation row, a PALETTE_ONLY or menu home and the command-table snapshot
(`UPDATE_SNAPSHOT=1 cargo test -p novo-workflow --test command_table_snapshot`). The settings_parts wheel test
skips `@` items.

## Place step (follow-up PR after 2769)
configurator.rs: symbol_of, symbol_id_of (geometry id plus _d<defid>), def_of_symbol_id, positions_of_level, library_of. symbol_folder.rs adds the block symbols to the catalog and hashes BLOCK_DEFS_KEY into the sync signature. novo-wiring place.rs sets block and positions on each terminal record of a block symbol. palette: is_saved_block_symbol hides the symbol from lists (the block row places it). Open: part picker, drawer button, block picture in the Q detail pane.
