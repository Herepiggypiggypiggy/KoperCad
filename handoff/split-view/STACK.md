# PR stack, merge order

1. #3597 `claude/project-thread-vdzvkv`: linked cursor and ring (merged)
2. #3606 `claude/project-thread-vdzvkv-wire`: follow a wire (base: main)

## Remaining, in order (next branch off 2)

3. Saved split layouts per project (ours; the pane stack thread keeps dock and pane stack only). Save
   views, ratios, pages and cameras: `settings.split_view` today holds only tree, kinds and focus.
   Per project: key by project path, like `Settings::saved_views`. Camera: `novo_view3d::camera::Camera`
   is not serde; store yaw, pitch, distance, target. Drawing zoom: `SchematicView.canvas.viewport`.
4. Layout controls: maximise a pane, swap panes, preset layouts, keys, page picker in a drawing header.
5. Drag a device from the drawing onto the plate.
6. PLC program as a view.
7. A view on a second monitor (egui viewport).

2026-12-26 22:40Z: #3606 is synced with main (07188f06, base main; split 16 and view3d 306 tests, clippy clean), still DRAFT: in `qa/pr3606-07188f06` scenario 27385 passes but no wire is visibly lit on the plate. Find out why before marking it ready.
