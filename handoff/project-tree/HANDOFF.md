# Project tree: handoff

Branch claude/project-thread-gjs40s (repo kopercad). State: M1 model written and tested, behind the old UI (nothing draws it yet).

Code: crates/novo-app/src/app/project_tree/{mod.rs,tests.rs}. Registered in app/modules.rs. `#![allow(dead_code)]` stays until the Navigator uses it.
Resume: `cargo test -p novo-app --lib project_tree`, `cargo clippy -p novo-app --all-targets -- -D warnings`, `scripts/fmt.sh`.

Design: roots are loose pages, then locations (+A1), then function groups with no location, then "Contents and reports". A location holds its function groups (pages inside), its own pages, and for an enclosure a Cabinet node with surfaces (plate, door, walls) and the rails/ducts under the plate. Keys: loc:, fn:, page:, cab:, surf:, rail:, generated. `open(key)` gives Open::Page or Open::Cabinet{structure, surface, rail}; containers open nothing.

Traps: surfaces come from cabinet::surfaces::summarize, so a cabinet without a plate has no children; without an interior only the plate shows.

Update 2026-12-05 (Navigator step 1): branch claude/project-thread-ecg2q9, PR 2482. The outline keeps its own TreeRow list; `outline::cabinet_rows::with_cabinet_items` appends the project_tree cabinet nodes (Item rows, keys cab:/surf:/rail:) in the Locations view only. Groups view is unchanged because the outline tests and drag/drop plans are function-first. Click -> Act::OpenCabinetItem -> NovoApp::open_cabinet_item (sets cabinet.location, surface, rails.selected, switches workspace). QA rows are painted text, not widgets: scenarios click by coordinates (153,398 at 1366x768 flyout; 137,336 at 1920x1080 pinned). Scenario numbers 2480/2480b. Traps: an empty DeviceTag is an invalid structure; build of novo-app takes ~6 min cold, use CARGO_TARGET_DIR.
