Head run (all pass, check_layout clean, both sizes): summary.md. Pictures: /mnt/project-files/qa/pr2096-39398d5a/.
Baseline: clean main 847f545 (before #2016) plus only the scene-dump hook of this PR (crates/novo-app scene_dump.rs, outline.rs): all 8 runs fail, for the right reasons (no mcb_3p symbol, off-grid count differs, Contents row count differs, coil centre not picked). baseline-main-847f545/summary.md.
New scene fields: grid_summary ("off grid: N, symbols: M, grid G mm"), off_grid, contents_summary ("contents row says N pages, lists M sheets").
Asserts: 20167 mcb_3p symbol and 0 of 2 off grid; 20168/69 1 of 11 off grid (the one is the macro's own offset, not the placement); 20170/71 contents row says 8 pages, lists 8 sheets.
