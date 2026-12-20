# Start centre preview: handoff (2026-12-08)

Branch claude/project-thread-vj1pcp. Code: crates/novo-app/src/app/centre/mod.rs (start_cards, start_card, thumbnail, start_preview_block, start_facts) and centre/start_preview.rs (builders per command id, `compute`, worker `request`, `get`, `paint_sheet`, `grid`).

The owner 2026-12-08: no thumbnails on the cards, preview only in the right bar. Cards are icon + name + sentence and scale; only the picked card's project is built.

How it works: the picked template or example is built into a throw-away Document on a worker thread (one thread, queue, picked card first), its first page drawn with novo_pdf::draw_sheets, kept in a process-wide cache. The bar paints the sheet as vector with print_preview::paint_primitive/paint_label (now pub(super)). Facts: pages, devices, wires, cabinet size.

Traps: a new Start command id needs a `builder` arm in start_preview.rs (the test `every_template_and_example_draws_a_first_page_with_facts` fails otherwise). The cards fit without scrolling at 1366x768; the grid picks the biggest cards that all fit.

Disk cache (follow-up PR): `centre/preview_cache.rs` writes one `.kcprev` per command id to `<data>/KoperCAD/cache/start-preview/` (`crate::cache_dir`). The key hashes id, crate version and the running exe's size and mtime, so every new build redraws; damaged or foreign files are ignored. Format: magic KCPREV01, key, facts, sheet ops (own binary codec, bounds-checked). Unit tests never touch the real profile (`cfg!(test)` disables the path).
