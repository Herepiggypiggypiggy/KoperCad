# Clipped panels fix thread

Scope: controls that were cut off or unreachable at 1366x768 in docked panes and windows (feature-test issues in
`handoff/feature-tests/*/*-A.md`).

Done:
- Docked panes (`panel_dock::show_docked`): content gets the pane's width (rows wrap), a pane never sized by the
  person opens as tall as its content, a strip widens for a fixed-width form up to its maximum, a form wider than a
  strip floats instead of being cut.
- Wire numbering: the scheme summary is its own line, scheme rows wrap.
- Rename terminals, kind, level, jumper, strip style: rows wrap, window scrolls.
- Size the enclosure: tall, scrolls. Enclosures list: floats, name field keeps its width.
- Macros window scrolls. 3D Align and spread strip wraps.
- Scenarios 9941 and 9942 (real app, both sizes, check_layout).

Next: nothing open from the feature tests list; scenario 9943 guards the Wire-it strip.
(CAB-256, not clipped any more but shows two full blocks), Esc on stacked docked windows.
