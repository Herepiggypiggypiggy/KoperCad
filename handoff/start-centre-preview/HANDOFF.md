# Start centre preview: handoff (2026-12-08)

Branch claude/project-thread-vj1pcp. Code: crates/novo-app/src/app/centre/mod.rs (start_cards, start_card, thumbnail, start_preview_block, start_facts) and centre/start_preview.rs (builders per command id, `compute`, worker `request`, `get`, `paint_sheet`, `grid`).

How it works: each template or example is built into a throw-away Document on a worker thread (one thread, queue, picked card first), its first page drawn with novo_pdf::draw_sheets, kept in a process-wide cache. Cards and the bar paint the sheet as vector with print_preview::paint_primitive/paint_label (now pub(super)). Facts: pages, devices, wires, cabinet size.

Traps: a new Start command id needs a `builder` arm in start_preview.rs (the test `every_template_and_example_draws_a_first_page_with_facts` fails otherwise). At 1366x768 the 13 cards do not all fit; the list scrolls and a card below the fold cannot be clicked by QA click_text: narrow with `text` first (scenario 250801 does).
