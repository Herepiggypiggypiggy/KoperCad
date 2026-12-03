# Known-failing QA scenarios on main (baseline for reviewers)

State 2026-12-03, clean main ed0c640f (and 8273a944 before it). Run: the 251 `@area Schematic` scenarios plus every right-click scenario at 1366x768 and 1920x1080 gave 24 failing runs in 17 files (the "23 or 24 identical failures" other threads quoted).

After PR #2308 (app fix) and the scenario PR from this thread, the runs that still fail on main are:

| Scenario | Sizes | Cause | Kind |
| --- | --- | --- | --- |
| 2420-pin-names-company-file-missing | 1366x768 | After Load company file the "No company file to load" line is not painted in the screenshot: the docked Project rules pane glides when scrolled and stops before its last row (Load / Save as company file) is shown, although the widget tree has the row. Not decided whether the pane really cannot be scrolled to its end by wheel (app) or the glide needs more frames (harness). Needs a look on the Windows GPU. | open |
| 2421-pin-names-company-file-missing-1920 | 1920x1080 | Same as 2420. | open |

Everything else in the 24 was explained:

| Cause | Scenarios | Kind |
| --- | --- | --- |
| Save and place in the Custom device window dropped the new device from the hand (library rebuild read as a page change) | 9820 at both sizes | real app bug, fixed in #2308 |
| A circuit lands where the pointer last was; the pointer sat where the start screen's New project button used to be | 736, 736b, 790, 790b, 794, 794b, 9401, 9402, 9470, 9471 | stale scenario |
| Undo keeps its own "Undone" line on purpose (#1964), so the "No errors or warnings left" line is checked after Delete | 336 at both sizes | stale scenario |
| The wire hint is a painted strip, not text | 795b (795 fixed by #2242) | stale scenario |
| A refused rename shows its reason under the Inspector field since #2121, no triangle | 9470, 9471 | stale expectation (design change) |
| W is ignored at 1920x1080 until the pointer is on the sheet | 1855 | stale scenario; low-impact app behaviour, noted |
| The Pages list opens beside the sheet at 1920x1080, so fixed clicks fell outside it | 70 at 1920x1080 | stale scenario |
| The Project rules pane moved to the right edge and fits its content | 2415, 2425 | stale scenario |
| cabinet-long-tag.novo was rewritten by #2128 for the plate-limit scenarios | 9581, 21136 | stale fixture; old file kept as issues-long-tag.novo |

Pointer lesson for scenario authors: park the pointer with `move X Y` before placing a circuit, and measure pins from a picture of that run.
