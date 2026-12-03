# Restructure: novo-wiring (roadmap)
Goal: a headless editing-core crate `novo-wiring` (lane 2 finding 2.6) so novo-plc and other engines stop depending on novo-editor.
1. Move catalog, edit/, feed_name, geometry, lines, naming, overlap, pages, pinkind, potential, potential_menu, row out of novo-editor; novo-editor re-exports them (done in the first PR).
2. Later, optional: switch novo-ai and novo-cli to novo-wiring where they need only the headless part (novo-cli needs `art`, so it stays on novo-editor).
Rules: pure move, no behaviour change, identical test counts.
