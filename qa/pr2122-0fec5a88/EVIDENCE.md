# Evidence for PR #2122

Code head 0fec5a88 (app code and lesson data); the commit after it only changes QA scenarios 2470, 2471, 7374 and 7375. Pictures are in /mnt/project-files/qa/pr2122-0fec5a88/shots. Both sizes 1366x768 and 1920x1080, check_layout in every scenario.

Scenarios (8 runs, 0 failed, 1 S4 layout note): 21221 / 21223 (4 and 6 bridged over 5 is refused, "terminal 5 lies between them", the guard), 21222 (lesson step shows the pointer on 5 and 6, bridge made, J1 in the drawer), 2470 / 2471 (bridge bar between neighbours), 7374 / 7375 (right-click rows).

Guard: 21221 and 21223 fail on main 15369a33 (the bridge is allowed there, `terminal 5 lies between` never on screen) and pass on this head.

Baseline: `--only terminal` (43 runs) on clean main 15369a33: 6 failed (21221, 21223, 2470, 2471 and 7374/7375 coordinates stale). On 0fec5a88: 4 failed (2470, 2471, 7374, 7375, all stale coordinates); those four scenarios are fixed in the next commit and pass in this run. Other S4 overlap notes (1923, 2835, 2846, 9942 at 1920x1080) are the same on main.

Not tested: Windows, other sizes. Known: the lesson still ticks the connect step when the bridge was refused (the command event stands in as the check).
