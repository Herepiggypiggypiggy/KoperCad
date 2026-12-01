# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 16 run(s): 16 passed, 0 failed; 3 finding(s) (0 blocking, S1 to S3).

Program: `/tmp/kc-target/debug/kopercad`, built 1796121864 (unix time), source at git 5a03e3b9dc.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices never gives a drive a power supply (1581-assign-all-never-matches-wrong-kind) | Parts | 1920x1080 | pass | - | 2 |
| Assign parts to all devices with a long device list scrolls and keeps its buttons (1582-assign-all-long-list) | Parts | 1366x768 | pass | F-001 | 3 |
| Assign parts to all devices with a long device list scrolls and keeps its buttons (1582-assign-all-long-list) | Parts | 1920x1080 | pass | F-002 | 3 |
| Assign parts to all devices says plainly when no catalog part fits (1583-assign-all-nothing-fits) | Parts | 1366x768 | pass | - | 2 |
| Assign parts to all devices says plainly when no catalog part fits (1583-assign-all-nothing-fits) | Parts | 1920x1080 | pass | - | 2 |
| Layout fixes: palette names, Problems list, enclosure windows, Assign parts (20040-layout-1366) | Layout | 1366x768 | pass | - | 6 |
| Layout fixes: palette names, Problems list, enclosure windows, Assign parts (20040-layout-1366) | Layout | 1920x1080 | pass | - | 6 |
| Assign parts to all devices offers nothing of another family for a limit switch, a meter or a generator (2008-assign-sensor-meter-generator) | Parts | 1366x768 | pass | - | 1 |
| Assign parts to all devices offers nothing of another family for a limit switch, a meter or a generator (2008-assign-sensor-meter-generator) | Parts | 1920x1080 | pass | - | 1 |
| Part terminals: assigning a part offers the usual pin names (1366x768) (2416-pin-offer) | Parts | 1366x768 | pass | - | 6 |
| Part terminals: assigning a part offers the usual pin names (1920x1080) (2417-pin-offer-1920) | Parts | 1920x1080 | pass | - | 6 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1366x768 | pass | - | 4 |
| Part tools centre: catalog, assign, describe and clean up as tiles (7373-parts-centre) | Layout | 1920x1080 | pass | - | 4 |
| Cables drawer: a part row clicked in the picker assigns the part at 1366x768 (9945-cables-drawer-part-row-assigns) | Cables | 1366x768 | pass | - | 3 |
| Cables drawer: a part row clicked in the picker assigns the part at 1366x768 (9945-cables-drawer-part-row-assigns) | Cables | 1920x1080 | pass | F-003 | 4 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Parts | 1366x768 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1582-assign-all-long-list-1366x768-03-finding-1.png |
| F-002 | S4 | Parts | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/1582-assign-all-long-list-1920x1080-03-finding-2.png |
| F-003 | S4 | Cables | 1920x1080 | 2 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/9945-cables-drawer-part-row-assigns-1920x1080-03-finding-3.png |


## Notes for PR 2084

- Source at git 5a03e3b9dc (HEAD.txt). Sizes 1366x768 and 1920x1080, 16 runs, all pass.
- Pictures are on the project mount: `/mnt/project-files/qa/pr2084-5a03e3b9/shots/` (not committed, the repo is public).
- Findings are all S4 overlap notes and none is new: 1582-assign-all-long-list ('Untick all' over a list row) is the same at both sizes on clean main (earlier run at main 51140fa), and 9945-cables-drawer-part-row-assigns at 1920x1080 is 2 pairs on clean main too (run at a028cd72ab).
- Changed text: "N devices: no part fits" replaces the two "No part fits" lines; scenario 1583 expects "no part fits" now.
