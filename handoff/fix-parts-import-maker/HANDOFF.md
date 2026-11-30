# Handoff: fix parts, import and maker bugs

Branch `claude/project-thread-qut3ad` in kopercad, PR 2018 (even: even lead, Main A reviewer). Source for evidence: 0806e4f2; evidence in qa/pr2018-0806e4f2 and /mnt/project-files/qa/pr2018-0806e4f2. Coordinator session: see `/mnt/project-files/coordination/threads.md`.

Decisions
- Maker first-use notice (PRT-K-20): no maker has `fetch_enabled`, so nothing is fetched and the notice never applies; the hand-off page opens straight away. The catalog is wrong, the app is right.
- Macro files are version 1 unless they carry parts (`MACRO_BASE_VERSION`, doc comment in `novo-parts/src/macros/mod.rs`). Catalog says 2: catalog wrong.
- Assign parts dialog: already in PR 2008, not repeated here.
- Detect connection points on the QA model finds 0 because its cylinders are 14 mm across (pins are 0.3 to 3 mm radius). Message now says so.
- Scenarios changed only where the app was right: 700 and 703 (text is now "No matching part"), 701 (row click at y 227 because a warning row sits above the table), 18640 (on Linux the WebView2 sentence is behind the "Supplier browser" triangle, so the scenario expects the triangle).
- New scenario 186710 (Esc in Parts, Draw menu entry).

Resume
- `CARGO_TARGET_DIR=/tmp/kc-target cargo build -p novo-app -p novo-cli`, then `kopercad-cli qa run qa/scenarios/<file> --app /tmp/kc-target/debug/kopercad --size 1366x768 --out <dir>`.
- Linux needs `apt-get install openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0` (run `apt-get update` first).

Traps
- egui drops text focus on Escape before a window runs, so `ctx.egui_wants_keyboard_input()` is already false in that frame.
- `modal_fill` forms docked as tall as their measured strip: fixed in `panel.rs` (docks at the window size instead).
