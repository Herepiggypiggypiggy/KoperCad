# Custom terminal configurator: roadmap

Lane 3 of the multi-position terminal work (issue 2667). Model: `handoff/terminal-block-qol/MODEL.md`
(lane 1, PR 2748). Symbols: PR 2740 (lane 2, `novo_symbols::terminal_block`).

Scope: hold Q, Terminal, item 8 and tap Q (Terminals folder, search) open a configurator where the person
shapes a bar, chain, comb or stack (levels, potentials, colours, feeds, outputs), sees it live and saves it as a
project block definition that is reusable.

Done
- Model in `novo_terminals::configurator` (presets, edits, problems, pin names, save, shrink-fix).
- Command `terminal.custom`, window, wheel item 8, Terminals folder rows, Ctrl+K and Q search rows.

Next, in order
1. Place a saved block (waits for PR 2740 and 2748 on main): convert `TerminalBlockDef` to `BlockSpec`, register
   the symbol on demand, place it, then `set_terminal_block` on the new terminal in the same step.
2. Part picker in the window (`TerminalBlockDef.part`).
3. Terminals drawer toolbar button.

Open questions: none.
