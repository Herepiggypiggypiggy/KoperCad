# Rail small windows: roadmap

Scope: every workspace's left rail (schematic, cabinet, 3D, reports, commissioning) keeps its foot
(Undo, Redo, Expand) in place and scrolls the rows above it on a short window, with a fade that
says more rows are hidden.

Done: exact zones/foot split in `app/rail.rs`, fade cue, unit test over all workspaces at 900x600,
1366x768 and 1920x1080, QA scenarios 20900 and 20901.

Next: none planned. Open: collapsed rail has no scroll bar until hover; the fade is the only cue.
