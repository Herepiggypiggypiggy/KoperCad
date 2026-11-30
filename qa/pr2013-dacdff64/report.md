# QA PR 2013 at dacdff64db

Pictures: `/mnt/project-files/qa/pr2013-dacdff64/shots`.

- 20130-library-gaps-palette at 1366x768 and 1920x1080: pass, 0 findings, check_layout clean. Place palette: Distribution folder, search `load`, `ups`, `solar`, `solid`. Tile labels use main's two-line wrap; the new symbol names were shortened so each fits two lines (no cut with an ellipsis, no overlap with art or shortcut).
- Earlier head c8e47053: scenario 17102 (circuit chapters in the palette) passed at both sizes; the palette code since changed only by taking main's label wrap.
- Tests at this head: novo-symbols, novo-interop (EPLAN rows), novo-parts, novo-workflow (search), novo-checks and text_conflicts pass; CI was green at 861fe95b before the last main merge.
- Not run: the full scenario set.
