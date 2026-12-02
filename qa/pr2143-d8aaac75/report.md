# PR 2143 QA evidence

Source at git d8aaac75c8409b8272ed8e9f131e11640dd4e0ef (PR head, built with the lesson embed touched).

Scenarios run from that head: 21160 (Macros window) and 21161 (Place macro window), at 1366x768 and 1920x1080, each with check_layout. Exact scenario files, one run, one report.

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 21160 Macros window error rows | pass | pass |
| 21161 Place macro error rows | pass | pass |

4 runs, 0 failed.

## Pictures looked at

- Macros window at 1366x768 and 1920x1080: the broken and the newer-version macro are red rows above the list, the window shows one "?", Import and Export pack sit on one row inside the window with room on the right. Nothing touches the edge.
- Place macro window at 1366x768: both error rows are shown above the list.

## check_layout

Only S4 "may overlap" notes on 21160 (one per size): the last list row against Import and Export pack. The pictures show the list is a clipped scroll area and the buttons sit below it; no real overlap. The same S4 note appears on clean main.

## Baseline on clean main

Main at git effc791608ac (origin/main when run) plus scenario 21161 copied in:

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 21160 | pass | pass |
| 21161 | FAIL (both expected rows not on screen) | FAIL (same) |

So 21161 fails on main and passes on the PR head. 21160 passes on both; its layout note is the S4 above on both.

Pictures and the full reports are on the project mount: `/mnt/project-files/qa/pr2143-d8aaac75/` (PR head) and `/mnt/project-files/qa/pr2143-d8aaac75/main-baseline/` (main). No results.json or logs are committed.
