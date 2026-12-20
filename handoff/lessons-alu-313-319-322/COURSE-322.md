# ALU-322 Elegant design II: course notes

Path `alu-322`, track `aluminium`, orders 3221-3225, all `status = "ready"`, Dutch twins everywhere. Claims tests: `crates/novo-app/src/app/lesson/claims_alu322_tests.rs`.

| id | base | teaches (real feature) |
| --- | --- | --- |
| alu-322-read-the-plant | site-plant | Navigator as table of contents of a seven-section plant: sections, link page, filter by name, Page Down to the neighbour, open a section on its plate |
| alu-322-template-start | template-motor-control-centre | New project > Templates and examples: feeder pages, front matter, where your own work starts |
| alu-322-duplicate-a-starter | template-motor-control-centre | Duplicate a page inside its section from the Navigator, tags that follow |
| alu-322-several-pages | blank | New > Several pages: one form makes group, cabinets and numbered pages |
| alu-322-feeder-macro | template-motor-control-centre | Save a proven feeder as a macro, place it on Feeder 4, see the tags it took |

## Walk findings and fixes (rule in brackets)
1. At 1920x1080 the Navigator is pinned open: there is no Pages toggle and `opened = outline.pages` never ticks, so a learner would be stuck on "Open the Navigator". The step is now a reading step that says a wide window keeps it open; later "open it again" lines say "if it closed" (W5, W22).
2. several-pages: the Navigator groups by cabinet, so the result is +A1, +A2, +A3 each holding =PLANT; the text had it the other way round (W6).
3. feeder-macro: the Save as macro name is prefilled, typing appended to it. The how line now says select it first (Ctrl+A) and press Enter (W6). The Place window keeps its Place button disabled until a macro is picked: the how line now says click feeder-dol in the list first (W14).
4. Walk generator: Navigator rows (`list_row`), typed text, PageDown, a pinned Navigator and Navigator filter handled; feeder-macro is hand-finished, one scenario per size (32205 at 1366, 32215 at 1920) because the macro row is clicked by position.
Walks 32201 to 32205 and 32215 pass.
