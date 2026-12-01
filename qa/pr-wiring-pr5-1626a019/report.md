# PR 5 evidence, wiring and terminal fixes

Source at git 1626a019 (see HEAD.txt). Sizes 1366x768 and 1920x1080 as each scenario declares; check_layout in each.

| Scenario | Result on this head | On main |
| --- | --- | --- |
| 55, 56 cross-cabinet run card | pass (one S4 "may overlap" note, stacked dock, as before) | fail: stale scroll spot |
| 34 duct runs | pass both sizes | fail: stale click spot |
| 38 run card checks (front-view step kept: the view cube's Front face is now at 975 126) | pass both sizes | fail: stale click spots |
| 2423 pin offer, do not ask again (1920) | pass | fail: stale (Project rules pane is docked at the right, the scroll spot moved) |
| 7374 terminal right-click (1366) | pass | fail: stale (the lesson step moved, the old spot lands on a wire) |
| 2460 Ctrl+3/4/5 drawers in Cabinet (new) | pass | real bug, fixed in app |
| 2461 issue pill in Terminal strips lesson (new) | pass | real bug, fixed in app (fails without the fix) |

baseline-main/ is NOT a clean-main build: it is the main version of each of the six edited scenarios run on this head's build: the app changes here do not touch those screens, so the failures are the scenarios' own.

Scenario 38 and the evidence files were refreshed after the source commit 1626a019; only QA files changed on top. results.json, app.log and logs are not kept.
