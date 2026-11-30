# Fix parts, import and maker bugs from tests: roadmap

Scope: bugs from the PRT and IMP feature tests (role A), `handoff/feature-tests/{PRT,IMP}/*-A.md` on the project mount.

Done in the first PR (branch `claude/project-thread-qut3ad`):
- Parts window: Esc clears the search first (egui drops focus on Escape before the window looks).
- Custom device: pins past 64 say so, bar shape says it moved side pins, "Choose where to save it" is shown, a rename onto another device is refused, Draw > Create custom device exists.
- Place palette: the 3-pole main contactor lists the starter Siemens and Schneider contactors (starter parts name no function, so they match by keyword).
- Detect connection points says what it looks for when it finds nothing (the QA model's pins are 14 mm across; a pin is 0.6 to 6 mm).
- Parts import report: buttons first, table scrolls sideways instead of wrapping; a maker CSV outside a maker folder says why it has no parts.
- DXF background: a result window lists what was left out (the status line cut it off).
- Docked panes: text wraps at the pane width; forms that fill their window (Project rules) dock tall; the EPLAN import buttons sit under the summary. Fixes scenario 06 and the pin-offer rules checkbox (2422).
- Stale scenarios 700, 701, 703, 18640 updated where the app was right.

Not changed on purpose (see HANDOFF.md): maker first-use notice, macro file version 1, Assign parts (PR 2008).

Next, if wanted: Parts window layout jump of 27 px after an import (triangle row), "mcb" ranks the 1-pole first, Shift+Tab in the place palette, recents in the place palette, IMP issues 3 to 11 (File > Import greyed with no project, no "?" in the centres, PXF error texts, size cap text, Edit menu names the import).
