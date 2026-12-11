2026-12-10 16:40Z PR 2770 (draft) head d2b82c07: rows, Block column, pin names, Set terminal block, scenario 27321 (both sizes pass). Evidence (partial) qa/pr2770-d2b82c07 on mount: only scenario 27300 run, NOT the selective gate / regressions on clean main yet.
Open: gate evidence per CLAUDE.md, chain runs merging, rail length/3D width from block size, swap block_pin_names to novo_symbols (2740 closed unmerged), mark ready after a few more verification passes.
16:25Z scenario renumbered 27321; 2740 replaced by 2762: swap block_pin_names to its function after it merges.
2026-12-11 PR 2770 head pushed: pin names now from novo_symbols::terminal_block::level_pins (2762 merged); Row.physical (clamps of a multi-position article, from novo_terminals::blocks) shown in Block column and connection screen.
FINDING: cabinet layout and 3D size a strip by its device part (width), not by terminal count, so no rail length / 3D width change is needed in lane 5. The BOM lane (novo_terminals::blocks, #2745) ignores Terminal.block / TerminalBlockDef.part: a Bar/Comb/Stack record counts as one block but its def part is not used. For lane 4.
Left: selective QA gate evidence, mark ready.
