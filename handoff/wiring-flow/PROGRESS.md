2026-12-07 15:40 UTC Thread started for readiness plan T5. Read plan 4.1, wiring code, kit menu.
2026-12-07 16:05 UTC PR 1 code done locally: context menu rows on kit menu_item, object menus grouped with More; novo-editor tests pass (47 lib tests); novo-editor now depends on novo-theme behind the egui feature.
2026-12-07 18:40 UTC PR 3 code: Tab no longer moves egui focus while wiring, Enter after Tab ends the wire on the picked pin; scenarios 21616/21617. PR 2 (#2534) evidence done, waiting for review.
2026-12-07 16:05 UTC PR 1 (#2530) opened: pin context menu on kit rows.
2026-12-07 16:46 UTC #2530 merged. Evidence deleted from mount per coordinator (mount delete was blocked in this session; coordinator or cleanup thread to remove qa/pr2530-*).
2026-12-07 17:10 UTC PR 2 code: pin ring sizes in pixels, landing pins lit while wiring, connect flash, scene dump `pin_feedback`, scenarios 21614/21615.
2026-12-07 20:30 UTC #2530, #2534, #2537 merged. PR 4: junction dot and connected-end dot keep a screen size (novo-canvas style junction_min_px, pin_joint_min_px), scene dump `end_markers`, scenarios 21618/21619.
2026-12-08 18:20 UTC #2551 (Go to partner row in the interruption menu), #2602 (wire click shows "1 wire" in the status bar) merged. #2610: open wire ends are connectable targets and open ends that meet join in one junction (fixes the loose ends left by double-click halves of a square), scenarios 21651/21652.
