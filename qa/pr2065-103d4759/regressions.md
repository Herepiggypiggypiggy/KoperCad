# PR 2065 regressions: head against clean main

Head 103d47599. Clean main 642f5c31b (#2062). Both apps built from source in the same environment, run one after the other.

32 scenarios (46 runs per size, some declare their own sizes): 186723, 186724, 1584, 1700, 1862, 18640, 186710, 186718, 1955, 21-parts-import-palette, 21-parts-table-import, 60, 61, 639, 700, 701, 702, 7373, 7432, 9201, 9490 to 9494, 330, 55, 331, 9470, 9481, 7670, 740, 9810 (Parts, toasts and place palette).

| Build | Size | Runs | Failed |
|---|---|---|---|
| main | 1366x768 | 46 | 2 (639 at both its sizes) |
| main | 1920x1080 | 46 | 2 (the same) |
| head, first run | 1366x768 | 46 | 7: the same 2 plus 1700, 186710, 186718, 701, 702 |
| head, first run | 1920x1080 | 46 | 6: the same 2 plus 186710, 186718, 701, 702 |

Why the five differ: the Parts window now opens under the top bar (46 px lower at 1366x768, 30 px lower at 1920x1080), and 186710, 186718, 701 and 702 click Parts controls by coordinates. That is the intended change, so their coordinates are updated in this PR (search box click at y 168, which hits at both sizes; New part button and form fields +46 at 1366x768; first list row at y 265). 1700 failed in the first run only because the import still read when the step ran (the screenshot says "Reading the parts"); it passed on the rerun without any change to it.

Rerun on head after the coordinate update, both sizes: 1700, 186710, 186718, 701 and 702 all pass (5 runs, 0 failed at 1366x768; 5 runs, 0 failed at 1920x1080).

639 fails the same way on main and head, so it is not caused by this PR. Nothing else fails on either build.
